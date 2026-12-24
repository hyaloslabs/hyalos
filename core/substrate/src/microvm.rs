//! The microVM driver: each sandbox is a Firecracker virtual machine with its own kernel (ADR-0058).
//!
//! The job's image comes from a container runtime, as for the other drivers, and is turned once into
//! a read-only ext4 disk with the init (`crates/vm-init`) at `/.hyalos/init`, cached by the image's id
//! and the init. The VM has no network device at all, only vsock: the guest connects to the host,
//! and Firecracker turns a connection to port P into one to the Unix socket `v.sock_P` beside the
//! VM. The host listens on the control, stdout and stderr ports; port [`BROKER`] is a link to the
//! broker's socket, so the init's `/run/broker.sock` reaches the broker and nothing else.
//!
//! Firecracker runs as the operator, with its own seccomp filters and without the jailer, which
//! needs root. A spec is validated before anything is run, and commands are run directly, never
//! through a shell.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use hyalos_types::{Attestation, SubstrateName};

use crate::{
    Ending, Isolation, Outcome, Sandbox, SandboxSpec, StartError, StopHandle, Substrate,
    Unavailable, first_line, keep, runtime_answered, watch,
};

/// The vsock ports, guest to host. They must match `crates/vm-init`.
const CONTROL: u32 = 1000;
const STDOUT: u32 = 1001;
const STDERR: u32 = 1002;
const BROKER: u32 = 1024;
const PROTOCOL: &str = "1";

/// Where the init is on the job's disk, and what the kernel is told to run.
const INIT_IN_GUEST: &str = ".hyalos/init";
/// Part of every kept disk's name, raised when how a disk is made changes, so a disk made the old way
/// is never reused. `m2`: every mode set by the engine, not the umask (#662).
const DISK_MAKING: &str = "m2";
const BOOT_ARGS: &str = "console=ttyS0 quiet loglevel=1 reboot=k panic=1 pci=off nomodule ro root=/dev/vda rootfstype=ext4 init=/.hyalos/init";
/// Memory the guest's kernel and init need beyond what the job may use.
const GUEST_OVERHEAD_MIB: u64 = 128;
const VCPUS: u32 = 2;

const POLL: Duration = Duration::from_millis(10);
/// How long after the host's deadline the guest ends the VM itself, should the engine be gone.
const BACKSTOP: Duration = Duration::from_secs(30);
/// How long the readiness probe may take to boot and report.
const PROBE_TIMEOUT: Duration = Duration::from_secs(30);

/// Where the driver finds what it runs, from the operator's `microvm.conf` (ADR-0058).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicroVmConfig {
    /// The `firecracker` binary.
    pub firecracker: PathBuf,
    /// The guest kernel, an uncompressed `vmlinux` with vsock, virtio block, ext4 and cgroup v2.
    pub kernel: PathBuf,
    /// The static `hyalos-vm-init` binary.
    pub init: PathBuf,
    /// Where converted images are kept.
    pub cache_dir: PathBuf,
    /// Where each VM's sockets and configuration are, while it runs. Unix socket paths are short,
    /// so this must be too.
    pub run_dir: PathBuf,
}

#[derive(Debug, Clone)]
pub struct MicroVmSubstrate {
    config: MicroVmConfig,
    /// The container runtime the job's image is read from.
    runtime: String,
}

impl MicroVmSubstrate {
    pub fn new(config: MicroVmConfig, runtime: &str) -> Self {
        Self {
            config,
            runtime: runtime.to_string(),
        }
    }

    /// A driver for each container runtime the engine looks for, in order of preference.
    pub fn candidates(config: &MicroVmConfig) -> Vec<Self> {
        ["podman", "docker"]
            .into_iter()
            .map(|r| Self::new(config.clone(), r))
            .collect()
    }

    pub fn runtime(&self) -> &str {
        &self.runtime
    }

    fn run(&self, program: &Path, args: &[&str]) -> Result<std::process::Output, Unavailable> {
        Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| Unavailable(format!("cannot run {}: {e}", program.display())))
    }

    fn runtime_out(&self, args: &[&str]) -> Result<std::process::Output, Unavailable> {
        self.run(Path::new(&self.runtime), args)
    }

    /// The image's id, or why it cannot be used.
    fn image_id(&self, image: &str) -> Result<String, String> {
        let out = self
            .runtime_out(&["image", "inspect", "--format", "{{.Id}}", image])
            .map_err(|e| e.0)?;
        let id = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !out.status.success() || id.is_empty() {
            return Err(format!(
                "{} has no image {image}; build or pull it first (hyalos setup says how)",
                self.runtime
            ));
        }
        Ok(id)
    }

    /// The image's own environment and working directory, which a container runtime would apply.
    fn image_settings(&self, image: &str) -> Result<(Vec<(String, String)>, String), String> {
        let out = self
            .runtime_out(&[
                "image",
                "inspect",
                "--format",
                "{{range .Config.Env}}{{.}}{{\"\\x00\"}}{{end}}{{\"\\x01\"}}{{.Config.WorkingDir}}",
                image,
            ])
            .map_err(|e| e.0)?;
        if !out.status.success() {
            return Err(first_line(&out.stderr));
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let (env, workdir) = text.split_once('\u{1}').unwrap_or((&text, ""));
        let env = env
            .split('\0')
            .filter_map(|kv| kv.split_once('='))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let workdir = workdir.trim();
        Ok((
            env,
            if workdir.is_empty() { "/" } else { workdir }.to_string(),
        ))
    }

    /// A key for what the init binary is, so a new init makes new disks.
    fn init_key(&self) -> Result<String, String> {
        let bytes = std::fs::read(&self.config.init)
            .map_err(|e| format!("cannot read the init {}: {e}", self.config.init.display()))?;
        let mut h = DefaultHasher::new();
        bytes.hash(&mut h);
        Ok(format!("{:016x}", h.finish()))
    }

    /// The job's disk for `image`, made once and kept.
    fn disk_for(&self, image: &str) -> Result<PathBuf, String> {
        let id = self.image_id(image)?;
        let id = id.trim_start_matches("sha256:");
        let key = self.init_key()?;
        let disk = self.config.cache_dir.join(job_disk_name(id, &key));
        if disk.is_file() {
            return Ok(disk);
        }
        let build = self.config.cache_dir.join(format!(".build-{}", unique()));
        let made = self.make_disk(image, &build, &disk);
        let _ = make_removable(&build);
        let _ = std::fs::remove_dir_all(&build);
        if made.is_ok() {
            remove_stale_disks(&self.config.cache_dir, &key);
        }
        made.map(|()| disk)
    }

    /// Exports the image's filesystem, adds the init and `/etc/hosts`, and writes it as ext4.
    fn make_disk(&self, image: &str, build: &Path, disk: &Path) -> Result<(), String> {
        let root = build.join("root");
        std::fs::create_dir_all(&root).map_err(|e| format!("{}: {e}", root.display()))?;
        let created = self
            .runtime_out(&[
                "create",
                "--pull",
                "never",
                "--network",
                "none",
                "--entrypoint",
                "true",
                image,
            ])
            .map_err(|e| e.0)?;
        let container = String::from_utf8_lossy(&created.stdout).trim().to_string();
        if !created.status.success() || container.is_empty() {
            return Err(first_line(&created.stderr));
        }
        let exported = self.export(&container, &root);
        let _ = self.runtime_out(&["rm", "--force", &container]);
        exported?;
        add_guest_files(&root, &self.config.init)?;
        // Everything readable by the operator, so mke2fs can copy it.
        make_removable(&root)?;
        let bytes = tree_size(&root);
        let mib = bytes / (1024 * 1024) * 13 / 10 + 64;
        let partial = build.join("disk.ext4");
        self.mkfs(&["-L", "hyalos"], &root, &partial, &format!("{mib}M"))?;
        std::fs::rename(&partial, disk).map_err(|e| format!("{}: {e}", disk.display()))
    }

    /// Writes the tree at `root` as an ext4 disk of `size` at `disk`, owned by root inside, with
    /// `extra` options to mke2fs.
    fn mkfs(&self, extra: &[&str], root: &Path, disk: &Path, size: &str) -> Result<(), String> {
        let mke2fs = find_mke2fs().ok_or("mke2fs is not installed (e2fsprogs)")?;
        let (root, disk) = (root.to_string_lossy(), disk.to_string_lossy());
        let mut args = vec!["-q", "-F", "-t", "ext4"];
        args.extend_from_slice(extra);
        args.extend_from_slice(&["-E", "root_owner=0:0", "-d", &root, &disk, size]);
        let out = self.run(&mke2fs, &args).map_err(|e| e.0)?;
        if !out.status.success() {
            return Err(format!("mke2fs: {}", first_line(&out.stderr)));
        }
        Ok(())
    }

    /// Streams the container's filesystem into `root`, without the device nodes.
    fn export(&self, container: &str, root: &Path) -> Result<(), String> {
        let mut export = Command::new(&self.runtime)
            .args(["export", container])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("export: {e}"))?;
        let stream = export.stdout.take().ok_or("export: no output")?;
        let unpacked = unpack(Stdio::from(stream), root);
        let exported = export.wait().map_err(|e| format!("export: {e}"))?;
        if !exported.success() {
            return Err(format!("{} could not export the image", self.runtime));
        }
        unpacked
    }

    /// Boots a VM and runs `argv` in it; an empty `argv` is the readiness probe.
    fn boot(
        &self,
        disk: &Path,
        job: &JobText,
        broker_socket: &Path,
        deadline: Duration,
        memory_bytes: u64,
    ) -> Result<MicroVmSandbox, StartError> {
        let id = unique();
        let dir = self.config.run_dir.join(&id);
        let refused = |what: &str, e: std::io::Error| StartError::Refused(format!("{what}: {e}"));
        std::fs::create_dir_all(&dir).map_err(|e| refused("the VM's directory", e))?;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| refused("the VM's directory", e))?;
        let fail = |e: StartError| {
            let _ = std::fs::remove_dir_all(&dir);
            e
        };
        let uds = dir.join("v.sock");
        let listen = |port: u32| {
            let path = dir.join(format!("v.sock_{port}"));
            let l = UnixListener::bind(&path).map_err(|e| refused("a vsock listener", e))?;
            l.set_nonblocking(true)
                .map_err(|e| refused("a vsock listener", e))?;
            Ok::<_, StartError>(l)
        };
        let control = listen(CONTROL).map_err(fail)?;
        let stdout = listen(STDOUT).map_err(fail)?;
        let stderr = listen(STDERR).map_err(fail)?;
        std::os::unix::fs::symlink(broker_socket, dir.join(format!("v.sock_{BROKER}")))
            .map_err(|e| fail(refused("the broker's link", e)))?;
        let mem_mib = memory_bytes.div_ceil(1024 * 1024) + GUEST_OVERHEAD_MIB;
        let config = serde_json::json!({
            "boot-source": {
                "kernel_image_path": self.config.kernel,
                "boot_args": BOOT_ARGS,
            },
            "drives": [{
                "drive_id": "rootfs",
                "path_on_host": disk,
                "is_root_device": true,
                "is_read_only": true,
            }],
            "machine-config": { "vcpu_count": VCPUS, "mem_size_mib": mem_mib },
            "vsock": { "guest_cid": 3, "uds_path": uds },
        });
        let config_path = dir.join("vm.json");
        std::fs::write(&config_path, config.to_string())
            .map_err(|e| fail(refused("the VM's configuration", e)))?;
        let child = Command::new(&self.config.firecracker)
            .arg("--no-api")
            .arg("--config-file")
            .arg(&config_path)
            .args(["--id", &format!("hyalos-{id}"), "--level", "Error"])
            // Its own process group, so the operator's Ctrl-C reaches the engine and not the VM;
            // the engine stops it itself (ADR-0053).
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| fail(refused("cannot start firecracker", e)))?;
        let _ = std::fs::write(dir.join("pid"), child.id().to_string());
        let done = Arc::new(AtomicBool::new(false));
        let out = accept_and_drain(stdout, done.clone());
        let err = accept_and_drain(stderr, done.clone());
        let message = job.encode();
        let host = {
            let done = done.clone();
            std::thread::spawn(move || serve_control(control, &message, out, err, &done))
        };
        Ok(MicroVmSandbox {
            id,
            dir,
            child,
            done,
            host: Some(host),
            deadline_at: Instant::now() + deadline,
            stopped: false,
            stop_asked: StopHandle::default(),
            outcome: None,
        })
    }

    /// Boots the probe: a disk with only the init, which sets up and reports exit 0.
    fn probe(&self) -> Result<(), Unavailable> {
        let disk = self.probe_disk().map_err(Unavailable)?;
        let socket_dir = self.config.run_dir.join(format!(".probe-{}", unique()));
        std::fs::create_dir_all(&socket_dir).map_err(|e| Unavailable(e.to_string()))?;
        let socket = socket_dir.join("none.sock");
        let listener = UnixListener::bind(&socket);
        let job = JobText {
            memory_bytes: 64 * 1024 * 1024,
            max_processes: 16,
            backstop: PROBE_TIMEOUT + BACKSTOP,
            workdir: "/".into(),
            argv: Vec::new(),
            env: Vec::new(),
        };
        let result = self
            .boot(&disk, &job, &socket, PROBE_TIMEOUT, 64 * 1024 * 1024)
            .map_err(|e| Unavailable(e.to_string()))
            .map(|mut vm| vm.wait());
        drop(listener);
        let _ = std::fs::remove_dir_all(&socket_dir);
        match result? {
            Outcome {
                ending: Ending::Exited(0),
                ..
            } => Ok(()),
            other => Err(Unavailable(format!(
                "a microVM did not boot and report: {:?} {}",
                other.ending,
                String::from_utf8_lossy(&other.stderr).trim()
            ))),
        }
    }

    fn probe_disk(&self) -> Result<PathBuf, String> {
        let key = self.init_key()?;
        let disk = self.config.cache_dir.join(probe_disk_name(&key));
        if disk.is_file() {
            return Ok(disk);
        }
        let build = self.config.cache_dir.join(format!(".build-{}", unique()));
        let root = build.join("root");
        let made = (|| {
            std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
            add_guest_files(&root, &self.config.init)?;
            let partial = build.join("disk.ext4");
            self.mkfs(&[], &root, &partial, "16M")?;
            std::fs::rename(&partial, &disk).map_err(|e| e.to_string())
        })();
        let _ = std::fs::remove_dir_all(&build);
        if made.is_ok() {
            remove_stale_disks(&self.config.cache_dir, &key);
        }
        made.map(|()| disk)
    }
}

/// The job as the init reads it (`crates/vm-init`).
struct JobText {
    memory_bytes: u64,
    max_processes: u32,
    backstop: Duration,
    workdir: String,
    argv: Vec<String>,
    env: Vec<(String, String)>,
}

impl JobText {
    fn encode(&self) -> Vec<u8> {
        let mut fields = vec![
            PROTOCOL.to_string(),
            self.memory_bytes.to_string(),
            self.max_processes.to_string(),
            self.backstop.as_secs().to_string(),
            self.workdir.clone(),
            self.argv.len().to_string(),
        ];
        fields.extend(self.argv.iter().cloned());
        fields.extend(self.env.iter().map(|(k, v)| format!("{k}={v}")));
        let mut body = Vec::new();
        for f in fields {
            body.extend_from_slice(f.as_bytes());
            body.push(0);
        }
        let mut message = (body.len() as u32).to_be_bytes().to_vec();
        message.extend(body);
        message
    }
}

/// What the guest said about how the program ended.
enum Report {
    Exited(i32),
    /// The init could not run the job, and why.
    Failed(String),
    /// It said nothing: it never booted, or it was killed.
    Silent,
}

struct HostSide {
    report: Report,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Waits for a guest connection on `listener` until `done`.
fn accept(listener: &UnixListener, done: &AtomicBool) -> Option<UnixStream> {
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                let _ = stream.set_nonblocking(false);
                return Some(stream);
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if done.load(Ordering::SeqCst) {
                    return None;
                }
                std::thread::sleep(POLL);
            }
            Err(_) => return None,
        }
    }
}

/// Reads one output stream from the guest to its end, keeping the first [`crate::OUTPUT_LIMIT`]
/// bytes.
fn accept_and_drain(listener: UnixListener, done: Arc<AtomicBool>) -> JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let Some(mut stream) = accept(&listener, &done) else {
            return Vec::new();
        };
        keep(&mut stream)
    })
}

/// Gives the guest its job, takes its report, and once the output is read tells it to end.
fn serve_control(
    listener: UnixListener,
    message: &[u8],
    stdout: JoinHandle<Vec<u8>>,
    stderr: JoinHandle<Vec<u8>>,
    done: &AtomicBool,
) -> HostSide {
    let mut report = Report::Silent;
    let mut stream = accept(&listener, done);
    if let Some(s) = stream.as_mut()
        && s.write_all(message).is_ok()
    {
        let mut line = Vec::new();
        let mut byte = [0u8; 1];
        while line.len() < 4096 {
            match s.read(&mut byte) {
                Ok(1) if byte[0] == b'\n' => break,
                Ok(1) => line.push(byte[0]),
                _ => break,
            }
        }
        let line = String::from_utf8_lossy(&line).into_owned();
        report = match line.split_once(' ') {
            Some(("exit", code)) => code.parse().map_or(Report::Silent, Report::Exited),
            Some(("error", why)) => Report::Failed(why.to_string()),
            _ => Report::Silent,
        };
    }
    // The guest has stopped everything that held the streams, so they end.
    let stdout = stdout.join().unwrap_or_default();
    let mut stderr = stderr.join().unwrap_or_default();
    if let Report::Failed(why) = &report {
        stderr.extend_from_slice(format!("hyalos-vm-init: {why}\n").as_bytes());
    }
    if let Some(mut s) = stream {
        let _ = s.write_all(b"done\n");
    }
    HostSide {
        report,
        stdout,
        stderr,
    }
}

fn unique() -> String {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    format!(
        "{:x}{:x}{:x}",
        std::process::id(),
        nanos,
        COUNT.fetch_add(1, Ordering::SeqCst)
    )
}

fn find_mke2fs() -> Option<PathBuf> {
    ["/usr/sbin/mke2fs", "/sbin/mke2fs", "/usr/bin/mke2fs"]
        .into_iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
}

/// Unpacks the tar stream `stream` into `root`, without the device nodes. Each file keeps the mode
/// the image gave it: `--preserve-permissions`, since tar run by anyone but root narrows every mode
/// by the umask, and a disk made under `umask 077` would be one the job's account cannot read and
/// that later jobs reuse (#662).
fn unpack(stream: Stdio, root: &Path) -> Result<(), String> {
    let tar = Command::new("tar")
        .arg("-x")
        .arg("-C")
        .arg(root)
        .args([
            "--no-same-owner",
            "--preserve-permissions",
            "--exclude=dev/*",
            "--exclude=./dev/*",
        ])
        .stdin(stream)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("tar: {e}"))?;
    if !tar.status.success() {
        return Err(format!("tar: {}", first_line(&tar.stderr)));
    }
    Ok(())
}

/// Adds to the image's tree at `root` the program's mount points, the init from `init` and
/// `/etc/hosts`. Each is given its mode, so the shell's umask never decides what the guest can read
/// (#662). A mount point the image already has keeps the image's mode. `root` itself, the disk's
/// `/`, is `0755`: mke2fs copies its mode.
fn add_guest_files(root: &Path, init: &Path) -> Result<(), String> {
    set_mode(root, 0o755)?;
    for dir in ["proc", "sys", "dev", "tmp", "run", "etc", ".hyalos"] {
        let path = root.join(dir);
        if !path.is_dir() {
            std::fs::create_dir_all(&path).map_err(|e| format!("{dir}: {e}"))?;
            set_mode(&path, 0o755)?;
        }
    }
    let guest_init = root.join(INIT_IN_GUEST);
    std::fs::copy(init, &guest_init).map_err(|e| format!("copy the init: {e}"))?;
    set_mode(&guest_init, 0o755)?;
    // A container runtime writes this at run time; a VM has only its disk.
    let hosts = root.join("etc/hosts");
    let _ = std::fs::remove_file(&hosts);
    std::fs::write(&hosts, "127.0.0.1\tlocalhost\n::1\tlocalhost\n")
        .map_err(|e| format!("/etc/hosts: {e}"))?;
    set_mode(&hosts, 0o644)
}

/// The name the job disk for the image `id` is kept under, made with the init whose key is `key`.
fn job_disk_name(id: &str, key: &str) -> String {
    format!("{}-{key}-{DISK_MAKING}.ext4", &id[..id.len().min(32)])
}

/// The name the readiness probe's disk is kept under, made with the init whose key is `key`.
fn probe_disk_name(key: &str) -> String {
    format!("probe-{key}-{DISK_MAKING}.ext4")
}

/// Removes from `cache_dir` each kept disk that this engine would never open again: a regular file
/// named `*.ext4` whose name does not end with the current init's key and [`DISK_MAKING`] (#670).
/// It runs after a new disk is made, so the cache does not grow with every new init or way of
/// making disks. A VM that has one open goes on reading it until it stops. A disk for an image no
/// longer used, under the current key, is kept: the image may come back. A file it cannot remove
/// is left for the next time; the job does not depend on it. Returns what it removed.
fn remove_stale_disks(cache_dir: &Path, init_key: &str) -> Vec<PathBuf> {
    let current = format!("-{init_key}-{DISK_MAKING}.ext4");
    let mut removed = Vec::new();
    let Ok(entries) = std::fs::read_dir(cache_dir) else {
        return removed;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let stale = name
            .to_str()
            .is_some_and(|n| n.ends_with(".ext4") && !n.ends_with(&current));
        let file = entry.file_type().is_ok_and(|t| t.is_file());
        if stale && file && std::fs::remove_file(entry.path()).is_ok() {
            removed.push(entry.path());
        }
    }
    removed.sort();
    removed
}

/// Sets `path`'s mode exactly; a mode given when a file is made is narrowed by the umask.
fn set_mode(path: &Path, mode: u32) -> Result<(), String> {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Gives the operator read and write on everything under `root`, and search on directories.
fn make_removable(root: &Path) -> Result<(), String> {
    let out = Command::new("chmod")
        .args(["-R", "u+rwX"])
        .arg(root)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("chmod: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("chmod: {}", first_line(&out.stderr)))
    }
}

/// The bytes the files under `root` hold, without following links.
fn tree_size(root: &Path) -> u64 {
    let mut total = 0;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.path().symlink_metadata() else {
                continue;
            };
            if meta.is_dir() {
                stack.push(entry.path());
            }
            total += meta.len().max(4096);
        }
    }
    total
}

impl Substrate for MicroVmSubstrate {
    fn name(&self) -> &'static str {
        "microvm"
    }

    fn recorded_as(&self) -> SubstrateName {
        SubstrateName::new("microvm.firecracker").unwrap_or_else(SubstrateName::unrecorded)
    }

    fn isolation(&self) -> Isolation {
        Isolation::MicroVm
    }

    /// None: Firecracker has no confidential mode, so nothing beneath the host signs the guest.
    fn attestation(&self) -> Attestation {
        Attestation::no_hardware_root()
    }

    fn available(&self) -> Result<(), Unavailable> {
        let c = &self.config;
        for (what, path) in [("kernel", &c.kernel), ("init", &c.init)] {
            if !path.is_file() {
                return Err(Unavailable(format!(
                    "the {what} {} is not there",
                    path.display()
                )));
            }
        }
        let out = self.run(&c.firecracker, &["--version"])?;
        if !out.status.success() {
            return Err(Unavailable(format!(
                "{} did not answer",
                c.firecracker.display()
            )));
        }
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/kvm")
            .map_err(|e| {
                Unavailable(format!(
                    "cannot open /dev/kvm ({e}); add yourself to the kvm group, or the host has no KVM"
                ))
            })?;
        for dir in [&c.cache_dir, &c.run_dir] {
            std::fs::create_dir_all(dir)
                .map_err(|e| Unavailable(format!("{}: {e}", dir.display())))?;
        }
        runtime_answered(&self.runtime, &self.runtime_out(&["version"])?)
    }

    fn ready(&self, image: &str) -> Result<(), Unavailable> {
        if !crate::spec::image_ok(image) {
            return Err(Unavailable(format!(
                "{image:?} is not a plain image reference"
            )));
        }
        self.available()?;
        self.image_id(image).map_err(Unavailable)?;
        self.probe()
    }

    fn start(&self, spec: &SandboxSpec) -> Result<Box<dyn Sandbox>, StartError> {
        spec.validate().map_err(StartError::Spec)?;
        // The VM's only disk is the image's; a job's skills would need another (ADR-0089).
        if spec.skills.is_some() {
            return Err(StartError::Spec(crate::SpecError::SkillsUnsupported));
        }
        self.available().map_err(StartError::Unavailable)?;
        let disk = self.disk_for(&spec.image).map_err(StartError::Refused)?;
        let (mut env, workdir) = self
            .image_settings(&spec.image)
            .map_err(StartError::Refused)?;
        // The spec's environment wins over the image's, as `--env` does for a container.
        env.retain(|(k, _)| !spec.env.contains_key(k));
        env.extend(spec.env.iter().map(|(k, v)| (k.clone(), v.clone())));
        let job = JobText {
            memory_bytes: spec.memory_bytes,
            max_processes: spec.max_processes,
            backstop: spec.deadline + BACKSTOP,
            workdir,
            argv: spec.command.clone(),
            env,
        };
        let vm = self.boot(
            &disk,
            &job,
            &spec.broker_socket,
            spec.deadline,
            spec.memory_bytes,
        )?;
        Ok(Box::new(vm))
    }

    fn existing(&self) -> Result<Vec<String>, Unavailable> {
        let Ok(entries) = std::fs::read_dir(&self.config.run_dir) else {
            return Ok(Vec::new());
        };
        let mut ids: Vec<String> = entries
            .flatten()
            .filter(|e| e.path().join("vm.json").is_file())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        ids.sort();
        Ok(ids)
    }
}

struct MicroVmSandbox {
    id: String,
    dir: PathBuf,
    child: Child,
    /// Set once Firecracker has exited, so threads still waiting for the guest give up.
    done: Arc<AtomicBool>,
    host: Option<JoinHandle<HostSide>>,
    deadline_at: Instant,
    stopped: bool,
    stop_asked: StopHandle,
    outcome: Option<Outcome>,
}

impl MicroVmSandbox {
    fn finish(&mut self) -> HostSide {
        self.done.store(true, Ordering::SeqCst);
        let side = self
            .host
            .take()
            .and_then(|h| h.join().ok())
            .unwrap_or(HostSide {
                report: Report::Silent,
                stdout: Vec::new(),
                stderr: Vec::new(),
            });
        let _ = std::fs::remove_dir_all(&self.dir);
        side
    }
}

impl Sandbox for MicroVmSandbox {
    fn id(&self) -> &str {
        &self.id
    }

    fn wait(&mut self) -> Outcome {
        if let Some(done) = &self.outcome {
            return done.clone();
        }
        let (deadline_hit, lost) = watch(
            &mut self.child,
            &mut self.stopped,
            &self.stop_asked,
            self.deadline_at,
            |child| {
                let _ = child.kill();
            },
        );
        let _ = self.child.wait();
        let side = self.finish();
        let code = match side.report {
            Report::Exited(code) => Some(code),
            Report::Failed(_) | Report::Silent => None,
        };
        let ending = Ending::of(self.stopped, deadline_hit, lost, code);
        let outcome = Outcome {
            ending,
            stdout: side.stdout,
            stderr: side.stderr,
        };
        self.outcome = Some(outcome.clone());
        outcome
    }

    fn stop(&mut self) {
        if self.outcome.is_none() {
            self.stopped = true;
            let _ = self.child.kill();
        }
    }

    fn stop_handle(&self) -> StopHandle {
        self.stop_asked.clone()
    }
}

// A VM that is dropped without being waited for must not outlive the engine's interest in it.
impl Drop for MicroVmSandbox {
    fn drop(&mut self) {
        if self.outcome.is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
            let _ = self.finish();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_job_is_a_length_and_nul_terminated_fields() {
        let job = JobText {
            memory_bytes: 5,
            max_processes: 6,
            backstop: Duration::from_secs(7),
            workdir: "/w".into(),
            argv: vec!["sh".into(), "-c".into(), "a b".into()],
            env: vec![("A".into(), "x=y".into())],
        };
        let message = job.encode();
        let body = b"1\x005\x006\x007\x00/w\x003\x00sh\x00-c\x00a b\x00A=x=y\x00";
        assert_eq!(&message[..4], (body.len() as u32).to_be_bytes());
        assert_eq!(&message[4..], body);
    }

    #[test]
    fn a_microvm_driver_names_itself() {
        let config = MicroVmConfig {
            firecracker: "/nonexistent/firecracker".into(),
            kernel: "/nonexistent/vmlinux".into(),
            init: "/nonexistent/init".into(),
            cache_dir: "/tmp".into(),
            run_dir: "/tmp".into(),
        };
        let d = MicroVmSubstrate::new(config, "docker");
        assert_eq!(d.name(), "microvm");
        assert_eq!(d.isolation(), Isolation::MicroVm);
        assert_eq!(d.recorded_as().as_str(), "microvm.firecracker");
        assert!(d.available().is_err());
    }

    fn mode(path: &Path) -> u32 {
        std::fs::symlink_metadata(path)
            .unwrap()
            .permissions()
            .mode()
            & 0o7777
    }

    /// In the child `passes_under_umask_077` starts, checks that the umask really is 077: a file
    /// made with mode 0666 comes out 0600.
    fn umask_is_077_in_child(dir: &Path) {
        if std::env::var_os("HYALOS_TEST_UMASK_077").is_some() {
            let probe = dir.join("umask-probe");
            std::fs::write(&probe, b"").unwrap();
            assert_eq!(mode(&probe), 0o600, "the child's umask is not 077");
            std::fs::remove_file(probe).unwrap();
        }
    }

    /// Runs this binary's test `name` again in a child whose umask is 077, and checks that it ran
    /// and passed (#662).
    fn passes_under_umask_077(name: &str) {
        let out = Command::new("sh")
            .args(["-c", "umask 077 && exec \"$0\" \"$@\""])
            .arg(std::env::current_exe().unwrap())
            .args(["--exact", name, "--test-threads=1"])
            .env("HYALOS_TEST_UMASK_077", "1")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success() && stdout.contains("1 passed"),
            "{stdout}{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    #[test]
    fn the_disk_tree_keeps_the_image_modes_and_sets_its_own() {
        let dir = std::env::temp_dir().join(format!("hyalos-microvm-modes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (image, root, init) = (dir.join("image"), dir.join("root"), dir.join("init"));
        std::fs::create_dir_all(image.join("etc")).unwrap();
        std::fs::create_dir_all(image.join("tmp")).unwrap();
        std::fs::create_dir_all(&root).unwrap();
        umask_is_077_in_child(&dir);
        std::fs::write(image.join("etc/gitconfig"), "[safe]\n").unwrap();
        std::fs::write(&init, b"init").unwrap();
        for (path, m) in [
            (&image, 0o700),
            (&image.join("etc"), 0o755),
            (&image.join("etc/gitconfig"), 0o644),
            (&image.join("tmp"), 0o1777),
            (&init, 0o700),
        ] {
            set_mode(path, m).unwrap();
        }
        // The image's filesystem, as the runtime's `export` streams it.
        let mut tar = Command::new("tar")
            .arg("-c")
            .arg("-C")
            .arg(&image)
            .arg(".")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stream = tar.stdout.take().unwrap();
        unpack(Stdio::from(stream), &root).unwrap();
        assert!(tar.wait().unwrap().success());
        add_guest_files(&root, &init).unwrap();
        for (path, want) in [
            ("", 0o755),
            ("etc", 0o755),
            ("etc/gitconfig", 0o644),
            ("tmp", 0o1777),
            ("proc", 0o755),
            ("sys", 0o755),
            ("run", 0o755),
            (".hyalos", 0o755),
            (INIT_IN_GUEST, 0o755),
            ("etc/hosts", 0o644),
        ] {
            assert_eq!(mode(&root.join(path)), want, "/{path}");
        }
        let _ = make_removable(&dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_disks_this_engine_would_open_again_are_kept() {
        let dir = std::env::temp_dir().join(format!("hyalos-microvm-stale-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("dir.ext4")).unwrap();
        std::fs::create_dir_all(dir.join(".build-1")).unwrap();
        let key = "0123456789abcdef";
        // The names the driver itself gives, so a change to them that pruning would not keep fails.
        let kept = [
            job_disk_name(&"a".repeat(64), key),
            job_disk_name("bbbb", key),
            probe_disk_name(key),
            "notes.txt".to_string(),
        ];
        let stale = [
            format!("aaaa-{key}.ext4"),
            format!("probe-{key}.ext4"),
            format!("aaaa-fedcba9876543210-{DISK_MAKING}.ext4"),
            format!("probe-fedcba9876543210-{DISK_MAKING}.ext4"),
            format!("aaaa-{key}-m1.ext4"),
        ];
        for name in kept.iter().chain(&stale) {
            std::fs::write(dir.join(name), b"disk").unwrap();
        }
        std::os::unix::fs::symlink(dir.join("notes.txt"), dir.join("link.ext4")).unwrap();
        let mut want: Vec<PathBuf> = stale.iter().map(|n| dir.join(n)).collect();
        want.sort();
        assert_eq!(remove_stale_disks(&dir, key), want);
        for name in kept
            .iter()
            .map(String::as_str)
            .chain(["dir.ext4", ".build-1", "link.ext4"])
        {
            assert!(dir.join(name).symlink_metadata().is_ok(), "{name} was kept");
        }
        for name in &stale {
            assert!(!dir.join(name).exists(), "{name} was removed");
        }
        assert_eq!(remove_stale_disks(&dir, key), Vec::<PathBuf>::new());
        assert_eq!(
            remove_stale_disks(&dir.join("absent"), key),
            Vec::<PathBuf>::new()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_disk_made_under_umask_077_is_readable_by_the_guest() {
        passes_under_umask_077(
            "microvm::tests::the_disk_tree_keeps_the_image_modes_and_sets_its_own",
        );
    }
}

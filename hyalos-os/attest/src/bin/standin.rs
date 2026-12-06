//! A stand-in for the model provider, for tests only. It never contacts the real provider.
//!
//! `standin <root file> <server name> [--present <name>] [--reply plain|chunked] [--status <code>]
//! [--statuses <code,code,...>] [--quiet] [--drop]` makes a test root and a certificate, writes the root's DER bytes to the
//! file, listens on a local port, and prints `listening <address>`. It answers every request with
//! one fixed typed reply, and exits when its standard input closes, so it cannot outlive the test
//! that started it.
//!
//! `--present` puts another name on the certificate. `--reply` sends the body plain or chunked.
//! `--status` answers with that error status. `--statuses` answers one status per request, in the
//! order the connections arrive, then 500 after the list ends, and overrides `--status`. `--quiet` reads the request and never answers.
//! `--drop` reads the request and closes the connection with no reply.
//!
//! `--answer <text>` replies `{"answer":<text>}`, the text inserted as raw JSON, so `true`, `3` and
//! `"bug"` give a boolean, a number and a string, and any other text an out-of-type or malformed
//! reply: the version 5 reply. Without it the reply is `{"label":"bug"}`, versions 1 to 4's.
//! `--delay <ms>` waits that long after reading a request before replying (design.md §2.11).
//! `--root-key <file>` signs the root with that PKCS#8 PEM key in place of a fresh one, so a test's
//! committed root certificate still names the root the leaf is signed by.
//!
//! `standin other-release <directory> <operator's transport public key>` is a peer on the link
//! that runs another release: it prints `transport <key>` and `listening <address>`, and answers
//! every enrolled first message with `release`.

use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, KeyPair, KeyUsagePurpose};
use std::{
    io::Read,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        ServerConfig,
        pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
    },
};

const REPLY: &str = r#"{"id":"msg_standin","type":"message","role":"assistant","model":"standin","content":[{"type":"text","text":"{\"label\":\"bug\"}"}],"stop_reason":"end_turn"}"#;

/// The reply for `--answer <text>`: the text as the typed answer's raw JSON value.
fn answer_reply(text: &str) -> String {
    let typed = format!(r#"{{"answer":{text}}}"#);
    serde_json::json!({
        "id": "msg_standin",
        "type": "message",
        "role": "assistant",
        "model": "standin",
        "content": [{"type": "text", "text": typed}],
        "stop_reason": "end_turn",
    })
    .to_string()
}

type Failure = Box<dyn std::error::Error + Send + Sync>;

/// How this stand-in behaves, from its command line.
#[derive(Clone, Default)]
struct Controls {
    present: Option<String>,
    chunked: bool,
    status: Option<u16>,
    /// The list of statuses and the position in it, shared by every connection.
    statuses: Option<Arc<(Vec<u16>, AtomicUsize)>>,
    quiet: bool,
    drop: bool,
    /// The raw JSON of a version 5 reply's `answer`.
    answer: Option<String>,
    delay: Option<std::time::Duration>,
    /// A PKCS#8 PEM file holding the root's key.
    root_key: Option<String>,
}

fn controls(mut args: impl Iterator<Item = String>) -> Result<Controls, Failure> {
    let mut controls = Controls::default();
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--present" => controls.present = Some(args.next().ok_or("--present needs a name")?),
            "--reply" => {
                controls.chunked = match args.next().as_deref() {
                    Some("plain") => false,
                    Some("chunked") => true,
                    _ => return Err("--reply is plain or chunked".into()),
                }
            }
            "--status" => {
                controls.status = Some(args.next().ok_or("--status needs a code")?.parse()?)
            }
            "--statuses" => {
                let list = args.next().ok_or("--statuses needs a list")?;
                let codes = list
                    .split(',')
                    .map(str::parse)
                    .collect::<Result<Vec<u16>, _>>()?;
                controls.statuses = Some(Arc::new((codes, AtomicUsize::new(0))));
            }
            "--quiet" => controls.quiet = true,
            "--drop" => controls.drop = true,
            "--root-key" => controls.root_key = Some(args.next().ok_or("--root-key needs a file")?),
            "--answer" => controls.answer = Some(args.next().ok_or("--answer needs a value")?),
            "--delay" => {
                let ms: u64 = args.next().ok_or("--delay needs milliseconds")?.parse()?;
                controls.delay = Some(std::time::Duration::from_millis(ms));
            }
            _ => return Err("unknown control".into()),
        }
    }
    Ok(controls)
}

fn acceptor(root_file: &str, name: &str, root_key: Option<&str>) -> Result<TlsAcceptor, Failure> {
    let root_key = match root_key {
        Some(file) => KeyPair::from_pem(&std::fs::read_to_string(file)?)?,
        None => KeyPair::generate()?,
    };
    let mut root = CertificateParams::new(Vec::<String>::new())?;
    root.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    root.key_usages = vec![
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::DigitalSignature,
    ];
    root.distinguished_name
        .push(DnType::CommonName, "hyalos stand-in test root");
    let root = root.self_signed(&root_key)?;
    let key = KeyPair::generate()?;
    let mut leaf = CertificateParams::new(vec![name.to_string()])?;
    leaf.distinguished_name.push(DnType::CommonName, name);
    let leaf = leaf.signed_by(&key, &root, &root_key)?;
    std::fs::write(root_file, root.der())?;
    let config = ServerConfig::builder_with_provider(Arc::new(
        tokio_rustls::rustls::crypto::ring::default_provider(),
    ))
    .with_protocol_versions(&[&tokio_rustls::rustls::version::TLS12])?
    .with_no_client_auth()
    .with_single_cert(
        vec![CertificateDer::from(leaf.der().to_vec())],
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der())),
    )?;
    Ok(TlsAcceptor::from(Arc::new(config)))
}

/// Reads one request to the end of its body, then sends the fixed reply and closes.
async fn serve(
    acceptor: TlsAcceptor,
    socket: tokio::net::TcpStream,
    controls: Controls,
) -> Result<(), Failure> {
    let mut tls = acceptor.accept(socket).await?;
    let mut request = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let read = tls.read(&mut chunk).await?;
        if read == 0 {
            return Err("the request ended early".into());
        }
        request.extend_from_slice(&chunk[..read]);
        let Some(head) = request.windows(4).position(|w| w == b"\r\n\r\n") else {
            continue;
        };
        let length = String::from_utf8_lossy(&request[..head])
            .lines()
            .find_map(|line| {
                line.strip_prefix("content-length: ")
                    .and_then(|n| n.trim().parse::<usize>().ok())
            })
            .unwrap_or(0);
        if request.len() >= head + 4 + length {
            break;
        }
    }
    if controls.quiet {
        std::future::pending::<()>().await;
    }
    if controls.drop {
        return Ok(());
    }
    if let Some(delay) = controls.delay {
        tokio::time::sleep(delay).await;
    }
    let reply_body = controls
        .answer
        .as_deref()
        .map_or_else(|| REPLY.to_string(), answer_reply);
    let code = match &controls.statuses {
        Some(listed) => Some(
            listed
                .0
                .get(listed.1.fetch_add(1, Ordering::SeqCst))
                .copied()
                .unwrap_or(500),
        ),
        None => controls.status,
    };
    let status = code
        .filter(|code| *code != 200)
        .map_or("200 OK".to_string(), |code| format!("{code} Refused"));
    let reply = if controls.chunked {
        let (first, rest) = reply_body.split_at(reply_body.len() / 2);
        format!(
            "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n{:x}\r\n{first}\r\n{:x}\r\n{rest}\r\n0\r\n\r\n",
            first.len(),
            rest.len()
        )
    } else {
        format!(
            "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{reply_body}",
            reply_body.len()
        )
    };
    tls.write_all(reply.as_bytes()).await?;
    tls.shutdown().await?;
    Ok(())
}

async fn other_release(directory: &str, operator: &str) -> Result<(), Failure> {
    let me = attest::link::Identity::make_or_load(
        &std::path::Path::new(directory).join("transport.key"),
    )
    .map_err(|_| "no transport key")?;
    let acceptor = attest::link::acceptor(&me, operator).map_err(|_| "cannot set up the link")?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    println!("transport {}", me.public);
    println!("listening {}", listener.local_addr()?);
    stop_with_stdin();
    loop {
        let (socket, _) = listener.accept().await?;
        let acceptor = acceptor.clone();
        tokio::spawn(async move {
            let Ok(mut tls) = acceptor.accept(socket).await else {
                return;
            };
            if attest::link::read_line(&mut tls, attest::link::first_line_limit())
                .await
                .is_ok()
            {
                let _ = attest::link::write_line(&mut tls, "release").await;
                let _ = tls.shutdown().await;
            }
        });
    }
}

/// Ends this program when the test that started it ends.
fn stop_with_stdin() {
    std::thread::spawn(|| {
        let _ = std::io::stdin().read_to_end(&mut Vec::new());
        std::process::exit(0);
    });
}

#[tokio::main]
async fn main() -> Result<(), Failure> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("other-release") {
        let (Some(directory), Some(operator)) = (args.get(2), args.get(3)) else {
            return Err("usage: standin other-release <directory> <operator public key>".into());
        };
        return other_release(directory, operator).await;
    }
    let (Some(root_file), Some(name)) = (args.get(1), args.get(2)) else {
        return Err("usage: standin <root file> <server name>".into());
    };
    let controls = controls(args.iter().skip(3).cloned())?;
    let acceptor = acceptor(
        root_file,
        controls.present.as_deref().unwrap_or(name),
        controls.root_key.as_deref(),
    )?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    println!("listening {}", listener.local_addr()?);
    stop_with_stdin();
    loop {
        let (socket, _) = listener.accept().await?;
        let (acceptor, controls) = (acceptor.clone(), controls.clone());
        tokio::spawn(async move {
            let _ = serve(acceptor, socket, controls).await;
        });
    }
}

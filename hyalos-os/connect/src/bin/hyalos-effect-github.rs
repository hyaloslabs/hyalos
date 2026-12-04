//! Effect kind `0` (`hyalos-os/EFFECTS.md`): posts the body on standard input as one comment on the
//! issue or pull request its two arguments name, `<owner/repo> <issue>`, with the GitHub token on
//! descriptor 3, and prints the comment's URL. Any failure is exit 1 with nothing printed.

#![forbid(unsafe_code)]

use hyalos_connect::{Failed, TIMEOUT, body, credential, finish, github, origin, silence};

fn main() {
    silence();
    #[cfg(feature = "test-switches")]
    if std::env::var_os("HYALOS_TEST_CONNECT_PANIC").is_some() {
        panic!("test switch");
    }
    finish(run());
}

fn run() -> Result<String, Failed> {
    let args: Vec<_> = std::env::args_os()
        .skip(1)
        .map(|a| a.into_string())
        .collect();
    let [Ok(repo), Ok(issue)] = &args[..] else {
        return Err(Failed);
    };
    let to = github::destination(repo, issue)?;
    let token = credential()?;
    let body = body(std::io::stdin().lock())?;
    let origin = origin(github::ORIGIN, std::env::var);
    github::send(&origin, &to, &token, &body, TIMEOUT)
}

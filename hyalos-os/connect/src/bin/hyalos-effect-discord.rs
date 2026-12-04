//! Effect kind `1` (`hyalos-os/EFFECTS.md`): posts the body on standard input as one Discord
//! message to the webhook whose URL is on descriptor 3, and prints `discord:<id>`. It takes no
//! argument. Any failure is exit 1 with nothing printed.

#![forbid(unsafe_code)]

use hyalos_connect::{Failed, TIMEOUT, body, credential, discord, finish, origin, silence};

fn main() {
    silence();
    #[cfg(feature = "test-switches")]
    if std::env::var_os("HYALOS_TEST_CONNECT_PANIC").is_some() {
        panic!("test switch");
    }
    finish(run());
}

fn run() -> Result<String, Failed> {
    if std::env::args_os().len() != 1 {
        return Err(Failed);
    }
    let url = credential()?;
    discord::path(&url)?;
    let body = body(std::io::stdin().lock())?;
    let origin = origin(discord::ORIGIN, std::env::var);
    discord::send(&origin, &url, &body, TIMEOUT)
}

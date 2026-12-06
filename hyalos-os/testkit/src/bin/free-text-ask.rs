//! A test-only attest tool: the real program, sending the bytes of the file `HYALOS_TEST_FREE_TEXT_BODY`
//! names in place of the request template (ADR-028; it replaces ADR-023's `free-text-notary`). It
//! exists because the real tool never sends a request other than the template, so the audit's
//! refusal of one could not otherwise be reached: a real, unmodified notary signs it blind. The
//! hook is defined only here, so `attest` cannot compile with the `free-text` feature on. It holds no
//! key of its own.

#[allow(dead_code)]
#[path = "../../../attest/src/main.rs"]
mod tool;

/// The request to send in place of the template: the named file's bytes, as text.
pub(crate) fn free_text_body() -> anyhow::Result<String> {
    use anyhow::Context as _;
    let file =
        std::env::var("HYALOS_TEST_FREE_TEXT_BODY").context("set HYALOS_TEST_FREE_TEXT_BODY")?;
    std::fs::read_to_string(file).context("cannot read the free-text body")
}

fn main() -> std::process::ExitCode {
    tool::main()
}

//! The driving agent's credential (ADR-0010, ADR-0068): what the log records about one.
//!
//! The credential itself is a secret the operator gives the agent once. The log holds only its
//! SHA-256 (a [`crate::Digest`]), a name for the operator to recognise it by, and who issued or
//! revoked it, so the log and every backup of it can be read without exposing it.

pub const MAX_AGENT_NAME_LEN: usize = 64;

/// What the operator calls an agent's credential, such as `claude-code`: 1 to 64 lowercase letters,
/// digits, `.`, `_` and `-`. Like a [`crate::ReasonCode`] it cannot carry free text.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AgentName(String);

impl AgentName {
    pub fn new(name: &str) -> Option<Self> {
        crate::is_code(name, MAX_AGENT_NAME_LEN).then(|| Self(name.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

text_type!(
    AgentName,
    "an agent name is 1 to 64 characters of lowercase letters, digits, '.', '_' and '-'"
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_a_short_code_and_reads_back_only_if_valid() {
        assert!(AgentName::new("claude-code").is_some());
        for bad in ["", "Claude", "a b", "a/b", &"x".repeat(65)] {
            assert!(AgentName::new(bad).is_none(), "{bad}");
        }
        let name: AgentName = serde_json::from_str(r#""hermes.1""#).unwrap();
        assert_eq!(serde_json::to_string(&name).unwrap(), r#""hermes.1""#);
        assert!(serde_json::from_str::<AgentName>(r#""Hermes""#).is_err());
    }
}

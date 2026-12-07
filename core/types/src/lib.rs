//! Shared domain types: ids, provenance, verdicts, manifests, event envelopes, channel messages. No I/O.
//!
//! Layout rule (ADR-0017): this crate depends on no other workspace crate.

/// Whether `text` is 1 to `max` bytes of lowercase letters, digits, `.`, `_` and `-`: a short code,
/// which cannot carry free text (ADR-0003).
pub(crate) fn is_code(text: &str, max: usize) -> bool {
    let plain = |b: u8| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'-');
    !text.is_empty() && text.len() <= max && text.bytes().all(plain)
}

/// `Display` as the bare text, `Debug` as `Name(text)`, and serde as a string read back through the
/// type's `new`, refused with `$what`: the impls every short text type of this crate shares.
macro_rules! text_type {
    ($name:ident, $what:literal) => {
        impl ::std::fmt::Display for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl ::std::fmt::Debug for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                write!(f, "{}({})", stringify!($name), self.0)
            }
        }

        impl ::serde::Serialize for $name {
            fn serialize<S: ::serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(&self.0)
            }
        }

        impl<'de> ::serde::Deserialize<'de> for $name {
            fn deserialize<D: ::serde::Deserializer<'de>>(
                deserializer: D,
            ) -> Result<Self, D::Error> {
                let text = <String as ::serde::Deserialize>::deserialize(deserializer)?;
                $name::new(&text).ok_or_else(|| <D::Error as ::serde::de::Error>::custom($what))
            }
        }
    };
}

pub mod agent;
pub mod approval;
pub mod capability;
pub mod digest;
pub mod entropy;
pub mod event;
pub mod forge;
pub mod hex;
pub mod ids;
pub mod manifest;
pub mod merge;
pub mod origin;
pub mod plugin;
pub mod prompt;
pub mod provenance;
pub mod reason;
pub mod schema;
pub mod snapshot;
pub mod stakes;
pub mod substrate;
pub mod time;
pub mod wire;
pub mod workflow;
pub mod writers;

pub use agent::AgentName;
pub use approval::{OperatorApproval, OperatorKey, OperatorPublic, SIGNED_SINCE, Signed};
pub use capability::{
    CAPABILITY_VERSION, Capabilities, CapabilityError, Diff, MAX_CAPABILITY_DOCUMENT,
};
pub use digest::Digest;
pub use entropy::{Entropy, SeededRng};
pub use event::{
    CredentialTier, Event, EventError, Gate, HoldReason, JobOutcome, MAX_POLICY_DOCUMENT,
    Resolution,
};
pub use forge::ForgeToken;
pub use ids::{AgentId, HoldId, JobId, TaskId};
pub use manifest::{
    Approval, Budget, MANIFEST_VERSION, Manifest, ManifestError, ManifestKey, ManifestPublicKey,
    OpenError, Role, SignedManifest, flow,
};
pub use merge::{CommitSha, MergeMethod};
pub use origin::Origin;
pub use plugin::{Grant, IndexLocation, InstallPolicy, PluginName, PluginSource, PluginVersion};
pub use prompt::{ActorPrompt, Choice, Choices, ReaderPrompt, Sourced, Typed};
pub use provenance::{
    ForgeIssue, ForgeText, IssueState, ModelText, OperatorText, PluginText, Provenance, StepInputs,
};
pub use reason::{Answer, ReasonCode};
pub use schema::{Schema, Upcast, UpcastFn, Value};
pub use snapshot::{
    AgentImage, HandleImage, ImageError, PolicyImage, RevokedImage, STATE_VERSION, StateImage,
};
pub use stakes::{Sensitive, Stakes, Tier, Touches};
pub use substrate::{Attestation, SubstrateName};
pub use time::{Clock, Timestamp};
pub use workflow::{Checked, TypedValue, Workflow, WorkflowError};
pub use writers::{Permission, Writers};

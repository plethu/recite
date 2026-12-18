//! Revision-independent anchors for session positions.
//!
//! Table indices identify a position only within the exact compiled payload
//! a session runs against. Statement keys, block digests and resume anchors
//! describe the same position through authored block, line and choice IDs and
//! statement signatures. Saving records them, and resume compares them with a
//! patched asset.

mod digest;
mod key;
mod position;

pub(crate) use digest::{BlockDigests, DIGEST_ALGORITHM, Digest, DigestCache};
pub(crate) use key::{Landmark, Signature, StatementKey, statement_key, statement_landmark};
pub(crate) use position::{Branch, PositionAnchor, ResumeAnchor, resume_anchor};

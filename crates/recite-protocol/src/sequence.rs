//! Record order belongs to a CLI output stream, independently of build freshness.
#[derive(Clone, Copy, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct RecordSequence(pub(crate) u64);
impl RecordSequence {
    pub fn advance(&mut self) {
        self.0 += 1;
    }
}

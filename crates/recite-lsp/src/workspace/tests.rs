use super::{LspWorkspace, SnapshotGeneration, schema_index::SchemaIndex};

impl LspWorkspace {
    pub(crate) fn exhaust_generation_for_test(&mut self) {
        self.generation = SnapshotGeneration(u64::MAX);
    }

    /// The first partition's schema that has a summary, for tests that inspect one project.
    pub(crate) fn schema(&self) -> &SchemaIndex {
        &self
            .partitions
            .values()
            .find(|partition| partition.schema.summary().is_some())
            .or_else(|| self.partitions.values().next())
            .expect("workspace always has a partition")
            .schema
    }
}

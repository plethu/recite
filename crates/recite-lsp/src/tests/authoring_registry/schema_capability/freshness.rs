use crate::features::schema_hover;
pub(super) fn assert_absent_content_fingerprint(catalog: &recite_ui::UiCatalog) {
    let producer = recite_core::schema::ProducerIdentity::new("adapter", "generated")
        .expect("producer identity");
    let fingerprint =
        recite_core::schema::ProducerFingerprint::new("items", "fixture", "blake3", "items-v1");
    let mut schema = recite_core::schema::ProjectSchema::empty_v1();
    schema.producer_metadata = Some({
        let mut metadata = recite_core::schema::ProducerMetadata::default();
        metadata.producer = Some(producer);
        metadata.producer_fingerprints = vec![fingerprint.clone()];
        metadata
    });
    let summary = recite_compiler::authoring::SchemaSummary::from_schema(&schema);
    let detail = schema_hover::hover_detail(None, &summary, &[fingerprint], catalog);

    assert!(detail.contains("ABSENT-CONTENT"));
    assert!(detail.contains("items-v1"));
}

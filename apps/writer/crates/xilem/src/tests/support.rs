use masonry::testing::TestHarness;
pub(crate) use recite_writer_app::test_support::{
    finish_navigation, finish_work, open, project, save, schema_project,
};
pub(crate) mod mounted;
pub(crate) mod walks;
pub(crate) mod worker;
pub(crate) mod writer;

/// The accessibility node of the widget `id`.
///
/// Tests find controls by their accessible names, so they hold widget ids rather than the tags
/// the harness's own lookups take; a widget's node has the widget's id.
pub(crate) fn access_node<W: masonry::core::Widget>(
    harness: &TestHarness<W>,
    id: masonry::core::WidgetId,
) -> Option<accesskit_consumer::NodeRef<'_>> {
    harness.access_tree().state().node_by_tree_local_id(
        masonry::accesskit::NodeId(id.to_raw()),
        masonry::accesskit::TreeId::ROOT,
    )
}

pub(crate) fn native_label<W: masonry::core::Widget>(
    harness: &TestHarness<W>,
    id: masonry::core::WidgetId,
) -> Option<String> {
    access_node(harness, id)?.label()
}

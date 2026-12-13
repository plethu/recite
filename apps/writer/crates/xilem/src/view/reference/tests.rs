use crate::presentation::Type;
use crate::tests::support::{self, mounted::Query, writer::mount_writer};

#[test]
fn a_pinned_reference_names_a_speaker_by_display_name_wrapped_to_its_caption() {
    const NAME: &str = "Harbourmaster Ilse Marrow of the Lower Quay";
    let directory = support::schema_project(
        &format!(r#"{{"schema_version":1,"speakers":{{"ilse":{{"display_name":"{NAME}"}}}}}}"#),
        ":: start default\n> speaker=ilse @first\n  The tide's turned.\n-> END\n",
    )
    .unwrap();
    let mut writer = support::open(&directory).unwrap();
    writer.publish_reference().unwrap();
    let mut mounted = mount_writer(writer);
    let caption = mounted.get(Query::new().value(NAME));
    let shown = mounted.harness().get_widget(caption).ctx().border_box();
    let scale = mounted.state().ui_scale();
    let size = f64::from(Type::Meta.size(scale));
    assert!(shown.width() <= 120. * f64::from(scale), "{shown:?}");
    assert!(shown.height() > 2. * size, "the name wraps: {shown:?}");
}

use super::{label, label_id};
use recite_config::WriterCommand as C;
use recite_ui::{DEFAULT_RESOURCE, UiCatalog};
use unic_langid::langid;

#[test]
fn command_labels_use_catalogue_wording() {
    let labels = [
        (C::Sidebar, "Show or hide the scene list"),
        (C::CopyLink, "Copy link"),
        (C::Coverage, "Check coverage"),
        (C::Back, "Back"),
        (C::Forward, "Forward"),
        (C::Find, "Find scene or beat"),
        (C::NextMatch, "Next search match"),
        (C::PreviousMatch, "Previous search match"),
        (C::PaneLeft, "Focus pane left"),
        (C::PaneRight, "Focus pane right"),
        (C::PaneUp, "Focus pane above"),
        (C::PaneDown, "Focus pane below"),
        (C::Close, "Close application"),
    ];
    let mut alternative = DEFAULT_RESOURCE.to_owned();
    for (command, wording) in labels {
        assert_eq!(label(command, false), wording, "{command:?}");
        alternative = alternative.replace(
            &format!(" = {wording}\n"),
            &format!(" = Alternate wording for {wording}\n"),
        );
    }
    let catalogue = UiCatalog::from_resources(
        langid!("en-GB"),
        [
            (langid!("en-US"), DEFAULT_RESOURCE.to_owned()),
            (langid!("en-GB"), alternative),
        ],
    )
    .unwrap();
    assert_eq!(catalogue.locale(), "en-GB");
    for (command, wording) in labels {
        assert_eq!(
            catalogue.text(label_id(command, false)),
            format!("Alternate wording for {wording}"),
            "{command:?}"
        );
    }
}

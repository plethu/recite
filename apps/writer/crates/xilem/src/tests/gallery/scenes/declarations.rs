//! The declarations sheet with an input chosen, after the sheet's opening still.
use super::*;

pub(super) fn chosen_input<V: WidgetView<App, Widget = Passthrough>>(
    stage: &mut Stage<App, V>,
    record: &mut Recorder,
) {
    if !stage.activate("tickets · Input") {
        stage.warnings.push("no tickets input to choose".into());
    }
    stage.settle();
    // In a narrow window the detail sits below the list.
    stage.scroll_into_view("Whole number");
    stage.shot(record, "Declarations, an input chosen");
}

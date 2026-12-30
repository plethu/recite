use crate::keyed::keyed;
use crate::tests::support::mounted::Logic;
use masonry::core::WidgetId;
use xilem::WidgetView;
use xilem::testing::{Query, ViewHarness};
use xilem::views::{flex_col, text_button, text_input};

/// A document's draft field, keyed by which document it edits.
type Draft = (u64, String);

fn page(draft: &mut Draft) -> impl WidgetView<Draft> + use<> {
    flex_col((
        text_button("Next document", |draft: &mut Draft| draft.0 += 1),
        keyed(
            draft.0,
            text_input(draft.1.clone(), |draft: &mut Draft, text| draft.1 = text),
        ),
    ))
}

fn field(mounted: &mut ViewHarness<Draft, impl Logic<Draft>>) -> WidgetId {
    let tag = mounted.get(Query::new().matching(|node| node.is_text_input()));
    mounted.harness().get_widget(tag).id()
}

#[test]
fn identity_changes_replace_native_fields_and_reject_messages_from_retired_fields() {
    let mut mounted = ViewHarness::new((0, "Equal text".to_owned()), page);
    let old = field(&mut mounted);
    mounted.state_mut().1 = "Equal text".to_owned();
    mounted.settle();
    assert_eq!(
        field(&mut mounted),
        old,
        "ordinary updates retain native editing state"
    );
    // An edit queued behind a change of document, as one frame's input can be: the change
    // replaces the field before the edit reaches it.
    let typing = mounted.harness_mut().make_dyn_tag_for_widget(old);
    mounted.harness_mut().focus_on(typing);
    let next = mounted.get("Next document");
    mounted.harness_mut().accessibility_click_on(next);
    mounted.harness_mut().keyboard_type_chars("!");
    mounted.settle();
    let new = field(&mut mounted);
    assert_ne!(
        old, new,
        "equal text cannot make two document fields share native history"
    );
    assert_eq!(
        mounted.state().1,
        "Equal text",
        "the retired field's edit is refused"
    );
    let typing = mounted.harness_mut().make_dyn_tag_for_widget(new);
    mounted.harness_mut().focus_on(typing);
    mounted.harness_mut().keyboard_type_chars("!");
    mounted.settle();
    assert!(
        mounted.state().1.contains('!'),
        "the current field's edit is kept"
    );
}

use super::*;
use crate::keyed::keyed;
use crate::presentation::text_button;
use crate::tests::support;
use recite_writer_session::map::synopsis;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use xilem::core::MessageProxy;
use xilem::core::views::fork;
use xilem::masonry::{
    core::WidgetId,
    testing::{TestHarness, TestHarnessParams},
    widgets::{Button, Passthrough},
};
use xilem::testing::ViewHarness;
use xilem::views::task_raw;

/// Each card's proxies, in the order its rows were built.
type Proxies = Arc<Mutex<BTreeMap<String, Vec<MessageProxy<String>>>>>;

fn nodes<const N: usize>(indices: [usize; N]) -> Vec<NodeIndex> {
    indices.map(NodeIndex::new).to_vec()
}

/// Cards whose rows each run a task, as a row with background work would: the task's proxy
/// addresses the row that built it, and its messages set the status.
fn collection(
    graph: &Topology,
    indices: &[NodeIndex],
    proxies: &Proxies,
) -> impl WidgetView<Writer, Widget = Passthrough> + use<> {
    let children = indices
        .iter()
        .map(|index| {
            let prose = synopsis::synopsis(&graph.block(*index).entries).prose;
            let (response, proxies, name) = (prose.clone(), proxies.clone(), prose.clone());
            (
                key(graph, *index),
                fork(
                    text_button(1., prose, move |writer: &mut Writer| {
                        writer.status = response.clone()
                    }),
                    task_raw(
                        move |proxy, _: &mut Writer| {
                            let mut proxies = proxies.lock().unwrap();
                            proxies.entry(name.clone()).or_default().push(proxy);
                            async {}
                        },
                        |writer: &mut Writer, message: String| writer.status = message,
                    ),
                ),
            )
        })
        .collect();
    keyed((), cards(children))
}
fn button(harness: &TestHarness<Passthrough>, text: &str) -> Option<WidgetId> {
    let mut pending = vec![harness.root_widget().as_dyn()];
    while let Some(widget) = pending.pop() {
        if widget.downcast::<Button>().is_some()
            && support::native_label(harness, widget.id()).as_deref() == Some(text)
        {
            return Some(widget.id());
        }
        pending.extend(widget.children());
    }
    None
}
#[test]
fn duplicate_rows_reconcile_independently_and_retired_messages_cannot_reach_remounted_rows() {
    let directory = support::project(":: same default\n> @ffee6p8\n  First twin.\n:: same\n> @rthh7ab\n  Second twin.\n:: neighbour\n> @bqyvpqq\n  Neighbour.\n").unwrap();
    let writer = support::open(&directory).unwrap();
    let graph = Topology::new(
        writer.session.model().document().script_snapshot().unwrap(),
        &Default::default(),
    );
    let shown = Arc::new(Mutex::new((graph.clone(), nodes([0, 1, 2]))));
    let proxies = Proxies::default();
    let mut mounted = ViewHarness::with_params(
        writer,
        {
            let (shown, proxies) = (shown.clone(), proxies.clone());
            move |_: &mut Writer| {
                let (graph, indices) = &*shown.lock().unwrap();
                collection(graph, indices, &proxies)
            }
        },
        TestHarnessParams::DEFAULT.with_size((800, 200)),
    );
    let first = button(mounted.harness(), "First twin.").unwrap();
    let second = button(mounted.harness(), "Second twin.").unwrap();
    let neighbour = button(mounted.harness(), "Neighbour.").unwrap();
    assert_ne!(first, second);
    mounted.settle();
    assert_eq!(button(mounted.harness(), "First twin."), Some(first));
    assert_eq!(button(mounted.harness(), "Second twin."), Some(second));
    shown.lock().unwrap().1 = nodes([1, 2]);
    mounted.settle();
    assert!(button(mounted.harness(), "First twin.").is_none());
    assert_eq!(button(mounted.harness(), "Second twin."), Some(second));
    assert_eq!(button(mounted.harness(), "Neighbour."), Some(neighbour));
    shown.lock().unwrap().1 = nodes([0, 1, 2]);
    mounted.settle();
    assert_ne!(button(mounted.harness(), "First twin.").unwrap(), first);
    assert_eq!(button(mounted.harness(), "Second twin."), Some(second));
    // The retired row's task reports late; the row that replaced it must not take its message.
    let before = mounted.state().status.clone();
    let rows = proxies.lock().unwrap()["First twin."].clone();
    let [retired, remounted] = &rows[..] else {
        panic!("the first card's row is built twice");
    };
    retired.message("retired".into()).unwrap();
    mounted.settle();
    assert_eq!(mounted.state().status, before);
    remounted.message("remounted".into()).unwrap();
    mounted.settle();
    assert_eq!(mounted.state().status, "remounted");
    let mut blocks = graph.blocks.to_vec();
    blocks[0].id = "repaired".into();
    let mut inserted = blocks[2].clone();
    inserted.id = "inserted".into();
    blocks.insert(0, inserted);
    *shown.lock().unwrap() = (
        Topology::new(blocks.into(), &Default::default()),
        nodes([1, 2, 3]),
    );
    mounted.settle();
    assert_eq!(button(mounted.harness(), "Neighbour."), Some(neighbour));
    assert_eq!(button(mounted.harness(), "Second twin."), Some(second));
    let pressed = mounted.harness_mut().make_dyn_tag_for_widget(second);
    mounted.harness_mut().accessibility_click_on(pressed);
    mounted.settle();
    assert_eq!(mounted.state().status, "Second twin.");
}

//! Name a composed native pane without owning its scrolling, focus or product state.
//!
//! Each helper hosts `child` in xilem's `passthrough` box and tells assistive technology what
//! that box is, through xilem's accessibility properties. The box has no layout of its own, so
//! wrapping a pane changes nothing on screen, and a child's own role, such as a scroll view's,
//! stays its own.
#[cfg(test)]
mod tests;
use xilem::{
    WidgetView,
    accessibility::{
        Accessibility as _, AccessibleHidden, AccessibleLabel, AccessibleLevel, AccessibleLive,
        AccessibleModal, AccessibleRole,
    },
    masonry::{
        accesskit::{Live, Role},
        core::ArcStr,
    },
    views::{Disabled, Passthrough, Prop, disabled, passthrough},
};

type Region<V> = Passthrough<V>;
/// A box with a role and a name.
pub(crate) type Named<S, V> = Prop<AccessibleLabel, Prop<AccessibleRole, Region<V>, S, ()>, S, ()>;
/// A heading box: a named box with a level.
pub(crate) type Heading<S, V> = Prop<AccessibleLevel, Named<S, V>, S, ()>;

/// `child` in a box with no layout or semantics of its own.
fn region<S: 'static, V: WidgetView<S>>(child: V) -> Region<V> {
    passthrough(child)
}

/// `child` as a group named `name`, as a pane or a set of related controls.
pub(crate) fn named<S: 'static, V: WidgetView<S>>(
    name: impl Into<ArcStr>,
    child: V,
) -> Named<S, V> {
    region(child)
        .accessibility_role(Role::Group)
        .accessible_label(name)
}

/// `child` with no role of its own, made inert while `disabled`: the document behind a modal
/// surface, which keeps its layout but neither takes input nor offers its controls.
pub(crate) fn inert<S: 'static, V: WidgetView<S>>(
    disabled_now: bool,
    child: V,
) -> Disabled<Region<V>> {
    disabled(disabled_now, region(child))
}

/// `child` while another surface lies over it: inert and hidden from assistive technology, so only
/// the surface on top offers its controls, as the preview head under the Configure preview slip.
pub(crate) fn covered<S: 'static, V: WidgetView<S>>(
    covered: bool,
    child: V,
) -> Prop<AccessibleHidden, Disabled<Region<V>>, S, ()> {
    inert(covered, child).accessibility_hidden(covered)
}

/// `child` as a list named `name`.
pub(crate) fn list<S: 'static, V: WidgetView<S>>(name: impl Into<ArcStr>, child: V) -> Named<S, V> {
    region(child)
        .accessibility_role(Role::List)
        .accessible_label(name)
}

/// Tabs: one Tab stop, the selected tab, with Left and Right moving between them (see the native
/// host's `radio` arrows).
pub(crate) fn tab_list<S: 'static, V: WidgetView<S>>(
    name: impl Into<ArcStr>,
    child: V,
) -> Named<S, V> {
    region(child)
        .accessibility_role(Role::TabList)
        .accessible_label(name)
}

/// `child` as a status region named `name`, whose changes assistive technology announces when
/// the reader is idle.
pub(crate) fn status<S: 'static, V: WidgetView<S>>(
    name: impl Into<ArcStr>,
    child: V,
) -> Prop<AccessibleLive, Named<S, V>, S, ()> {
    region(child)
        .accessibility_role(Role::Status)
        .accessible_label(name)
        .accessible_live(Live::Polite)
}

/// `child` as a named modal dialog while `modal`, and a plain box otherwise: a slip that becomes a
/// decision once its content is ready, without rebuilding its controls.
pub(crate) fn dialog_while<S: 'static, V: WidgetView<S>>(
    modal: bool,
    name: impl Into<ArcStr>,
    child: V,
) -> Prop<AccessibleModal, Named<S, V>, S, ()> {
    region(child)
        .prop(AccessibleRole {
            role: modal.then_some(Role::Dialog),
        })
        .prop(AccessibleLabel {
            label: modal.then(|| name.into()),
        })
        .prop(AccessibleModal { modal })
}

/// `child` as a modal dialog named `name`.
pub(crate) fn dialog<S: 'static, V: WidgetView<S>>(
    name: impl Into<ArcStr>,
    child: V,
) -> Prop<AccessibleModal, Named<S, V>, S, ()> {
    dialog_while(true, name, child)
}

/// `child`, the words of a heading, in the Heading role at `depth`, named by those words, so
/// assistive tech can move between headings: 1 for a page or scene title, 2 for a beat or a
/// section, 3 for a section within one.
pub(crate) fn heading<S: 'static, V: WidgetView<S>>(
    depth: usize,
    name: impl Into<ArcStr>,
    child: V,
) -> Heading<S, V> {
    region(child)
        .accessibility_role(Role::Heading)
        .accessible_label(name)
        .prop(AccessibleLevel::new(depth))
}

/// `child` drawn but kept out of the accessibility tree: a face that repeats words a control
/// beneath it already carries, such as a card's lines under its rename field.
pub(crate) fn decorative<S: 'static, V: WidgetView<S>>(
    child: V,
) -> Prop<AccessibleHidden, Region<V>, S, ()> {
    region(child).accessibility_hidden(true)
}

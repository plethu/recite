//! Read-only text with byte-range styles and an optional visual line cap.
//!
//! Recite owns this widget so comparison emphasis and Map excerpts need no toolkit fork. A visual
//! abbreviation never changes what assistive technology reads: accessibility always describes the
//! complete text and its original layout.
use std::{any::TypeId, num::NonZeroUsize, ops::Range};
use xilem::masonry::{
    TextAlign, TextAlignOptions,
    accesskit::{Node, Role},
    core::{
        AccessCtx, ArcStr, BrushIndex, ChildrenIds, LayoutAccessibility, LayoutCtx, MeasureCtx,
        NoAction, PaintCtx, PropertiesMut, PropertiesRef, RegisterCtx, StyleProperty, StyleSet,
        Update, UpdateCtx, UsesProperty, Widget, WidgetMut, render_text,
        set_accesskit_brush_properties,
    },
    imaging::Painter,
    kurbo::{Affine, Axis, Point, Size},
    layout::{AsUnit, LenReq, Length},
    parley::{FontContext, Layout, LayoutContext},
    peniko::Brush,
    properties::{ContentColor, LineBreaking},
    theme::{TEXT_SIZE_NORMAL, default_text_styles},
};

mod abbreviation;
mod breaking;
mod shaping;

use breaking::{align_within, max_advance};
use shaping::Shaped;
#[cfg(test)]
mod tests;

pub(crate) struct ShapedText {
    text: ArcStr,
    styles: StyleSet,
    ranged: Vec<(Range<usize>, StyleProperty)>,
    max_lines: Option<NonZeroUsize>,
    /// The parts an abbreviation shortens in turn, each from its end, keeping the rest whole;
    /// empty to shorten the text's end.
    shortened: Vec<Range<usize>>,
    /// The colours of brushes 1 onward, for ranged styles; brush 0 is the content colour.
    colours: Vec<Brush>,
    align: TextAlign,
    shaped: Vec<Shaped>,
    active_index: usize,
    clock: u64,
    accessibility: LayoutAccessibility,
    /// Abbreviation candidates shaped since construction, for cost tests.
    abbreviation_shapes: usize,
}

impl ShapedText {
    pub(crate) fn new(text: impl Into<ArcStr>) -> Self {
        let mut styles = StyleSet::new(TEXT_SIZE_NORMAL);
        default_text_styles(&mut styles);
        Self {
            text: text.into(),
            styles,
            ranged: Vec::new(),
            max_lines: None,
            shortened: Vec::new(),
            colours: Vec::new(),
            align: TextAlign::Start,
            shaped: Vec::new(),
            active_index: 0,
            clock: 0,
            accessibility: LayoutAccessibility::default(),
            abbreviation_shapes: 0,
        }
    }
    pub(crate) fn with_style(mut self, property: impl Into<StyleProperty>) -> Self {
        self.styles.insert(property.into());
        self
    }
    /// Colours for brushes 1 onward, which ranged styles may name; set them first.
    pub(crate) fn with_colours(mut self, colours: Vec<Brush>) -> Self {
        self.colours = colours;
        self
    }
    /// The parts an abbreviation shortens, in text order: each is cut from its end, and only once
    /// the parts before it are cut to an ellipsis, while the rest of the text stays whole. A title
    /// keeps a trailing name whole by shortening the place before it.
    ///
    /// # Panics
    ///
    /// Panics if the parts are out of order, overlap, or don't lie on character boundaries
    /// within the text.
    pub(crate) fn with_shortened(mut self, parts: Vec<Range<usize>>) -> Self {
        self.replace_shortened(parts);
        self
    }
    /// Styles applied to byte ranges after the global styles.
    ///
    /// # Panics
    ///
    /// Panics if a range is outside the text, splits a UTF-8 character, or names a brush beyond
    /// the content colour and [`with_colours`](Self::with_colours).
    pub(crate) fn with_ranged_styles(mut self, styles: Vec<(Range<usize>, StyleProperty)>) -> Self {
        self.replace_ranged(styles);
        self
    }
    /// Cap the visual text at a line count, ending in a shaped ellipsis on overflow.
    pub(crate) fn with_max_lines(mut self, limit: Option<NonZeroUsize>) -> Self {
        self.max_lines = limit;
        self
    }
    /// Set the lines against `align`'s edge of the widget, such as a caption against a column's
    /// right edge.
    pub(crate) fn with_align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }
    pub(crate) fn set_align(this: &mut WidgetMut<'_, Self>, align: TextAlign) {
        this.widget.align = align;
        this.ctx.request_layout();
    }
    /// The text currently drawn, which ends in an ellipsis when abbreviated.
    pub(crate) fn displayed_text(&self) -> &str {
        self.shaped
            .get(self.active_index)
            .and_then(|shaped| shaped.abbreviation.as_ref())
            .map_or(self.text.as_ref(), |abbreviation| &abbreviation.text)
    }

    /// Replace the text, clearing its ranged styles and shortened parts.
    pub(crate) fn set_text(this: &mut WidgetMut<'_, Self>, text: impl Into<ArcStr>) {
        this.widget.text = text.into();
        this.widget.ranged.clear();
        this.widget.shortened.clear();
        Self::reshape(this);
    }
    pub(crate) fn set_colours(this: &mut WidgetMut<'_, Self>, colours: Vec<Brush>) {
        this.widget.colours = colours;
        this.ctx.request_paint_only();
        this.ctx.request_accessibility_update();
    }
    pub(crate) fn set_shortened(this: &mut WidgetMut<'_, Self>, parts: Vec<Range<usize>>) {
        this.widget.replace_shortened(parts);
        Self::reshape(this);
    }
    pub(crate) fn insert_style(this: &mut WidgetMut<'_, Self>, property: impl Into<StyleProperty>) {
        this.widget.styles.insert(property.into());
        Self::reshape(this);
    }
    pub(crate) fn set_ranged_styles(
        this: &mut WidgetMut<'_, Self>,
        styles: Vec<(Range<usize>, StyleProperty)>,
    ) {
        this.widget.replace_ranged(styles);
        Self::reshape(this);
    }
    pub(crate) fn set_max_lines(this: &mut WidgetMut<'_, Self>, limit: Option<NonZeroUsize>) {
        if this.widget.max_lines != limit {
            this.widget.max_lines = limit;
            Self::reshape(this);
        }
    }

    fn reshape(this: &mut WidgetMut<'_, Self>) {
        this.widget.shaped.clear();
        this.widget.active_index = 0;
        this.ctx.request_layout();
    }
    fn replace_ranged(&mut self, styles: Vec<(Range<usize>, StyleProperty)>) {
        for (range, property) in &styles {
            assert!(
                self.text.get(range.clone()).is_some(),
                "a styled range must lie on character boundaries within the text"
            );
            assert!(
                match property {
                    StyleProperty::Brush(brush)
                    | StyleProperty::UnderlineBrush(Some(brush))
                    | StyleProperty::StrikethroughBrush(Some(brush)) =>
                        brush.0 <= self.colours.len(),
                    _ => true,
                },
                "a ranged brush must name the content colour or one of the text's colours"
            );
        }
        self.ranged = styles;
    }
    fn replace_shortened(&mut self, parts: Vec<Range<usize>>) {
        let mut end = 0;
        for part in &parts {
            assert!(
                end <= part.start && self.text.get(part.clone()).is_some(),
                "shortened parts must be in order, apart, and on character boundaries"
            );
            end = part.end;
        }
        self.shortened = parts;
    }
    /// Brush 0, the content colour, then the ranged styles' colours.
    fn brushes(&self, content: Brush) -> Vec<Brush> {
        std::iter::once(content)
            .chain(self.colours.iter().cloned())
            .collect()
    }
}

impl UsesProperty<ContentColor> for ShapedText {}
impl UsesProperty<LineBreaking> for ShapedText {}

impl Widget for ShapedText {
    type Action = NoAction;

    fn accepts_pointer_interaction(&self) -> bool {
        false
    }
    fn register_children(&mut self, _: &mut RegisterCtx<'_>) {}
    fn property_changed(&mut self, ctx: &mut UpdateCtx<'_>, property_type: TypeId) {
        LineBreaking::prop_changed(ctx, property_type);
        ContentColor::prop_changed(ctx, property_type);
    }
    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::FontsChanged => {
                self.shaped.clear();
                self.active_index = 0;
                ctx.request_layout();
            }
            Update::DisabledChanged(_) => ctx.request_render(),
            _ => {}
        }
    }
    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        props: &PropertiesRef<'_>,
        axis: Axis,
        request: LenReq,
        cross: Option<Length>,
    ) -> Length {
        // Only horizontal top-to-bottom writing is supported, so the inline axis is horizontal.
        let inline_axis = axis == Axis::Horizontal;
        let breaking = *props.get::<LineBreaking>(ctx.property_cache());
        let max_advance = max_advance(breaking, inline_axis, request, cross);
        let (fonts, layouts) = ctx.text_contexts();
        let index = self.shape(fonts, layouts, max_advance);
        let display = self.shaped[index].display();
        if inline_axis {
            display.width().px()
        } else {
            display.height().px()
        }
    }
    fn measure_baselines(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        props: &PropertiesRef<'_>,
        size: Size,
    ) -> Option<(f64, f64)> {
        let breaking = *props.get::<LineBreaking>(ctx.property_cache());
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Parley lays text out in f32, which holds any widget's width"
        )]
        let max_advance = (breaking == LineBreaking::WordWrap).then_some(size.width as f32);
        let (fonts, layouts) = ctx.text_contexts();
        let index = self.shape(fonts, layouts, max_advance);
        self.shaped[index].baselines()
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, props: &PropertiesRef<'_>, size: Size) {
        let breaking = *props.get::<LineBreaking>(ctx.property_cache());
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Parley lays text out in f32, which holds any widget's width"
        )]
        let inline_space = size.width as f32;
        let max_advance = (breaking == LineBreaking::WordWrap).then_some(inline_space);
        let (fonts, layouts) = ctx.text_contexts();
        self.active_index = self.shape(fonts, layouts, max_advance);
        let shaped = &mut self.shaped[self.active_index];
        if shaped.aligned != Some((self.align, inline_space)) {
            shaped.aligned = Some((self.align, inline_space));
            align_within(&mut shaped.layout, max_advance, inline_space, self.align);
            if let Some(abbreviation) = &mut shaped.abbreviation {
                align_within(
                    &mut abbreviation.layout,
                    max_advance,
                    inline_space,
                    self.align,
                );
            }
        }
        match shaped.baselines() {
            Some((first, last)) => ctx.set_baselines(first, last),
            None => ctx.clear_baselines(),
        }
        if breaking == LineBreaking::Clip || shaped.abbreviation.is_some() {
            let border_box = size.to_rect() + ctx.border_box_insets();
            ctx.set_clip_path(border_box);
        } else {
            ctx.clear_clip_path();
        }
    }
    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let colour = props.get::<ContentColor>(ctx.property_cache());
        if let Some(shaped) = self.shaped.get(self.active_index) {
            render_text(
                painter,
                Affine::IDENTITY,
                shaped.display(),
                &self.brushes(colour.color.into()),
                true,
            );
        }
    }
    fn accessibility_role(&self) -> Role {
        Role::Label
    }
    fn accessibility(
        &mut self,
        ctx: &mut AccessCtx<'_>,
        props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        let Some(shaped) = self.shaped.get(self.active_index) else {
            return;
        };
        let origin = Point::ORIGIN + ctx.border_box_translation();
        let brushes = self.brushes(props.get::<ContentColor>(ctx.property_cache()).color.into());
        // The complete text and its original layout, never the visual abbreviation.
        self.accessibility.build_nodes(
            self.text.as_ref(),
            &shaped.layout,
            ctx.tree_update(),
            node,
            AccessCtx::next_node_id,
            origin.x,
            origin.y,
            |node, style| set_accesskit_brush_properties(node, style, &brushes),
        );
    }
    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
    fn get_debug_text(&self) -> Option<String> {
        Some(self.displayed_text().to_owned())
    }
}

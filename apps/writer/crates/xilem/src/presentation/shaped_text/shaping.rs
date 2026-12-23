//! The widths a [`ShapedText`] has shaped, each with its abbreviation, kept for reuse.
use xilem::masonry::{
    TextAlign,
    core::BrushIndex,
    parley::{FontContext, Layout, LayoutContext},
};

use super::{ShapedText, abbreviation};

/// Distinct widths kept shaped; measurement and layout usually ask for two or three.
const CACHE_CAPACITY: usize = 4;

pub(super) struct Shaped {
    max_advance: Option<f32>,
    last_used: u64,
    pub(super) layout: Layout<BrushIndex>,
    pub(super) abbreviation: Option<abbreviation::Abbreviation>,
    /// The alignment and width the layouts were last aligned to.
    pub(super) aligned: Option<(TextAlign, f32)>,
}
impl Shaped {
    pub(super) fn display(&self) -> &Layout<BrushIndex> {
        self.abbreviation
            .as_ref()
            .map_or(&self.layout, |abbreviation| &abbreviation.layout)
    }
    /// The first and last shown lines' baselines, or `None` without lines.
    pub(super) fn baselines(&self) -> Option<(f64, f64)> {
        let display = self.display();
        let first = display.get(0)?;
        let last = display.get(display.len().checked_sub(1)?)?;
        Some((
            f64::from(first.metrics().baseline),
            f64::from(last.metrics().baseline),
        ))
    }
}

impl ShapedText {
    /// The cache entry for `max_advance`, shaping it if no entry matches exactly.
    pub(super) fn shape(
        &mut self,
        fonts: &mut FontContext,
        layouts: &mut LayoutContext<BrushIndex>,
        max_advance: Option<f32>,
    ) -> usize {
        self.clock += 1;
        if let Some(index) = self
            .shaped
            .iter()
            .position(|shaped| shaped.max_advance == max_advance)
        {
            self.shaped[index].last_used = self.clock;
            return index;
        }
        let mut layout = Layout::new();
        let mut builder = layouts.ranged_builder(fonts, &self.text, 1., true);
        for property in self.styles.inner().values() {
            builder.push_default(property.to_owned());
        }
        for (range, property) in &self.ranged {
            builder.push(property.clone(), range.clone());
        }
        builder.build_into(&mut layout, &self.text);
        layout.break_all_lines(max_advance);
        let whole = 0..self.text.len();
        let abbreviation = self.max_lines.and_then(|lines| {
            let mut abbreviator = abbreviation::Abbreviator {
                text: &self.text,
                styles: &self.styles,
                ranged: &self.ranged,
                parts: if self.shortened.is_empty() {
                    std::slice::from_ref(&whole)
                } else {
                    &self.shortened
                },
                max_advance,
                fonts,
                layouts,
                shapes: 0,
            };
            let result = abbreviator.abbreviate(&layout, lines);
            self.abbreviation_shapes += abbreviator.shapes;
            result
        });
        let shaped = Shaped {
            max_advance,
            last_used: self.clock,
            layout,
            abbreviation,
            aligned: None,
        };
        if self.shaped.len() < CACHE_CAPACITY {
            self.shaped.push(shaped);
            return self.shaped.len() - 1;
        }
        let active = self.active_index;
        let index = (0..self.shaped.len())
            .filter(|index| *index != active)
            .min_by_key(|index| self.shaped[*index].last_used)
            .unwrap_or(0);
        self.shaped[index] = shaped;
        index
    }
}

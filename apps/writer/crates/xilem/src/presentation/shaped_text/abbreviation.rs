//! Shaped abbreviations shorten parts of the text at logical cluster boundaries, each cut marked
//! with an ellipsis, and keep the rest whole.
use super::*;

pub(super) struct Abbreviation {
    pub(super) text: String,
    pub(super) layout: Layout<BrushIndex>,
}

pub(super) struct Abbreviator<'a> {
    pub(super) text: &'a str,
    pub(super) styles: &'a StyleSet,
    pub(super) ranged: &'a [(Range<usize>, StyleProperty)],
    /// The parts shortened in turn, each from its end, in text order.
    pub(super) parts: &'a [Range<usize>],
    pub(super) max_advance: Option<f32>,
    pub(super) fonts: &'a mut FontContext,
    pub(super) layouts: &'a mut LayoutContext<BrushIndex>,
    /// Candidate layouts shaped by this search.
    pub(super) shapes: usize,
}

/// Width tolerance for floating-point line breaking.
const EPSILON: f32 = 0.001;
/// The mark set where text was cut.
const ELLIPSIS: char = '…';

impl Abbreviator<'_> {
    /// The text with the parts before the one at `part_index` cut to an ellipsis and that one
    /// kept up to `end`, its kept text trimmed, then an ellipsis unless `ellipsis` is false.
    /// Each ellipsis keeps the style of the character it follows, and every other character
    /// keeps its own.
    fn candidate(&mut self, part_index: usize, end: usize, ellipsis: bool) -> Abbreviation {
        self.shapes += 1;
        // Each kept piece of the original, and where it starts in the candidate.
        let mut pieces: Vec<(Range<usize>, usize)> = Vec::new();
        // Each ellipsis's place in the candidate, and the original character it follows.
        let mut marks: Vec<(usize, usize)> = Vec::new();
        let mut text = String::new();
        let mut from = 0;
        for (index, cut) in self.parts[..=part_index].iter().enumerate() {
            // Only the part's own kept text is trimmed: the text before it stays as written.
            let until = if index == part_index { end } else { cut.start };
            let kept = from..cut.start + self.text[cut.start..until].trim_end().len();
            pieces.push((kept.clone(), text.len()));
            text.push_str(&self.text[kept.clone()]);
            if ellipsis || index < part_index {
                marks.push((text.len(), kept.end.saturating_sub(1)));
                text.push(ELLIPSIS);
            }
            from = cut.end;
        }
        pieces.push((from..self.text.len(), text.len()));
        text.push_str(&self.text[from..]);

        let mut layout = Layout::new();
        let mut builder = self.layouts.ranged_builder(self.fonts, &text, 1., true);
        for property in self.styles.inner().values() {
            builder.push_default(property.to_owned());
        }
        for (range, property) in self.ranged {
            for (kept, at) in &pieces {
                let (start, end) = (range.start.max(kept.start), range.end.min(kept.end));
                if start < end {
                    builder.push(
                        property.clone(),
                        at + start - kept.start..at + end - kept.start,
                    );
                }
            }
            for (at, after) in &marks {
                if range.contains(after) {
                    builder.push(property.clone(), *at..at + ELLIPSIS.len_utf8());
                }
            }
        }
        builder.build_into(&mut layout, &text);
        layout.break_all_lines(self.max_advance);
        Abbreviation { text, layout }
    }
    fn fits(&self, layout: &Layout<BrushIndex>, lines: NonZeroUsize) -> bool {
        layout.len() <= lines.get()
            && self
                .max_advance
                .is_none_or(|width| layout.width() <= width + EPSILON)
    }
    /// An abbreviation of `original` within `lines`, or `None` when it already fits. A part is
    /// shortened only once every part before it is cut to its ellipsis. When even every part cut
    /// to its ellipsis overflows, the abbreviation is that shortest form, clipped, or empty when
    /// the one part is the whole text.
    pub(super) fn abbreviate(
        &mut self,
        original: &Layout<BrushIndex>,
        lines: NonZeroUsize,
    ) -> Option<Abbreviation> {
        if self.fits(original, lines) {
            return None;
        }
        for (index, part) in self.parts.iter().enumerate() {
            let shortest = self.candidate(index, part.start, true);
            if self.fits(&shortest.layout, lines) {
                return Some(self.longest(original, lines, index, shortest));
            }
        }
        let last = self.parts.len().checked_sub(1)?;
        let whole = matches!(self.parts, [part] if *part == (0..self.text.len()));
        Some(self.candidate(last, self.parts[last].start, !whole))
    }
    /// The candidate keeping the most of part `index` that still fits, starting from `best`,
    /// which cuts the whole part.
    fn longest(
        &mut self,
        original: &Layout<BrushIndex>,
        lines: NonZeroUsize,
        index: usize,
        mut best: Abbreviation,
    ) -> Abbreviation {
        let part = self.parts[index].clone();
        // Logical cluster ends; visual run order is not logical truncation order in
        // mixed-direction text.
        let mut boundaries = vec![part.start];
        for line in original.lines() {
            for run in line.runs() {
                for cluster in run.clusters() {
                    let end = cluster.text_range().end;
                    if part.start < end && end < part.end {
                        boundaries.push(end);
                    }
                }
            }
        }
        boundaries.sort_unstable();
        boundaries.dedup();
        // Shaping is not strictly monotone, so this bounded search keeps only a verified fit and
        // may conservatively omit more text.
        let (mut low, mut high) = (1, boundaries.len());
        while low < high {
            let middle = low + (high - low) / 2;
            let candidate = self.candidate(index, boundaries[middle], true);
            if self.fits(&candidate.layout, lines) {
                best = candidate;
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        best
    }
}

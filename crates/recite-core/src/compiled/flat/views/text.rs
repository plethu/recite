use super::RowSource;
use crate::compiled::{
    ChoiceIndex, ChoiceRange, CompiledChoiceEcho, CompiledDivertTarget, CompiledInterpolationMode,
    LineIndex, MetadataRange, SourceMapIndex, SpeakerIndex,
};

use super::{
    ConditionRef, DialogueRef, EchoView, InterpolationBindings, Read, Rows, TextPair, at, ordinal,
    sequence::bounds,
};

#[derive(Clone, Copy, Debug)]
pub struct InterpolationView<'a> {
    pub mode: CompiledInterpolationMode,
    pub singular: TextPair<'a>,
    pub plural_source_text: Option<&'a str>,
    pub authored_plural_source_text: Option<&'a str>,
    pub bindings: InterpolationBindings<'a>,
}

#[derive(Clone, Copy, Debug)]
pub struct LineView<'a> {
    pub id: &'a str,
    pub interpolation: InterpolationView<'a>,
    pub speaker: Option<SpeakerIndex>,
    pub metadata: MetadataRange,
    pub source_map: SourceMapIndex,
}

#[derive(Debug)]
pub struct ChoiceView<'a> {
    pub id: &'a str,
    pub interpolation: InterpolationView<'a>,
    pub metadata: MetadataRange,
    pub availability_requirement: Option<ConditionRef<'a>>,
    pub availability_requirement_source_text: Option<&'a str>,
    pub availability_reason_override: Option<&'a str>,
    pub target: CompiledDivertTarget,
    pub echo: EchoView<'a>,
    pub source_map: SourceMapIndex,
}

impl<'a> From<super::super::interpolation::InterpolationView<'a>> for InterpolationView<'a> {
    fn from(view: super::super::interpolation::InterpolationView<'a>) -> Self {
        Self {
            mode: view.mode,
            singular: view.singular,
            plural_source_text: view.plural.map(|text| text.decoded),
            authored_plural_source_text: view.plural.map(|text| text.authored),
            bindings: InterpolationBindings::flat(view.bindings),
        }
    }
}

impl<'a> DialogueRef<'a> {
    #[inline]
    pub fn line(self, index: LineIndex) -> Read<LineView<'a>> {
        self.0.rows().line(index)
    }

    pub(super) fn choice_count(self) -> usize {
        self.0.read(
            |asset| asset.choices.len(),
            |scene| scene.text.counts().choices as usize,
        )
    }

    #[inline]
    pub fn choices(self, range: ChoiceRange) -> Read<Rows<'a, ChoiceView<'a>>> {
        let window = self.choice_window(range)?;
        Ok(Rows::new(self, "choice", window, |asset, index| {
            asset.choice(ChoiceIndex::new(index))
        }))
    }

    #[inline]
    fn choice_window(self, range: ChoiceRange) -> Read<std::ops::Range<usize>> {
        bounds("choices", self.choice_count(), range, ChoiceIndex::as_u32)
    }

    /// Iterate choice projections in table order.
    #[inline]
    pub fn iter_choices(
        self,
        range: ChoiceRange,
    ) -> Read<impl ExactSizeIterator<Item = Read<ChoiceView<'a>>> + DoubleEndedIterator> {
        Ok(self
            .choice_window(range)?
            .map(move |index| self.choice(ChoiceIndex::new(ordinal(index, "choice")?))))
    }

    #[inline(always)]
    pub fn choice(self, index: ChoiceIndex) -> Read<ChoiceView<'a>> {
        self.0.rows().choice(index)
    }
}

impl<'a> RowSource<'a> {
    #[inline]
    pub(in crate::compiled) fn line(self, index: LineIndex) -> Read<LineView<'a>> {
        let ordinal = index.as_u32() as usize;
        self.read(
            |asset| {
                at(asset.lines.get(ordinal), "line", ordinal).map(|row| LineView {
                    id: row.id.as_str(),
                    interpolation: InterpolationView {
                        mode: row.interpolation_mode,
                        singular: TextPair {
                            decoded: &row.source_text,
                            authored: &row.authored_source_text,
                        },
                        plural_source_text: row.plural_source_text.as_deref(),
                        authored_plural_source_text: row.authored_plural_source_text.as_deref(),
                        bindings: InterpolationBindings::owned(&row.interpolation_bindings),
                    },
                    speaker: row.speaker,
                    metadata: row.metadata,
                    source_map: row.source_map,
                })
            },
            |scene| {
                at(scene.text.line(index), "line", ordinal).map(|row| LineView {
                    id: row.id,
                    interpolation: row.interpolation.into(),
                    speaker: row.speaker,
                    metadata: row.metadata,
                    source_map: row.source_map,
                })
            },
        )
    }

    #[inline]
    pub(in crate::compiled) fn choice(self, index: ChoiceIndex) -> Read<ChoiceView<'a>> {
        let ordinal = index.as_u32() as usize;
        self.read(
            |asset| {
                at(asset.choices.get(ordinal), "choice", ordinal).map(|row| ChoiceView {
                    id: row.id.as_str(),
                    interpolation: InterpolationView {
                        mode: row.interpolation_mode,
                        singular: TextPair {
                            decoded: &row.source_text,
                            authored: &row.authored_source_text,
                        },
                        plural_source_text: None,
                        authored_plural_source_text: None,
                        bindings: InterpolationBindings::owned(&row.interpolation_bindings),
                    },
                    metadata: row.metadata,
                    availability_requirement: row
                        .availability_requirement
                        .as_ref()
                        .map(ConditionRef::owned),
                    availability_requirement_source_text: row
                        .availability_requirement_source_text
                        .as_deref(),
                    availability_reason_override: row
                        .availability_reason_override
                        .as_ref()
                        .map(|id| id.as_str()),
                    target: row.target.clone(),
                    echo: match &row.echo {
                        CompiledChoiceEcho::None => EchoView::None,
                        CompiledChoiceEcho::SelectedText => EchoView::SelectedText,
                        CompiledChoiceEcho::ExplicitLine(id) => EchoView::ExplicitLine(id.as_str()),
                    },
                    source_map: row.source_map,
                })
            },
            |scene| {
                let row = at(scene.text.choice(index), "choice", ordinal)?;
                Ok(ChoiceView {
                    id: row.id,
                    interpolation: row.interpolation.into(),
                    metadata: row.metadata,
                    availability_requirement: row
                        .availability_requirement
                        .map(|root| ConditionRef::flat(&scene.conditions, root))
                        .transpose()?,
                    availability_requirement_source_text: row.availability_requirement_source_text,
                    availability_reason_override: row.availability_reason_override,
                    target: row.target,
                    echo: row.echo,
                    source_map: row.source_map,
                })
            },
        )
    }
}

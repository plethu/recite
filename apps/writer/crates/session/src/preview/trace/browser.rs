use crate::PageIndex;

use super::{Part, PreviewTrace, Record, Section};

pub const RECORDS: usize = 8;
pub const FIELDS: usize = 6;

/// A record, by its place in the browser's section of the trace.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RecordIndex(usize);

impl RecordIndex {
    pub const fn new(index: usize) -> Self {
        Self(index)
    }
    pub const fn number(self) -> usize {
        self.0 + 1
    }
    /// The list page showing this record.
    pub const fn page(self) -> PageIndex {
        PageIndex::holding(self.0, RECORDS)
    }
}

/// A field, by its place in its record.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FieldIndex(usize);

impl FieldIndex {
    pub const fn new(index: usize) -> Self {
        Self(index)
    }
    /// The page of its record showing this field.
    pub const fn page(self) -> PageIndex {
        PageIndex::holding(self.0, FIELDS)
    }
}

#[derive(Clone, Copy, Default)]
pub struct Browser {
    pub open: bool,
    pub section: Section,
    pub place: Place,
}
#[derive(Clone, Copy)]
pub enum Place {
    List { page: PageIndex },
    Record { index: RecordIndex, page: PageIndex },
    Value(ValuePosition),
}
#[derive(Clone, Copy, Default)]
pub struct ValuePosition {
    pub record: RecordIndex,
    pub field: FieldIndex,
    pub part: PageIndex,
}
impl Default for Place {
    fn default() -> Self {
        Self::List {
            page: PageIndex::FIRST,
        }
    }
}
pub enum Projection {
    List(ListPage),
    Record(RecordPage),
    Value(ValuePage),
}
pub struct ListPage {
    pub section: Section,
    pub total: usize,
    pub page: PageIndex,
    pub pages: usize,
    pub rows: Vec<Row>,
}
pub struct Row {
    pub index: RecordIndex,
    pub summary: String,
}
pub struct RecordPage {
    pub index: RecordIndex,
    pub summary: String,
    pub page: PageIndex,
    pub pages: usize,
    pub fields: Vec<FieldPreview>,
}
pub struct FieldPreview {
    pub index: FieldIndex,
    pub name: String,
    pub value: String,
    pub truncated: bool,
}
pub struct ValuePage {
    pub position: ValuePosition,
    pub summary: String,
    pub value: Part,
}
impl Browser {
    pub fn restart(&mut self) {
        self.place = Place::default();
    }
    pub fn select(&mut self, section: Section) {
        self.section = section;
        self.restart();
    }
    pub fn project(&self, trace: &PreviewTrace) -> Projection {
        match self.place {
            Place::List { page } => Projection::List(self.list(trace, page)),
            Place::Record { index, page } => self.record(trace, index, page).map_or_else(
                || Projection::List(self.list(trace, PageIndex::FIRST)),
                Projection::Record,
            ),
            Place::Value(position) => self.value(trace, position).map_or_else(
                || Projection::List(self.list(trace, PageIndex::FIRST)),
                Projection::Value,
            ),
        }
    }
    fn entry<'a>(
        &self,
        trace: &'a PreviewTrace,
        record: RecordIndex,
    ) -> Option<(RecordIndex, Record<'a>)> {
        let index = record.0.min(self.section.len(trace).saturating_sub(1));
        self.section
            .record(trace, index)
            .map(|entry| (RecordIndex(index), entry))
    }
    fn list(&self, trace: &PreviewTrace, requested: PageIndex) -> ListPage {
        let total = self.section.len(trace);
        let pages = total.div_ceil(RECORDS).max(1);
        let page = requested.within(pages);
        let rows = page
            .items(RECORDS, total)
            .filter_map(|index| {
                self.section.record(trace, index).map(|record| Row {
                    index: RecordIndex(index),
                    summary: record.summary(),
                })
            })
            .collect();
        ListPage {
            section: self.section,
            total,
            page,
            pages,
            rows,
        }
    }
    fn record(
        &self,
        trace: &PreviewTrace,
        index: RecordIndex,
        requested: PageIndex,
    ) -> Option<RecordPage> {
        let (index, entry) = self.entry(trace, index)?;
        let count = entry.field_count();
        let pages = count.div_ceil(FIELDS).max(1);
        let page = requested.within(pages);
        let fields = page
            .items(FIELDS, count)
            .filter_map(|index| {
                let field = entry.field(index)?;
                let (value, truncated) = field.excerpt();
                Some(FieldPreview {
                    index: FieldIndex(index),
                    name: field.name.into_owned(),
                    value,
                    truncated,
                })
            })
            .collect();
        Some(RecordPage {
            index,
            summary: entry.summary(),
            page,
            pages,
            fields,
        })
    }
    fn value(&self, trace: &PreviewTrace, requested: ValuePosition) -> Option<ValuePage> {
        let (record, entry) = self.entry(trace, requested.record)?;
        let field = requested.field.0.min(entry.field_count().saturating_sub(1));
        let value = entry.field(field)?.part(requested.part);
        Some(ValuePage {
            position: ValuePosition {
                record,
                field: FieldIndex(field),
                part: value.part,
            },
            summary: entry.summary(),
            value,
        })
    }
}

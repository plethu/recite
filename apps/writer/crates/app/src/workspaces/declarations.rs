//! Bounded declaration inspection; the shared Session remains the canonical schema/source owner.
use super::*;
use recite_writer_session::PageIndex;
use recite_writer_session::declarations::entries;
mod producer;
pub mod source;
#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Inspect,
    Source,
    Producer,
}
impl Writer {
    pub fn show_declaration_source(&mut self) {
        self.workspaces.declarations.mode = Mode::Source;
    }
    pub fn show_declaration_producer(&mut self) {
        self.workspaces.declarations.mode = Mode::Producer;
    }
}
/// What the sheet shows for the chosen declaration.
pub enum Detail {
    /// Parameter names and their author-facing types, in declaration order.
    Parameters(Vec<(String, String)>),
    /// An input's author-facing type.
    Type(String),
    /// Prose, such as a speaker's display name or a registry's values, shown whole.
    Prose(String),
}
pub struct Row {
    pub name: String,
    pub kind: String,
    folded: String,
    pub detail: Detail,
}
impl Row {
    pub fn new((name, kind, detail): (String, String, entries::Detail)) -> Self {
        let folded = format!("{name} {kind}").to_lowercase();
        Self {
            name,
            kind,
            folded,
            detail: match detail {
                entries::Detail::Parameters(parameters) => Detail::Parameters(parameters),
                entries::Detail::Type(kind) => Detail::Type(kind),
                entries::Detail::Text(text) => Detail::Prose(text),
            },
        }
    }
}
/// A declaration's row, by its place among them all.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RowIndex(usize);
impl RowIndex {
    pub fn of(self, rows: &[Row]) -> &Row {
        &rows[self.0]
    }
}
#[derive(Default)]
pub struct Panel {
    pub mode: Mode,
    pub producer: producer::Panel,
    pub source: source::Panel,
    pub rows: Vec<Row>,
    pub query: String,
    pub matches: Vec<RowIndex>,
    pub selected: Option<RowIndex>,
}
impl Panel {
    pub(crate) fn describe_producer(&mut self, pages: Vec<String>) {
        self.producer = producer::Panel {
            pages,
            page: PageIndex::FIRST,
        };
    }
    pub(crate) fn replace(&mut self, rows: Vec<Row>) {
        self.rows = rows;
        self.filter(self.query.clone());
    }
    pub fn filter(&mut self, query: String) {
        let needle = query.trim().to_lowercase();
        self.matches = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(index, row)| row.folded.contains(&needle).then_some(RowIndex(index)))
            .collect();
        self.query = query;
        self.selected = self.matches.first().copied();
    }
    pub fn choose(&mut self, name: &str, kind: &str) {
        self.selected = self
            .rows
            .iter()
            .position(|row| row.name == name && row.kind == kind)
            .map(RowIndex);
    }
    /// Where the chosen declaration sits among the matches, so the list can scroll to it.
    pub fn chosen_position(&self) -> usize {
        self.selected
            .and_then(|selected| self.matches.iter().position(|row| *row == selected))
            .unwrap_or_default()
    }
}
pub use producer::description as producer_description;

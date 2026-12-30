//! SugarCube's macros and markup.
use super::builtin::{Builtin, sugarcube as builtin};
use super::reader::{Items, Reader, Until};
use super::scan::{Argument, arguments, parts, variable_len};
use super::syntax::{Asks, Branch, Item, ItemKind, Link};
use crate::script::expression::Literal;
use crate::script::syntax::{Args, Effect, Problem, SourceLine};
use crate::{MigrationRemedy, guidance::Advice};

pub(super) const STYLES: &[(&str, &str)] = &[
    ("''", "b"),
    ("//", "i"),
    ("__", "u"),
    ("==", "s"),
    ("~~", "sub"),
    ("^^", "sup"),
];

pub(super) struct Macro<'a> {
    /// With the `/` of one that closes another.
    pub(super) whole_name: &'a str,
    args: &'a str,
    len: usize,
}

impl<'a> Macro<'a> {
    pub(super) fn read(text: &'a str) -> Option<Self> {
        let inner = text.strip_prefix("<<")?;
        let start = inner.trim_prefix('/');
        let is_name =
            |character: char| character.is_alphanumeric() || matches!(character, '-' | '_');
        let end = match start.chars().next()? {
            '=' | '-' => 1,
            first if first.is_alphabetic() => start.find(|character| !is_name(character))?,
            _ => return None,
        };
        let whole_name = &inner[..inner.len() - start.len() + end];
        let after = &inner[whole_name.len()..];
        let args = &after[..args_len(after)?];
        Some(Self {
            whole_name,
            args: args.trim(),
            len: "<<>>".len() + whole_name.len() + args.len(),
        })
    }

    fn closed(&self) -> Option<&'a str> {
        self.whole_name.strip_prefix('/')
    }
}

/// Where the `>>` that isn't in quotes or a link is.
fn args_len(text: &str) -> Option<usize> {
    let mut quote = None;
    let mut is_escaped = false;
    let mut in_link = false;
    for (offset, character) in text.char_indices() {
        let rest = &text[offset..];
        match (quote, character) {
            _ if is_escaped => is_escaped = false,
            (Some(_), '\\') => is_escaped = true,
            (Some(open), _) => {
                if open == character {
                    quote = None;
                }
            }
            (None, '[') if rest.starts_with("[[") => in_link = true,
            (None, ']') if rest.starts_with("]]") => in_link = false,
            (None, '"' | '\'' | '`') if !in_link => quote = Some(character),
            (None, '>') if rest.starts_with(">>") => return Some(offset),
            _ => {}
        }
    }
    None
}

pub(super) fn read<'a>(reader: &mut Reader<'a>, items: &mut Items<'a>) -> bool {
    let rest = reader.rest();
    let at = reader.at();
    if let Some(found) = Macro::read(rest) {
        reader.offset += found.len;
        reader.sugarcube_macro(at, &found, items);
        return true;
    }
    let is_in_word = reader.body.text[..reader.offset].ends_with(char::is_alphanumeric);
    if let Some(len) = variable_len(rest).filter(|_| rest.starts_with('$') || !is_in_word) {
        items.push(at, ItemKind::Show(&rest[..len]));
        reader.offset += len;
        return true;
    }
    for (open, close) in [("/*", "*/"), ("/%", "%/")] {
        if rest.starts_with(open) {
            reader.comment(items, open, close);
            return true;
        }
    }
    for (open, close) in [("\"\"\"", "\"\"\""), ("{{{", "}}}")] {
        if let Some(inner) = rest.strip_prefix(open)
            && let Some(end) = inner.find(close)
        {
            items.text(at, &inner[..end]);
            reader.offset += open.len() + end + close.len();
            return true;
        }
    }
    if rest.starts_with("--") {
        let is_rule = rest.starts_with("----") && reader.is_line_start();
        let len = if is_rule {
            rest.len() - rest.trim_start_matches('-').len()
        } else {
            items.text(at, "—");
            "--".len()
        };
        reader.offset += len;
        return true;
    }
    if let Some(css) = rest.strip_prefix("@@") {
        let css = &css[..css_len(css)];
        if !css.is_empty() {
            reader.lose_looks(at, css.trim_end_matches(';'));
        }
        reader.offset += "@@".len() + css.len();
        return true;
    }
    let bullets = rest.len() - rest.trim_start_matches(['!', '*', '#', '>']).len();
    if bullets > 0 && reader.is_line_start() {
        reader.offset += bullets;
        return true;
    }
    false
}

/// How long the CSS after an `@@` is.
fn css_len(text: &str) -> usize {
    let mut len = 0;
    for part in text.split_inclusive(';') {
        let css = part.trim_end_matches(';').trim();
        let is_selector = css.starts_with(['.', '#']) && !css.contains(char::is_whitespace);
        let is_property = css.split_once(':').is_some_and(|(name, _)| {
            name.trim()
                .chars()
                .all(|character| character.is_alphabetic() || character == '-')
        });
        if !part.ends_with(';') || !(is_selector || is_property) {
            break;
        }
        len += part.len();
    }
    len
}

impl<'a> Reader<'a> {
    fn sugarcube_macro(&mut self, at: SourceLine<'a>, found: &Macro<'a>, items: &mut Items<'a>) {
        match found.whole_name {
            _ if found.closed().is_some() => {}
            "if" => {
                let kind = self.sugarcube_if(at, found.args);
                self.push_from(at, kind, items);
            }
            "switch" => {
                let kind = self.switch(at, found.args);
                self.push_from(at, kind, items);
            }
            "link" | "button" => {
                let kind = self.link_macro(at, found);
                self.push_from(at, kind, items);
            }
            "set" | "run" => {
                for part in parts(found.args, &[',', ';']) {
                    items.push(at, ItemKind::Logic(part));
                }
            }
            "=" | "-" | "print" => items.push(at, ItemKind::Show(found.args)),
            "goto" => {
                let target = match arguments(found.args).first() {
                    Some(Argument::Link(inner)) => self.link(inner).target,
                    Some(argument) => argument.text().into(),
                    None => "".into(),
                };
                items.push(at, ItemKind::GoTo(target));
            }
            "nobr" => {
                let joined = std::mem::replace(&mut self.joins_lines, true);
                items.append(self.inside(at, found.whole_name, &["/nobr"]));
                self.joins_lines = joined;
            }
            "silently" => items.append(silent(self.inside(at, "silently", &["/silently"]))),
            name @ ("else" | "elseif" | "case" | "default") => {
                let outer = if name.starts_with("else") {
                    "an `<<if>>`"
                } else {
                    "a `<<switch>>`"
                };
                let detail = format!("Put this `<<{name}>>` inside {outer}.");
                self.push_from(at, ItemKind::Unsupported(detail.into()), items);
            }
            "silent" => items.append(silent(self.inside(at, "silent", &["/silent"]))),
            _ => self.other_macro(at, found, items),
        }
    }

    pub(super) fn push_from(&self, at: SourceLine<'a>, kind: ItemKind<'a>, items: &mut Items<'a>) {
        let last = self.last();
        items.add(Item { at, last, kind });
    }

    /// What's between a macro and the one that closes it, which is read too.
    fn inside(
        &mut self,
        at: SourceLine<'a>,
        name: &str,
        until: &'static [&'static str],
    ) -> Vec<Item<'a>> {
        let items = self.items(Until::Macro(until));
        match Macro::read(self.rest()) {
            Some(close) => self.offset += close.len,
            None => self.unclosed(at, name),
        }
        items
    }

    fn unclosed(&mut self, at: SourceLine<'a>, name: &str) {
        let detail = format!("This `<<{name}>>` has no `<</{name}>>`.");
        self.problems.push(Problem::new(at, detail));
    }

    fn sugarcube_if(&mut self, at: SourceLine<'a>, condition: &'a str) -> ItemKind<'a> {
        let mut branches = Vec::new();
        let mut next = Some((at, Asks::Condition(condition)));
        while let Some((branch_at, asks)) = next.take() {
            let items = self.items(Until::Macro(&["elseif", "else", "/if"]));
            branches.push(Branch {
                at: branch_at,
                asks,
                items,
            });
            let after = self.at();
            let Some(found) = Macro::read(self.rest()) else {
                self.unclosed(at, "if");
                break;
            };
            self.offset += found.len;
            next = match (found.whole_name, found.args.strip_prefix("if ")) {
                ("elseif", _) => Some((after, Asks::Condition(found.args))),
                ("else", Some(condition)) => Some((after, Asks::Condition(condition))),
                ("else", None) => Some((after, Asks::Nothing)),
                _ => None,
            };
        }
        ItemKind::If(branches)
    }

    fn switch(&mut self, at: SourceLine<'a>, subject: &'a str) -> ItemKind<'a> {
        const ENDS: &[&str] = &["case", "default", "/switch"];
        let mut branches = Vec::new();
        self.items(Until::Macro(ENDS));
        loop {
            let branch_at = self.at();
            let Some(found) = Macro::read(self.rest()) else {
                self.unclosed(at, "switch");
                break;
            };
            self.offset += found.len;
            let asks = match found.whole_name {
                "case" => Asks::Case {
                    subject,
                    values: found.args,
                },
                "default" => Asks::Nothing,
                _ => break,
            };
            branches.push(Branch {
                at: branch_at,
                asks,
                items: self.items(Until::Macro(ENDS)),
            });
        }
        ItemKind::If(branches)
    }

    fn link_macro(&mut self, at: SourceLine<'a>, found: &Macro<'a>) -> ItemKind<'a> {
        let close: &'static [&'static str] = match found.whole_name {
            "link" => &["/link"],
            _ => &["/button"],
        };
        let actions = self.inside(at, found.whole_name, close);
        let args = arguments(found.args);
        let link = match args.as_slice() {
            [Argument::Link(inner), ..] => self.link(inner),
            [text, target @ ..] => Link {
                source: text.text(),
                label: self.label(at, text.text()),
                target: target.first().map_or("", |target| target.text()).into(),
                actions: Vec::new(),
                needs: None,
            },
            [] => return ItemKind::Unsupported("This link has no text.".into()),
        };
        picked(link, actions)
    }

    /// Reads a macro that Recite has nothing for, or that isn't SugarCube's own.
    fn other_macro(&mut self, at: SourceLine<'a>, found: &Macro<'a>, items: &mut Items<'a>) {
        let is_container = self.skip_to_close(found.whole_name);
        let detail = match builtin(found.whole_name) {
            Some(Builtin::Unsupported(detail)) => detail,
            Some(Builtin::Silent) => return,
            None if is_container => format!(
                "Recite can't convert `<<{}>>`. Write the text inside it in Recite, and use an \
                 effect for anything else it does.",
                found.whole_name
            )
            .into(),
            None => {
                let args = arguments(found.args)
                    .iter()
                    .map(Argument::literal)
                    .collect::<Result<Vec<Literal<'_>>, _>>();
                let effect = Effect {
                    function: found.whole_name.into(),
                    args: args.map(Args::Values).map_err(Advice::calculation),
                };
                items.push(at, ItemKind::Effect(effect));
                return;
            }
        };
        self.push_from(at, ItemKind::Unsupported(detail), items);
    }

    /// Skips what's inside the macro called `name`, if anything closes it.
    fn skip_to_close(&mut self, name: &'a str) -> bool {
        if self.never_closed.contains(name) {
            return false;
        }
        let rest = self.rest();
        let mut depth = 1_usize;
        let mut closes = false;
        for (at, _) in rest.match_indices("<<") {
            let Some(found) = Macro::read(&rest[at..]) else {
                continue;
            };
            if found.whole_name == name {
                depth += 1;
            } else if found.closed() == Some(name) {
                closes = true;
                depth -= 1;
                if depth == 0 {
                    self.offset += at + found.len;
                    return true;
                }
            }
        }
        if !closes {
            self.never_closed.insert(name);
        }
        false
    }
}

/// The link that goes to its own target, or wherever `actions` go.
pub(super) fn picked<'a>(mut link: Link<'a>, actions: Vec<Item<'a>>) -> ItemKind<'a> {
    for item in actions {
        match item.kind {
            ItemKind::GoTo(target) if link.target.is_empty() => {
                link.target = target;
                break;
            }
            // Nobody sees what a link says once it's picked.
            _ if item.is_inline() && !matches!(item.kind, ItemKind::Comment(_)) => {}
            _ => link.actions.push(item),
        }
    }
    if link.target.is_empty() {
        return ItemKind::Unsupported(Advice::with(STAYS, MigrationRemedy::Link));
    }
    ItemKind::Link(link)
}

/// `items` without anything that shows.
fn silent(items: Vec<Item<'_>>) -> Vec<Item<'_>> {
    let mut silent = Vec::with_capacity(items.len());
    for mut item in items {
        if let ItemKind::If(branches) = &mut item.kind {
            for branch in branches {
                branch.items = self::silent(std::mem::take(&mut branch.items));
            }
        } else if item.is_inline() && !matches!(item.kind, ItemKind::Comment(_)) {
            continue;
        }
        silent.push(item);
    }
    silent
}

const STAYS: &str = "In Recite, a choice always goes to a block. Put what this link \
                                shows in a passage of its own, and link to that.";

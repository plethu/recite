//! Yarn files as nodes.
use super::Problem;
use super::body::Reader;
use crate::script::syntax::{Header, Node, Script, SourceLine, Statement};
use crate::script::text::Tags;

/// Headers that only place a node in an editor.
const EDITOR_HEADERS: [&str; 2] = ["colorID", "position"];

pub(super) fn parse<'a>(source: &'a str, tags: &Tags<'_>) -> Script<'a> {
    let mut script = Script::default();
    let mut lines = lines(source);
    let mut title = None;
    let mut headers = Vec::new();
    let mut conditions = Vec::new();
    // Comments outside a body go at the start of the next one.
    let mut comments = Vec::new();
    while let Some(line) = lines.next() {
        let text = line.text.trim();
        if text == "---" {
            let mut body = Vec::new();
            let is_closed = loop {
                match lines.next() {
                    Some(line) if line.text.trim() == "===" => break true,
                    Some(line) => body.push(line),
                    None => break false,
                }
            };
            let headers = std::mem::take(&mut headers);
            let conditions = std::mem::take(&mut conditions);
            let Some(Header { value, at, .. }) = title.take() else {
                script
                    .broken
                    .push(Problem::new(line, "This Yarn node has no title."));
                continue;
            };
            if !is_closed {
                script
                    .broken
                    .push(Problem::new(at, "This Yarn node has no `===` after it."));
                continue;
            }
            let lines = body;
            let (body, problems) = Reader::read(&lines, std::mem::take(&mut comments), tags);
            script.nodes.push(Node {
                title: value,
                at,
                headers,
                conditions,
                lines,
                body,
                problems,
            });
        } else if let Some(comment) = text.strip_prefix("//") {
            if script.nodes.is_empty() {
                script.comments.push(comment.trim());
            } else {
                comments.push(Statement::of_comment(line, comment.trim()));
            }
        } else if let Some((key, value)) = text.split_once(':') {
            let (value, comment) = match value.split_once("//") {
                Some((value, comment)) => (value, Some(comment.trim())),
                None => (value, None),
            };
            comments.extend(comment.map(|comment| Statement::of_comment(line, comment)));
            let header = Header {
                key: key.trim().into(),
                value: value.trim().into(),
                at: line,
            };
            match &*header.key {
                "title" => title = Some(header),
                "when" => conditions.push(header),
                key if EDITOR_HEADERS.contains(&key) => {}
                _ => headers.push(header),
            }
        } else if !text.is_empty() {
            let detail = if text.starts_with('#') {
                "Recite has no file tags. Put this in a node's headers."
            } else {
                "This isn't part of a Yarn node."
            };
            script.broken.push(Problem::new(line, detail));
        }
    }
    if let Some(Header { at, .. }) = title.or(headers.pop()).or(conditions.pop()) {
        script
            .broken
            .push(Problem::new(at, "This Yarn node has no `---` and `===`."));
    }
    if let Some(last) = script.nodes.last_mut() {
        last.body.append(&mut comments);
    }
    script
}

/// Yarn also ends a line at a carriage return on its own.
fn lines(source: &str) -> impl Iterator<Item = SourceLine<'_>> {
    source
        .split('\n')
        .flat_map(|line| line.trim_suffix('\r').split('\r'))
        .enumerate()
        .map(|(index, text)| SourceLine {
            line_number: index + 1,
            text,
        })
}

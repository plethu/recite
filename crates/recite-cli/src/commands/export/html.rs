//! A script as one self-contained HTML page in Writer's print palette, which prints as it reads.

use std::fmt::Write as _;

use super::rows::{Document, ID_COLUMN_CHARS, Languages, Row, Target, Voice};

const STYLE: &str = include_str!("script.css");
pub(super) fn render(document: &Document) -> String {
    let languages = &document.languages;
    let mut out = String::from("<!DOCTYPE html>\n");
    match &languages.words {
        Some(words) => {
            let _ = writeln!(out, "<html lang=\"{}\">", escape(words));
        }
        None => out.push_str("<html>\n"),
    }
    let id_chars = document
        .rows
        .iter()
        .filter_map(|row| match row {
            Row::Line { id, .. } | Row::Choice { id, .. } => Some(id.chars().count()),
            Row::Block { .. } | Row::Cue { .. } | Row::Jump { .. } => None,
        })
        .max()
        .unwrap_or(0)
        .min(ID_COLUMN_CHARS);
    let _ = write!(
        out,
        "<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{title}</title>\n<style>\n{STYLE}</style>\n</head>\n<body>\n<main style=\"--id-chars: {id_chars}\">\n<header>\n<h1>{title}</h1>\n",
        title = escape(&document.title),
    );
    let interface = lang(languages, Some(&languages.interface));
    if let Some(language) = &document.language {
        let _ = writeln!(
            out,
            "<p class=\"language\"{interface}>{}</p>",
            escape(language)
        );
    }
    out.push_str("</header>\n");

    let mut in_section = false;
    let mut in_list = false;
    for row in &document.rows {
        if in_list && !row.continues_list() {
            out.push_str("</ol>\n");
            in_list = false;
        }
        match row {
            Row::Block { id, location } => {
                if in_section {
                    out.push_str("</section>\n");
                }
                in_section = true;
                let _ = writeln!(
                    out,
                    "<section aria-labelledby=\"{id}\">\n<h2 id=\"{id}\">{id}</h2>\n<p class=\"location\">{location}</p>",
                    id = escape(id),
                    location = escape(location),
                );
            }
            Row::Line {
                depth,
                voice,
                direction,
                text,
                untranslated,
                id,
            } => {
                let class = match voice {
                    Voice::Unspoken => "line unspoken",
                    Voice::Speaker(_) | Voice::Continuing(_) => "line",
                };
                let _ = write!(out, "<div class=\"{class}\"{}>", depth_style(*depth));
                let mut label = match voice {
                    Voice::Speaker(speaker) => escape(speaker),
                    Voice::Continuing(_) | Voice::Unspoken => String::new(),
                };
                if let Some(direction) = direction {
                    let _ = write!(
                        label,
                        " <span class=\"direction\">({})</span>",
                        escape(direction)
                    );
                }
                if !label.is_empty() {
                    let _ = write!(out, "<p class=\"speaker\">{}</p>", label.trim_start());
                }
                let _ = writeln!(
                    out,
                    "<p class=\"text\" dir=\"auto\"{}>{}{}</p><p class=\"id\">{}</p></div>",
                    lang(languages, languages.of_words(untranslated.is_some())),
                    escape(text),
                    untranslated_html(untranslated.as_deref(), &interface),
                    escape(id),
                );
            }
            Row::Cue { depth, text } => {
                let _ = writeln!(
                    out,
                    "<p class=\"cue\"{}{interface}>{}</p>",
                    depth_style(*depth),
                    escape(text)
                );
            }
            Row::Jump { depth, target } => {
                let _ = writeln!(
                    out,
                    "<p class=\"jump\"{}>{}</p>",
                    depth_style(*depth),
                    target_html(target, &interface)
                );
            }
            Row::Choice {
                depth,
                number,
                text,
                untranslated,
                requires,
                target,
                id,
            } => {
                if !in_list {
                    let _ = writeln!(out, "<ol class=\"choices\"{}>", depth_style(*depth));
                    in_list = true;
                }
                let requires = requires
                    .as_deref()
                    .map(|requires| {
                        format!(
                            "<span class=\"note\"{interface}>{}</span> ",
                            escape(requires)
                        )
                    })
                    .unwrap_or_default();
                let _ = writeln!(
                    out,
                    "<li value=\"{number}\"><span class=\"number\" aria-hidden=\"true\">{number}.</span><span class=\"text\" dir=\"auto\"{}>{}{}</span><span class=\"id\">{}</span><span class=\"meta\">{requires}{}</span></li>",
                    lang(languages, languages.of_words(untranslated.is_some())),
                    escape(text),
                    untranslated_html(untranslated.as_deref(), &interface),
                    escape(id),
                    target_html(target, &interface),
                );
            }
        }
    }
    if in_list {
        out.push_str("</ol>\n");
    }
    if in_section {
        out.push_str("</section>\n");
    }
    out.push_str("</main>\n</body>\n</html>\n");
    out
}

/// A `lang` attribute for text in `language` when it differs from the page's. An empty one says
/// the language isn't known.
fn lang(languages: &Languages, language: Option<&str>) -> String {
    if language == languages.words.as_deref() {
        String::new()
    } else {
        format!(" lang=\"{}\"", escape(language.unwrap_or_default()))
    }
}

fn depth_style(depth: usize) -> String {
    if depth == 0 {
        String::new()
    } else {
        format!(" style=\"--depth: {depth}\"")
    }
}

fn untranslated_html(untranslated: Option<&str>, interface: &str) -> String {
    untranslated
        .map(|untranslated| {
            format!(
                " <span class=\"note\"{interface}>({})</span>",
                escape(untranslated)
            )
        })
        .unwrap_or_default()
}

/// An arrow and where a row leads, kept on one line.
fn target_html(target: &Target, interface: &str) -> String {
    match target {
        Target::Block(block) => format!(
            "<a class=\"target\" href=\"#{block}\">→\u{a0}{block}</a>",
            block = escape(block)
        ),
        Target::Omitted(block) => {
            format!("<span class=\"target\">→\u{a0}{}</span>", escape(block))
        }
        Target::End(end) => format!(
            "<span class=\"target end\"{interface}>→\u{a0}{}</span>",
            escape(end)
        ),
    }
}

fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            _ => escaped.push(character),
        }
    }
    escaped
}

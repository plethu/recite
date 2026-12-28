//! Writes a Twee 3 story, in one file because Twine imports one at a time. Twee has no string
//! tables, so each language is a story too. What a story does beyond text and links belongs to its
//! story format, so nothing here depends on one.
mod names;
mod passages;
mod text;

use recite_core::ast::SourceFile;
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::languages::{Language, languages};
use super::supplied::Supplied;
use super::walk::walk;
use super::{ExportError, ExportRequest, Exported, ExportedFile, json, origin};
use names::Vocabulary;
use passages::Passages;

/// Tells an import that Recite wrote the comments.
pub(crate) const CREATOR: &str = "Recite";

#[derive(Serialize)]
struct StoryData<'a> {
    ifid: String,
    creator: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    start: Option<&'a str>,
}

pub(super) fn write(
    request: &ExportRequest<'_>,
    sources: &[SourceFile],
) -> Result<Exported, ExportError> {
    let mut vocabulary = Vocabulary::new(request, sources);
    let languages = languages(request, &mut vocabulary.findings);
    let mut files = vec![ExportedFile {
        path: format!("{}.twee", request.name),
        contents: story(request, sources, None, &mut vocabulary)?,
        origins: sources.iter().map(origin).collect(),
    }];
    for language in &languages {
        files.push(ExportedFile::generated(
            format!("{}.{}.twee", request.name, language.tag),
            story(request, sources, Some(language), &mut vocabulary)?,
        ));
    }
    Ok(Exported {
        files,
        starts: request
            .starts()
            .iter()
            .map(|block| vocabulary.passages.of(block))
            .collect(),
        supplied: Supplied::default(),
        findings: vocabulary.findings,
    })
}

fn story<'a>(
    request: &ExportRequest<'a>,
    sources: &[SourceFile],
    language: Option<&Language<'a>>,
    vocabulary: &mut Vocabulary,
) -> Result<String, ExportError> {
    let start = request
        .start(sources)
        .map(|block| vocabulary.passages.of(block));
    let mut passages = Passages::new(request, language, vocabulary);
    for (source, text) in sources.iter().zip(request.sources) {
        passages.start_file();
        walk(source, text.source, request.schema, &mut passages)?;
    }
    let title = match language {
        Some(language) => format!("{} ({})", request.name, language.tag),
        None => request.name.to_owned(),
    };
    let data = json(&StoryData {
        ifid: ifid(&title, &request.starts()),
        creator: CREATOR,
        start: start.as_deref(),
    });
    Ok(format!(
        ":: StoryTitle\n{title}\n\n:: StoryData\n{data}{}",
        passages.finish()
    ))
}

/// An ID for the story, which stays the same as its text changes. It has the form of a random UUID.
fn ifid(title: &str, starts: &[&str]) -> String {
    let story = [&[title], starts].concat().join("\0");
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&Sha256::digest(story).0[..16]);
    let id = u128::from_be_bytes(bytes) & !(0xf << 76) & !(0b11 << 62) | (0x4 << 76) | (0b10 << 62);
    let hex = format!("{id:032X}");
    [
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..],
    ]
    .join("-")
}

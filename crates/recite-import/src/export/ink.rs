//! Writes an Ink story: an `.ink` file for each source, and a main file that includes them and
//! declares what the game supplies. Ink has no string tables, so each language is a story too.
mod flow;
mod names;
mod plurals;
mod story;
mod text;
mod vocabulary;

use recite_core::ast::SourceFile;

use super::languages::{Language, languages};
use super::walk::walk;
use super::{
    ExportError, ExportRequest, Exported, ExportedFile, exported_path, has_source_folder, origin,
};
use story::Story;
use vocabulary::Vocabulary;

const EXTENSION: &str = ".ink";
const MAIN: &str = "main.ink";
/// The folder that holds each language's story.
const LOCALES: &str = "locales";

pub(super) fn write(
    request: &ExportRequest<'_>,
    sources: &[SourceFile],
) -> Result<Exported, ExportError> {
    let mut vocabulary = Vocabulary::new(request, sources);
    let languages = languages(request, &mut vocabulary.findings);
    let written = stories(request, sources, None, &mut vocabulary)?;
    let translated = languages
        .iter()
        .map(|language| stories(request, sources, Some(language), &mut vocabulary))
        .collect::<Result<Vec<_>, _>>()?;

    let start = start(request, sources).map(|block| vocabulary.knots.of(block));
    let main = main_file(&written, start.as_deref(), &vocabulary);
    let mut files = written;
    files.push(ExportedFile::generated(MAIN.to_owned(), main.clone()));
    for (language, stories) in languages.iter().zip(translated) {
        let folder = format!("{LOCALES}/{}", language.tag);
        files.extend(stories.into_iter().map(|story| {
            ExportedFile::generated(format!("{folder}/{}", story.path), story.contents)
        }));
        files.push(ExportedFile::generated(
            format!("{folder}/{MAIN}"),
            main.clone(),
        ));
    }
    Ok(Exported {
        files,
        starts: request
            .starts
            .iter()
            .map(|block| vocabulary.knots.of(block))
            .collect(),
        findings: vocabulary.findings,
    })
}

fn stories<'a>(
    request: &ExportRequest<'a>,
    sources: &[SourceFile],
    language: Option<&Language<'a>>,
    vocabulary: &mut Vocabulary<'a>,
) -> Result<Vec<ExportedFile>, ExportError> {
    let paths = paths(sources);
    let mut story = Story::new(request, language, vocabulary);
    sources
        .iter()
        .zip(request.sources)
        .zip(paths)
        .map(|((source, text), path)| {
            walk(source, text.source, request.schema, &mut story)?;
            Ok(ExportedFile {
                path,
                contents: story.finish_file(),
                origin: Some(origin(source)),
            })
        })
        .collect()
}

/// Each source's file, out of the way of the ones the export adds.
fn paths(sources: &[SourceFile]) -> Vec<String> {
    let strip = has_source_folder(sources);
    let mut paths = sources
        .iter()
        .map(|source| exported_path(&source.path, strip, EXTENSION))
        .collect::<Vec<_>>();
    for index in 0..paths.len() {
        let is_taken = |path: &str| {
            let first = path.split('/').next().unwrap_or(path);
            [MAIN, LOCALES]
                .iter()
                .any(|own| first.eq_ignore_ascii_case(own))
        };
        if is_taken(&paths[index]) {
            let mut path = format!("_{}", paths[index]);
            while paths.iter().any(|other| other.eq_ignore_ascii_case(&path)) {
                path.insert(0, '_');
            }
            paths[index] = path;
        }
    }
    paths
}

/// The block the story opens with, for a game that doesn't choose one.
fn start<'a>(request: &ExportRequest<'a>, sources: &'a [SourceFile]) -> Option<&'a str> {
    if let [start, ..] = request.starts {
        return Some(start);
    }
    let blocks = || sources.iter().flat_map(|source| &source.blocks);
    blocks()
        .find(|block| block.is_default)
        .or(blocks().next())
        .map(|block| block.id.as_str())
}

fn main_file(stories: &[ExportedFile], start: Option<&str>, vocabulary: &Vocabulary<'_>) -> String {
    let mut main = String::new();
    for story in stories {
        main.extend(["INCLUDE ", &story.path, "\n"]);
    }
    main.push_str(&vocabulary.declarations());
    if let Some(start) = start {
        main.extend(["\n-> ", start, "\n"]);
    }
    main.push_str(&vocabulary.fallbacks());
    main
}

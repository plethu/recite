//! What an editor checks after each change to a translated scene: its text against three
//! catalogues. Reading the catalogues is untimed.
use std::fmt::Write as _;

use recite_compiler::authoring::{TranslationCatalog, untranslated_blocks};
use recite_core::Diagnostic;
use recite_core::po::{PoDocument, PoStatusIndex};

const LANGUAGES: [&str; 3] = ["cy", "fr", "ja"];
/// One block in this many has a line the last language lacks.
const LACKING: usize = 10;

pub(super) struct Input {
    source: String,
    catalogs: Vec<TranslationCatalog>,
    blocks: usize,
}

/// `blocks` blocks of `lines` lines.
pub(super) fn prepare(blocks: usize, lines: usize) -> Input {
    let mut source = String::new();
    let mut catalogs =
        LANGUAGES.map(|language| format!("msgid \"\"\nmsgstr \"Language: {language}\\n\"\n\n"));
    for block in 0..blocks {
        let _ = writeln!(source, ":: b{block}");
        for line in 0..lines {
            let (id, text) = (
                format!("b{block}_l{line}"),
                format!("Line {line} of {block}."),
            );
            let _ = write!(source, "> @{id}\n  {text}\n");
            let lacking = block % LACKING == 0 && line == 0;
            let translated = LANGUAGES.len() - usize::from(lacking);
            for catalog in &mut catalogs[..translated] {
                let _ = write!(
                    catalog,
                    "msgctxt \"{id}\"\nmsgid \"{text}\"\nmsgstr \"x\"\n\n"
                );
            }
        }
        source.push_str("-> END\n");
    }
    let catalogs = catalogs
        .into_iter()
        .map(|catalog| {
            let document = PoDocument::parse(catalog).unwrap_or_else(|e| panic!("catalogue: {e}"));
            let status = PoStatusIndex::new(document).unwrap_or_else(|e| panic!("contexts: {e}"));
            TranslationCatalog::new("catalogue.po", status)
        })
        .collect();
    Input {
        source,
        catalogs,
        blocks,
    }
}

pub(super) fn run(input: Input) -> (Input, Vec<Diagnostic>) {
    let findings = untranslated_blocks("scene.recite", &input.source, &input.catalogs);
    (input, findings)
}

pub(super) fn validate((input, findings): (Input, Vec<Diagnostic>)) {
    assert_eq!(findings.len(), input.blocks.div_ceil(LACKING));
    assert!(
        findings
            .iter()
            .all(|finding| finding.message.ends_with(": ja"))
    );
}

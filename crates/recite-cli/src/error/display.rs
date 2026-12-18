//! The English, developer-facing text of each error, as logs and `{error}` show it. Messages
//! for people come from the localised catalogue in `user_message`.

use super::{CliError, SchemaSourceRefusal};
use crate::fs::display_path;

impl std::fmt::Display for CliError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Import(error) => write!(formatter, "{error}"),
            Self::ImportInput(refusal) => refusal.fmt(formatter),
            Self::ImportJson(error) => write!(formatter, "migration JSON: {error}"),
            Self::Core(error) => write!(formatter, "{error}"),
            Self::Compile(error) => write!(formatter, "{error}"),
            Self::CompiledValue(error) => write!(formatter, "{error}"),
            Self::DecodeAsset { path, source } => {
                write!(
                    formatter,
                    "failed to decode compiled asset {}: {source}",
                    display_path(path)
                )
            }
            Self::Diagnostics => formatter.write_str("diagnostics reported"),
            Self::DiagnosticRendering { source } => {
                write!(formatter, "failed to render diagnostic: {source}")
            }
            Self::DialogueCatalogInvalid { path, source } => write!(formatter, "invalid dialogue catalog {}: {source}", display_path(path)),
            Self::DialogueCatalogConflict {
                path,
                locale,
                context,
                source_text,
            } => write!(
                formatter,
                "dialogue catalog {} has conflicting translations for locale `{locale}`, context `{context}`, source text `{source_text}`",
                display_path(path)
            ),
            Self::DialogueCatalogPluralFormsConflict {
                path,
                locale,
                existing,
                provided,
            } => write!(
                formatter,
                "dialogue catalog {} has conflicting Plural-Forms headers for locale `{locale}` (existing `{existing}`, provided `{provided}`)",
                display_path(path)
            ),
            Self::DialogueCatalogMalformed {
                path,
                line,
                reason,
            } => write!(
                formatter,
                "failed to parse dialogue catalog {} at line {line}: {}",
                display_path(path),
                reason.fallback_message()
            ),
            Self::DialogueCatalogMissingLocale => formatter.write_str(
                "dialogue catalogs require a dialogue locale; pass --locale for play or set [dialogue].locale in the fixture",
            ),
            Self::DialogueCatalogSpecInvalid { spec } => write!(
                formatter,
                "invalid dialogue catalog `{spec}`; expected LOCALE=PATH"
            ),
            Self::DialogueLocaleInvalid { field, source } => write!(
                formatter,
                "invalid dialogue locale in {field}: `{}`; expected a BCP-47 locale such as \"en-US\"",
                source.value()
            ),
            Self::DiagnosticCodeMalformed {
                code,
                suggestion,
            } => {
                write!(
                    formatter,
                    "malformed diagnostic code `{code}`: expected an uppercase namespaced code such as RECITE_PARSE001"
                )?;
                if let Some(suggestion) = suggestion {
                    write!(formatter, "; did you mean `{suggestion}`?")?;
                }
                Ok(())
            }
            Self::DiagnosticCodeUnknown { code, suggestion } => {
                write!(formatter, "unknown diagnostic code `{code}`")?;
                if let Some(suggestion) = suggestion {
                    write!(formatter, "; did you mean `{suggestion}`?")?;
                }
                Ok(())
            }
            Self::FixtureChoiceIndexOutOfRange {
                index,
                choice_count,
                prompt_keys,
            } => write!(
                formatter,
                "fixture choice index {index} is out of range for prompt {} with {choice_count} choices; indexes are 1-based",
                prompt_keys.join("|")
            ),
            Self::FixtureChoiceNotInPrompt {
                choice,
                prompt_keys,
            } => write!(
                formatter,
                "fixture choice `{choice}` is not in prompt {}",
                prompt_keys.join("|")
            ),
            Self::AmbiguousFixtureChoice {
                block,
                prompt_count,
            } => write!(
                formatter,
                "fixture block choice `{block}` is ambiguous: the block contains {prompt_count} prompts; use a line ID"
            ),
            Self::FixtureToml { path, source } => {
                write!(
                    formatter,
                    "failed to parse fixture {}: {source}",
                    display_path(path)
                )
            }
            Self::CoverageRequirements { path, source } => {
                write!(
                    formatter,
                    "failed to parse coverage requirements {}: {source}",
                    display_path(path)
                )
            }
            Self::AssetMetadata { path, source } => write!(
                formatter,
                "failed to inspect compiled asset {}: {source}",
                display_path(path)
            ),
            Self::AssetNotFile { path } => write!(
                formatter,
                "compiled asset path {} is not a regular file",
                display_path(path)
            ),
            Self::Io(error) => write!(formatter, "{error}"),
            Self::MalformedCompiledAsset { reason } => {
                write!(formatter, "malformed compiled asset: {reason}")
            }
            Self::MissingPath(path) => write!(
                formatter,
                "input path does not exist: {}",
                display_path(path)
            ),
            Self::InvalidProjectRoot(path) => write!(
                formatter,
                "input project root is not a directory: {}",
                display_path(path)
            ),
            Self::MissingFixtureChoice { prompt_keys } => write!(
                formatter,
                "fixture has no answer for this prompt; add a [choices] entry keyed by {}, whose value is the ID of the choice to take",
                prompt_keys.join(" or ")
            ),
            Self::NoInputs => formatter.write_str("no .recite inputs found"),
            Self::FormatUnsafe { path } => write!(
                formatter,
                "left {} unchanged: formatting it would have changed more than its layout. This is a bug in `recite fmt`",
                display_path(path)
            ),
            Self::ProjectDefault(error) => error.fmt(formatter),
            Self::StableIdBaseline { reference, detail } => write!(
                formatter,
                "cannot read stable IDs at `{reference}`: {detail}"
            ),
            Self::StableIdEdit(refusal) => refusal.fmt(formatter),
            Self::BlockRename(refusal) => refusal.fmt(formatter),
            Self::Localisation(error) => error.fmt(formatter),
            Self::Save(error) => error.fmt(formatter),
            Self::OutputOverwritesInput { output, input } => write!(
                formatter,
                "refusing to overwrite input {} with output {}",
                display_path(input),
                display_path(output)
            ),
            Self::PlayEof { field } => {
                write!(formatter, "reached EOF while reading {field}")
            }
            Self::PlayInvalidInput(message) => write!(formatter, "invalid play input: {message}"),
            Self::PlayInterrupted => formatter.write_str("play interrupted"),
            Self::PlayTuiRequiresTerminal => formatter.write_str(
                "recite play --ui tui requires interactive stdin and stdout; use --ui plain for pipes, CI, or accessibility tools",
            ),
            Self::Read { path, source } => {
                write!(formatter, "failed to read {}: {source}", display_path(path))
            }
            Self::ReadDir { path, source } => {
                write!(
                    formatter,
                    "failed to read directory {}: {source}",
                    display_path(path)
                )
            }
            Self::Runtime(error) => write!(formatter, "{error}"),
            Self::SessionSnapshot(error) => write!(formatter, "{error}"),
            Self::Preview(error) => write!(formatter, "{error}"),
            Self::BlockingEffectNeedsAcknowledgement { effect } => write!(
                formatter,
                "blocking effect `{effect}` requires [effects].auto_ack_blocking = true in the fixture"
            ),
            Self::Bench { message } => formatter.write_str(message),
            #[cfg(feature = "bench")]
            Self::Benchmark(error) => write!(formatter, "{error}"),
            Self::BenchJson(error) => write!(formatter, "failed to read or write benchmark JSON: {error}"),
            Self::TraceJson(error) => write!(formatter, "failed to encode trace JSON: {error}"),
            Self::SchemaInspection(error) => write!(formatter, "{error}"),
            Self::UserConfig { source } => write!(formatter, "{source}"),
            Self::ProjectDiscovery { source } => write!(formatter, "{source}"),
            Self::ProjectSchema { source } => write!(formatter, "{source}"),
            Self::Upgrade(error) => write!(formatter, "{error}"),
            Self::SchemaSource { path, refusal } => match refusal {
                SchemaSourceRefusal::Unneeded => write!(
                    formatter,
                    "the project names no schema, so {} is not needed",
                    display_path(path)
                ),
                SchemaSourceRefusal::Mismatch => write!(
                    formatter,
                    "{} is not the source of the project's schema",
                    display_path(path)
                ),
            },
            Self::UiCatalog { source } => write!(formatter, "failed to load UI text catalog: {source}"),
            Self::Watch { message } => formatter.write_str(message),
            Self::WatchPreparation { source } => write!(formatter, "{source}"),
            Self::WatchPublisher { source } => write!(formatter, "{source}"),
            Self::WatchCoordinator { source, .. } => write!(formatter, "{source}"),
            Self::WatchRecovery { source, .. } => write!(formatter, "{source}"),
            Self::WriteUnrestored {
                path,
                source,
                backups,
            } => write!(
                formatter,
                "failed to write {}: {source}; restore these originals by hand: {}",
                display_path(path),
                unrestored(backups)
            ),
            Self::Write { path, source } => {
                write!(
                    formatter,
                    "failed to write {}: {source}",
                    display_path(path)
                )
            }
        }
    }
}

/// Each replaced file and where its original is, for an incomplete write.
pub(super) fn unrestored(backups: &[(std::path::PathBuf, std::path::PathBuf)]) -> String {
    backups
        .iter()
        .map(|(target, backup)| format!("{} from {}", display_path(target), display_path(backup)))
        .collect::<Vec<_>>()
        .join(", ")
}

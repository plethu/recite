use std::collections::BTreeSet;

use recite_core::LocaleId;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct Manifest {
    settings: Settings,
    pub(super) packages: Vec<Package>,
    #[serde(default)]
    object_definitions: Option<Definitions>,
    pub(super) languages: Vec<Language>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Settings {
    #[serde(rename = "set_UseScriptSupport")]
    use_script_support: String,
    #[serde(rename = "set_TextFormatter")]
    text_formatter: String,
    export_version: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct Package {
    id: String,
    is_included: bool,
    pub(super) files: Option<PackageFiles>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct PackageFiles {
    pub(super) objects: File,
    pub(super) texts: Option<File>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Definitions {
    types: File,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct File {
    pub(super) file_name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct Language {
    pub(super) culture_name: String,
    pub(super) is_voice_over: bool,
}

impl Manifest {
    pub(super) fn parse(source: &str) -> Result<Self, String> {
        if !source.trim_start().starts_with('{') {
            return Err("Expected an articy:draft X manifest/package JSON object.".to_owned());
        }
        let manifest: Self = serde_json::from_str(source).map_err(|error| {
            format!("Expected an articy:draft X manifest/package export: {error}")
        })?;
        if manifest.settings.export_version != "2.1" {
            return Err(
                "Unsupported articy manifest/package version. Expected ExportVersion 2.1."
                    .to_owned(),
            );
        }
        if manifest.settings.use_script_support != "True"
            || !manifest.settings.text_formatter.is_empty()
        {
            return Err(
                "Export with script support enabled and the text formatter unset.".to_owned(),
            );
        }
        if !manifest.packages.iter().any(|package| package.is_included) {
            return Err("The manifest lists no included packages.".to_owned());
        }
        let mut packages = BTreeSet::new();
        for package in manifest
            .packages
            .iter()
            .filter(|package| package.is_included)
        {
            if package.id.is_empty() || !packages.insert(package.id.as_str()) {
                return Err(format!("Empty or repeated package ID `{}`.", package.id));
            }
            if package.files.is_none() {
                return Err(format!(
                    "Included package `{}` has no Files object.",
                    package.id
                ));
            }
        }
        let mut paths = BTreeSet::new();
        for name in manifest.dependencies() {
            if !safe_filename(name) {
                return Err(format!(
                    "Unsafe manifest dependency path `{name}`. Expected a JSON filename beside the manifest."
                ));
            }
            let folded = name.to_ascii_lowercase();
            if !paths.insert(folded) {
                return Err(format!(
                    "Ambiguous manifest dependency path `{name}`. Use distinct filenames."
                ));
            }
        }
        let mut locales = BTreeSet::new();
        for language in manifest
            .languages
            .iter()
            .filter(|language| !language.is_voice_over)
        {
            let locale =
                LocaleId::new(&language.culture_name).map_err(|error| error.to_string())?;
            if !locales.insert(locale) {
                return Err(format!(
                    "Repeated text language `{}`.",
                    language.culture_name
                ));
            }
        }
        if locales.is_empty() {
            return Err("The manifest has no text language.".to_owned());
        }
        Ok(manifest)
    }

    pub(super) fn definitions(&self) -> Option<&str> {
        self.object_definitions
            .as_ref()
            .map(|entry| entry.types.file_name.as_str())
    }

    pub(super) fn included(&self) -> impl Iterator<Item = &PackageFiles> {
        self.packages
            .iter()
            .filter(|package| package.is_included)
            .filter_map(|package| package.files.as_ref())
    }

    pub(super) fn dependencies(&self) -> impl Iterator<Item = &str> + '_ {
        self.definitions()
            .into_iter()
            .chain(self.included().flat_map(|package| {
                std::iter::once(package.objects.file_name.as_str())
                    .chain(package.texts.iter().map(|text| text.file_name.as_str()))
            }))
    }
}

fn safe_filename(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".json") else {
        return false;
    };
    let device = stem
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    !name.starts_with('.')
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        && !matches!(
            device.as_bytes(),
            b"CON"
                | b"PRN"
                | b"AUX"
                | b"NUL"
                | [b'C', b'O', b'M', b'0'..=b'9']
                | [b'L', b'P', b'T', b'0'..=b'9']
        )
}

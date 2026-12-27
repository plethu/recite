use std::path::{Component, Path, PathBuf};

use lsp_types::Uri;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileUriError {
    /// `url` refused a URI the client's own parser accepted.
    #[cfg(any(unix, windows))]
    InvalidUri,
    NotFileUri,
    InvalidFilePath,
    InvalidLspUri,
}

pub(crate) fn uri_to_file_path(uri: &Uri) -> Option<PathBuf> {
    uri_to_file_path_checked(uri).ok()
}

pub(crate) fn file_path_to_uri(path: &Path) -> Option<Uri> {
    file_path_to_uri_checked(path).ok()
}

// `url` converts paths only on targets with a filesystem of their own. Elsewhere, as in a browser,
// files are open documents named by POSIX paths, and the URI the client sent is read directly:
// `url` would bring its hostname tables to a host that has no use for them.
#[cfg(any(unix, windows))]
pub(crate) fn uri_to_file_path_checked(uri: &Uri) -> Result<PathBuf, FileUriError> {
    let parsed = url::Url::parse(uri.as_str()).map_err(|_| FileUriError::InvalidUri)?;
    if parsed.scheme() != "file" {
        return Err(FileUriError::NotFileUri);
    }
    if !parsed.username().is_empty() || parsed.password().is_some() || parsed.port().is_some() {
        return Err(FileUriError::InvalidFilePath);
    }
    parsed
        .to_file_path()
        .map_err(|()| FileUriError::InvalidFilePath)
}

#[cfg(any(unix, windows))]
pub(crate) fn file_path_to_uri_checked(path: &Path) -> Result<Uri, FileUriError> {
    let url = url::Url::from_file_path(path).map_err(|()| FileUriError::InvalidFilePath)?;
    url.as_str()
        .parse()
        .map_err(|_| FileUriError::InvalidLspUri)
}

#[cfg(not(any(unix, windows)))]
pub(crate) use posix::{file_path_to_uri_checked, uri_to_file_path_checked};

#[cfg(any(test, not(any(unix, windows))))]
mod posix {
    use std::path::{Component, Path, PathBuf};

    use lsp_types::Uri;
    use percent_encoding::{AsciiSet, CONTROLS, percent_decode_str, utf8_percent_encode};

    use super::FileUriError;

    /// What `url` escapes in a path segment, so both conversions name a file alike.
    const PATH_SEGMENT: &AsciiSet = &CONTROLS
        .add(b' ')
        .add(b'"')
        .add(b'#')
        .add(b'<')
        .add(b'>')
        .add(b'?')
        .add(b'`')
        .add(b'{')
        .add(b'}')
        .add(b'/')
        .add(b'%');

    pub(crate) fn uri_to_file_path_checked(uri: &Uri) -> Result<PathBuf, FileUriError> {
        if !uri
            .scheme()
            .is_some_and(|scheme| scheme.as_str().eq_ignore_ascii_case("file"))
        {
            return Err(FileUriError::NotFileUri);
        }
        if let Some(authority) = uri.authority() {
            let host = authority.host().as_str();
            if authority.userinfo().is_some()
                || authority.port().is_some()
                || !(host.is_empty() || host.eq_ignore_ascii_case("localhost"))
            {
                return Err(FileUriError::InvalidFilePath);
            }
        }
        if !uri.path().is_absolute() {
            return Err(FileUriError::InvalidFilePath);
        }
        // Dot segments resolve as `url` resolves them when it parses a URI.
        let mut segments = Vec::new();
        for segment in uri.path().segments() {
            let decoded = percent_decode_str(segment.as_str())
                .decode_utf8()
                .map_err(|_| FileUriError::InvalidFilePath)?;
            match decoded.as_ref() {
                "." => {}
                ".." => {
                    segments.pop();
                }
                _ => segments.push(decoded),
            }
        }
        Ok(PathBuf::from(format!("/{}", segments.join("/"))))
    }

    pub(crate) fn file_path_to_uri_checked(path: &Path) -> Result<Uri, FileUriError> {
        if !path.has_root() {
            return Err(FileUriError::InvalidFilePath);
        }
        let mut uri = String::from("file://");
        for component in path.components() {
            match component {
                Component::RootDir => {}
                Component::Prefix(_) => return Err(FileUriError::InvalidFilePath),
                other => {
                    let segment = other
                        .as_os_str()
                        .to_str()
                        .ok_or(FileUriError::InvalidFilePath)?;
                    uri.push('/');
                    uri.extend(utf8_percent_encode(segment, PATH_SEGMENT));
                }
            }
        }
        if uri.len() == "file://".len() {
            uri.push('/');
        }
        uri.parse().map_err(|_| FileUriError::InvalidLspUri)
    }
}

pub(crate) fn project_relative_path(root: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    let parts = relative
        .components()
        .filter_map(component_text)
        .collect::<Vec<_>>();
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

/// Produce a stable, valid document-key string for a path that has no shared
/// project-relative root. The URI form is preferred because it preserves
/// Windows drive and UNC identities; the component form remains available for
/// synthetic or non-URI-representable paths.
pub(crate) fn stable_path_identity(path: &Path) -> String {
    let identity = file_path_to_uri(path)
        .map(|uri| uri.as_str().as_bytes().to_vec())
        .unwrap_or_else(|| path_identity_bytes(path));
    encoded_identity(&identity)
}

/// The `~lsp/` key for identity bytes that have no project-relative form.
pub(crate) fn encoded_identity(identity: &[u8]) -> String {
    format!("~lsp/{}", hex::encode(identity))
}

fn path_identity_bytes(path: &Path) -> Vec<u8> {
    let mut identity = Vec::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => {
                append_component(&mut identity, b"prefix", Some(prefix.as_os_str()));
            }
            Component::RootDir => append_component(&mut identity, b"root", None),
            Component::CurDir => append_component(&mut identity, b"current", None),
            Component::ParentDir => append_component(&mut identity, b"parent", None),
            Component::Normal(value) => {
                append_component(&mut identity, b"normal", Some(value));
            }
        }
    }
    identity
}

fn append_component(identity: &mut Vec<u8>, kind: &[u8], value: Option<&std::ffi::OsStr>) {
    identity.extend_from_slice(kind);
    identity.push(0);
    if let Some(value) = value {
        append_os_str(identity, value);
    }
    identity.push(0xff);
}

#[cfg(unix)]
fn append_os_str(identity: &mut Vec<u8>, value: &std::ffi::OsStr) {
    use std::os::unix::ffi::OsStrExt;

    identity.extend_from_slice(value.as_bytes());
}

#[cfg(windows)]
fn append_os_str(identity: &mut Vec<u8>, value: &std::ffi::OsStr) {
    use std::os::windows::ffi::OsStrExt;

    for unit in value.encode_wide() {
        identity.extend_from_slice(&unit.to_le_bytes());
    }
}

#[cfg(not(any(unix, windows)))]
fn append_os_str(identity: &mut Vec<u8>, value: &std::ffi::OsStr) {
    identity.extend_from_slice(value.to_string_lossy().as_bytes());
}

fn component_text(component: Component<'_>) -> Option<String> {
    match component {
        Component::Normal(value) => value.to_str().map(str::to_owned),
        Component::CurDir => Some(".".to_owned()),
        Component::ParentDir => Some("..".to_owned()),
        Component::RootDir | Component::Prefix(_) => None,
    }
}

pub(crate) fn is_recite_path(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "recite")
}

pub(crate) fn is_toml_path(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "toml")
}

#[cfg(test)]
mod tests;

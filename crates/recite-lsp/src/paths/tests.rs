use std::path::Path;

use lsp_types::Uri;

use super::{FileUriError, posix};

const URIS: [&str; 8] = [
    "file:///playground/shop.recite",
    "file:///a/b%20c/d.recite",
    "file:///scenes/%E2%9C%93.recite",
    "file://localhost/scenes/shop.recite",
    "file:///",
    "file:///trailing/",
    "file:///a/./b/../c.recite",
    "FILE:///upper/case.recite",
];

fn uri(text: &str) -> Uri {
    text.parse()
        .unwrap_or_else(|error| panic!("{text}: {error}"))
}

#[cfg(unix)]
#[test]
fn browser_paths_match_url_on_unix() {
    for text in URIS {
        let uri = uri(text);
        assert_eq!(
            posix::uri_to_file_path_checked(&uri),
            super::uri_to_file_path_checked(&uri),
            "{text}"
        );
    }
    // Not `..`: `url` keeps it in a path it converts but resolves it in one it parses, and a
    // browser's paths all come from parsed URIs.
    for path in [
        "/playground/schema.toml",
        "/a/b c/✓.recite",
        "/",
        "/odd/#?{}%",
    ] {
        let path = Path::new(path);
        assert_eq!(
            posix::file_path_to_uri_checked(path).map(|uri| uri.as_str().to_owned()),
            super::file_path_to_uri_checked(path).map(|uri| uri.as_str().to_owned()),
            "{}",
            path.display()
        );
    }
}

#[test]
fn browser_paths_refuse_what_has_no_path() {
    for text in [
        "file://example.org/shop.recite",
        "file://user@localhost/shop.recite",
        "file://localhost:80/shop.recite",
    ] {
        assert_eq!(
            posix::uri_to_file_path_checked(&uri(text)),
            Err(FileUriError::InvalidFilePath),
            "{text}"
        );
    }
    assert_eq!(
        posix::uri_to_file_path_checked(&uri("https://example.org/shop.recite")),
        Err(FileUriError::NotFileUri)
    );
    assert_eq!(
        posix::file_path_to_uri_checked(Path::new("relative/shop.recite")),
        Err(FileUriError::InvalidFilePath)
    );
}

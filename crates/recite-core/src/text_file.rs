//! Reading and replacing text files that may start with a UTF-8 byte order mark.

use std::borrow::Cow;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;
use std::string::FromUtf8Error;

const BYTE_ORDER_MARK: &str = "\u{feff}";

/// Reads a UTF-8 file, leaving out its byte order mark. Pass the text's replacement through
/// [`keep_byte_order_mark`] when writing it back.
pub fn read_text(path: impl AsRef<Path>) -> io::Result<String> {
    // ast-grep-ignore: text-file-read — the one place text files are read
    fs::read_to_string(path).map(without_byte_order_mark)
}

/// Decodes a file's bytes as [`read_text`] would.
pub fn decode_text(bytes: Vec<u8>) -> Result<String, FromUtf8Error> {
    String::from_utf8(bytes).map(without_byte_order_mark)
}

pub(crate) fn without_byte_order_mark(mut text: String) -> String {
    if text.starts_with(BYTE_ORDER_MARK) {
        text.drain(..BYTE_ORDER_MARK.len());
    }
    text
}

/// What to write to replace the file at `target` with `contents`: the same bytes, after a byte
/// order mark if that file has one. Some Windows tools read a file without it as another encoding.
pub fn keep_byte_order_mark<'a>(target: &Path, contents: &'a [u8]) -> io::Result<Cow<'a, [u8]>> {
    // Opening a pipe would wait for its other end.
    match fs::metadata(target) {
        Ok(metadata) if metadata.is_file() => {}
        Ok(_) => return Ok(Cow::Borrowed(contents)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(Cow::Borrowed(contents));
        }
        Err(error) => return Err(error),
    }
    let mut start = Vec::with_capacity(BYTE_ORDER_MARK.len());
    File::open(target)?
        .take(BYTE_ORDER_MARK.len() as u64)
        .read_to_end(&mut start)?;
    Ok(with_mark_of(&start, contents))
}

pub(crate) fn with_mark_of<'a>(original: &[u8], contents: &'a [u8]) -> Cow<'a, [u8]> {
    let mark = BYTE_ORDER_MARK.as_bytes();
    if original.starts_with(mark) && !contents.starts_with(mark) {
        Cow::Owned([mark, contents].concat())
    } else {
        Cow::Borrowed(contents)
    }
}

pub(crate) fn bytes_without_mark(bytes: &[u8]) -> &[u8] {
    bytes.trim_prefix(BYTE_ORDER_MARK.as_bytes())
}

#[cfg(test)]
mod tests;

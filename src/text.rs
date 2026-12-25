//! Turns untrusted bytes (file content, names, messages) into text that is safe to print.

use std::os::unix::ffi::OsStrExt;
use std::path::Path;

#[cfg(test)]
mod tests;

const TAB_WIDTH: usize = 4;
/// Enough for any readable line; keeps minified files from slowing the screen down.
const LINE_LIMIT: usize = 2000;

/// Characters that reorder or hide the text around them.
fn is_deceptive(character: char) -> bool {
    matches!(character, '\u{200b}' | '\u{200e}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

pub fn printable(text: &str) -> String {
    let mut printed = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_control() || is_deceptive(character) {
            printed.extend(character.escape_default());
        } else {
            printed.push(character);
        }
    }
    printed
}

pub fn printable_path(path: &Path) -> String {
    printable(&String::from_utf8_lossy(path.as_os_str().as_bytes()))
}

/// Like `printable`, with tabs as spaces and very long lines cut.
pub fn printable_line(line: &[u8]) -> String {
    let decoded = String::from_utf8_lossy(line);
    let mut characters = decoded.chars();
    let mut shortened: String = characters.by_ref().take(LINE_LIMIT).collect();
    if characters.next().is_some() {
        shortened.push('…');
    }
    printable(&shortened.replace('\t', &" ".repeat(TAB_WIDTH)))
}

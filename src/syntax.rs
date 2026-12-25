//! Finds comments, strings and keywords for colouring. A diff shows only pieces of a file, so
//! this reads line by line instead of parsing whole programs.

use std::ops::Range;
use std::path::Path;

mod languages;
#[cfg(test)]
mod tests;

pub use languages::{Language, language_of};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    Comment,
    Text,
    Number,
    Keyword,
    Type,
    Function,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    /// In bytes, always on character boundaries.
    pub range: Range<usize>,
    pub token: Token,
}

/// Reads the lines of a text one after the other.
pub struct Highlighter {
    language: &'static Language,
    is_in_comment: bool,
}

impl Highlighter {
    pub fn new(language: &'static Language) -> Self {
        Self { language, is_in_comment: false }
    }

    pub fn highlight(&mut self, line: &str) -> Vec<Span> {
        let mut spans = Vec::new();
        let mut position = 0;
        while let Some(character) = line[position..].chars().next() {
            let rest = &line[position..];
            let (length, token) = self.next_token(rest, character);
            if let Some(token) = token {
                spans.push(Span { range: position..position + length, token });
            }
            position += length;
        }
        spans
    }

    /// The length of what starts here, and what it is.
    fn next_token(&mut self, rest: &str, first: char) -> (usize, Option<Token>) {
        if self.is_in_comment {
            return (self.comment_length(rest, 0), Some(Token::Comment));
        }
        if self.language.line_comments.iter().any(|start| rest.starts_with(start)) {
            return (rest.len(), Some(Token::Comment));
        }
        if let Some((start, _)) = self.language.block_comment.filter(|(start, _)| rest.starts_with(start)) {
            self.is_in_comment = true;
            return (self.comment_length(rest, start.len()), Some(Token::Comment));
        }
        if let Some(length) = self.string_length(rest, first) {
            return (length, Some(Token::Text));
        }
        if is_word_character(first) {
            let length = rest.find(|c| !is_word_character(c)).unwrap_or(rest.len());
            return (length, self.word_token(&rest[..length], &rest[length..]));
        }
        (first.len_utf8(), None)
    }

    /// Up to the end of the comment, or the whole rest when it does not end on this line.
    fn comment_length(&mut self, rest: &str, searched_from: usize) -> usize {
        let end = self.language.block_comment.map_or("", |(_, end)| end);
        match rest[searched_from..].find(end) {
            Some(position) => {
                self.is_in_comment = false;
                searched_from + position + end.len()
            }
            None => rest.len(),
        }
    }

    fn string_length(&self, rest: &str, quote: char) -> Option<usize> {
        if !self.language.quotes.contains(quote) {
            return None;
        }
        let mut is_escaped = false;
        let closing = rest.char_indices().skip(1).find(|(_, character)| {
            let is_end = *character == quote && !is_escaped;
            is_escaped = *character == '\\' && !is_escaped;
            is_end
        });
        match closing {
            // Rust also writes lifetimes with a single quote.
            Some((end, _)) if quote == '\'' && self.language.has_lifetimes => {
                let content = &rest[1..end];
                (content.chars().count() == 1 || content.starts_with('\\')).then_some(end + 1)
            }
            Some((end, _)) => Some(end + quote.len_utf8()),
            // An apostrophe is more likely than a string that goes on.
            None if quote == '\'' => None,
            None => Some(rest.len()),
        }
    }

    fn word_token(&self, word: &str, following: &str) -> Option<Token> {
        let first = word.chars().next()?;
        if self.language.keywords.contains(&word) {
            Some(Token::Keyword)
        } else if first.is_ascii_digit() {
            Some(Token::Number)
        } else if following.starts_with('(') {
            Some(Token::Function)
        } else if first.is_uppercase() {
            Some(Token::Type)
        } else {
            None
        }
    }
}

fn is_word_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

fn extension(path: &Path) -> String {
    path.extension().unwrap_or_default().to_string_lossy().to_lowercase()
}

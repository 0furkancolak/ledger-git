//! The commit message being written.

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, Default)]
pub struct MessageEditor {
    text: String,
    /// Byte offset, always on a character boundary.
    cursor: usize,
    suggestion: String,
}

impl MessageEditor {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Replaces everything, for an editor that keeps its own cursor.
    pub fn set_text(&mut self, text: &str) {
        text.clone_into(&mut self.text);
        self.cursor = self.text.len();
    }

    /// Starts from `suggestion` (or nothing), unless the user has written something.
    pub fn suggest(&mut self, suggestion: Option<&str>) {
        if self.text.is_empty() || self.text == self.suggestion {
            self.clear();
            self.paste(suggestion.unwrap_or_default());
            self.suggestion.clone_from(&self.text);
        }
    }

    /// The line the cursor is on, and the text before it on that line.
    pub fn cursor_position(&self) -> (usize, &str) {
        let before = &self.text[..self.cursor];
        (before.matches('\n').count(), &self.text[self.line_start()..self.cursor])
    }

    pub fn insert(&mut self, character: char) {
        self.text.insert(self.cursor, character);
        self.cursor += character.len_utf8();
    }

    /// Terminals paste line breaks as carriage returns. Other control characters are dropped.
    pub fn paste(&mut self, pasted: &str) {
        let normalized = pasted.replace("\r\n", "\n").replace('\r', "\n");
        for character in normalized.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')) {
            self.insert(character);
        }
    }

    pub fn delete_before(&mut self) {
        if let Some(previous) = self.text[..self.cursor].chars().next_back() {
            self.cursor -= previous.len_utf8();
            self.text.remove(self.cursor);
        }
    }

    pub fn delete_after(&mut self) {
        if self.cursor < self.text.len() {
            self.text.remove(self.cursor);
        }
    }

    pub fn move_left(&mut self) {
        let previous = self.text[..self.cursor].chars().next_back();
        self.cursor -= previous.map_or(0, char::len_utf8);
    }

    pub fn move_right(&mut self) {
        let next = self.text[self.cursor..].chars().next();
        self.cursor += next.map_or(0, char::len_utf8);
    }

    pub fn move_to_line_start(&mut self) {
        self.cursor = self.line_start();
    }

    pub fn move_to_line_end(&mut self) {
        self.cursor = self.line_end_from(self.cursor);
    }

    pub fn move_up(&mut self) {
        let start = self.line_start();
        if start > 0 {
            let column = self.column();
            self.cursor = start - 1;
            self.move_to_column(column);
        }
    }

    pub fn move_down(&mut self) {
        let end = self.line_end_from(self.cursor);
        if end < self.text.len() {
            let column = self.column();
            self.cursor = end + 1;
            self.move_to_column(column);
        }
    }

    fn column(&self) -> usize {
        self.text[self.line_start()..self.cursor].chars().count()
    }

    fn move_to_column(&mut self, column: usize) {
        let start = self.line_start();
        let line = &self.text[start..self.line_end_from(start)];
        self.cursor = start + line.chars().take(column).map(char::len_utf8).sum::<usize>();
    }

    fn line_start(&self) -> usize {
        self.text[..self.cursor].rfind('\n').map_or(0, |line_break| line_break + 1)
    }

    fn line_end_from(&self, position: usize) -> usize {
        self.text[position..].find('\n').map_or(self.text.len(), |length| position + length)
    }
}

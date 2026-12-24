//! The application driven by key events, with the screen drawn to memory.

use ledger_git::app::App;
use ledger_git::ui;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::style::Color;

use super::{TestRepository, wait_until};

pub struct Screen {
    pub app: App,
    pub terminal: Terminal<TestBackend>,
}

impl Screen {
    pub fn open(test: &TestRepository) -> Self {
        let terminal = Terminal::new(TestBackend::new(140, 30)).unwrap();
        let mut screen = Self { app: App::new(test.open()), terminal };
        screen.settle();
        screen
    }

    pub fn press(&mut self, code: KeyCode) {
        self.app.handle_event(&Event::Key(KeyEvent::new(code, KeyModifiers::NONE)));
    }

    pub fn press_control(&mut self, character: char) {
        let key = KeyEvent::new(KeyCode::Char(character), KeyModifiers::CONTROL);
        self.app.handle_event(&Event::Key(key));
    }

    pub fn type_text(&mut self, text: &str) {
        text.chars().for_each(|character| self.press(KeyCode::Char(character)));
    }

    /// Runs until no git work is left, then draws.
    pub fn settle(&mut self) {
        wait_until("all git work is done", || {
            self.app.advance();
            !self.app.is_busy()
        });
        self.draw();
    }

    pub fn draw(&mut self) {
        self.terminal.draw(|frame| ui::draw(frame, &mut self.app)).unwrap();
    }

    pub fn text(&self) -> String {
        self.terminal.backend().to_string()
    }

    #[track_caller]
    pub fn assert_shows(&self, expected: &str) {
        assert!(self.text().contains(expected), "{expected:?} is not on the screen:\n{}", self.text());
    }

    #[track_caller]
    pub fn assert_hides(&self, unexpected: &str) {
        assert!(!self.text().contains(unexpected), "{unexpected:?} is on the screen:\n{}", self.text());
    }

    /// The colour of the first cell of `text`, which must be ASCII.
    pub fn color_of(&self, text: &str) -> Color {
        let buffer = self.terminal.backend().buffer();
        let symbols: Vec<&str> = buffer.content().iter().map(|cell| cell.symbol()).collect();
        let is_match = |start: &usize| {
            text.chars().enumerate().all(|(i, c)| symbols.get(start + i) == Some(&c.to_string().as_str()))
        };
        let start = (0..symbols.len()).find(is_match).expect("text is not on the screen");
        buffer.content()[start].fg
    }
}

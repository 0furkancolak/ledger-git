//! The application driven by key events, with the screen drawn to memory.

mod common;

use std::fs;

use common::{TestRepository, is_running, recorded_pid, wait_until};
use ledger_git::app::App;
use ledger_git::ui;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::style::Color;

struct Screen {
    app: App,
    terminal: Terminal<TestBackend>,
}

impl Screen {
    fn open(test: &TestRepository) -> Self {
        let terminal = Terminal::new(TestBackend::new(140, 30)).unwrap();
        let mut screen = Self { app: App::new(test.open()), terminal };
        screen.settle();
        screen
    }

    fn press(&mut self, code: KeyCode) {
        self.app.handle_event(&Event::Key(KeyEvent::new(code, KeyModifiers::NONE)));
    }

    fn press_control(&mut self, character: char) {
        let key = KeyEvent::new(KeyCode::Char(character), KeyModifiers::CONTROL);
        self.app.handle_event(&Event::Key(key));
    }

    fn type_text(&mut self, text: &str) {
        text.chars().for_each(|character| self.press(KeyCode::Char(character)));
    }

    /// Runs until no git work is left, then draws.
    fn settle(&mut self) {
        wait_until("all git work is done", || {
            self.app.advance();
            !self.app.is_busy()
        });
        self.draw();
    }

    fn draw(&mut self) {
        self.terminal.draw(|frame| ui::draw(frame, &mut self.app)).unwrap();
    }

    fn text(&self) -> String {
        self.terminal.backend().to_string()
    }

    #[track_caller]
    fn assert_shows(&self, expected: &str) {
        assert!(self.text().contains(expected), "{expected:?} is not on the screen:\n{}", self.text());
    }

    #[track_caller]
    fn assert_hides(&self, unexpected: &str) {
        assert!(!self.text().contains(unexpected), "{unexpected:?} is on the screen:\n{}", self.text());
    }

    /// The colour of the first cell of `text`, which must be ASCII.
    fn color_of(&self, text: &str) -> Color {
        let buffer = self.terminal.backend().buffer();
        let symbols: Vec<&str> = buffer.content().iter().map(|cell| cell.symbol()).collect();
        let is_match = |start: &usize| {
            text.chars().enumerate().all(|(i, c)| symbols.get(start + i) == Some(&c.to_string().as_str()))
        };
        let start = (0..symbols.len()).find(is_match).expect("text is not on the screen");
        buffer.content()[start].fg
    }
}

#[test]
fn stages_unstages_and_commits_with_keys() {
    let test = TestRepository::with_commit(&[("dosya adı.txt", "old\n")]);
    test.write("dosya adı.txt", "new\n");
    let mut screen = Screen::open(&test);
    screen.assert_shows("[ ] M dosya adı.txt");
    assert_eq!(screen.color_of("-old"), Color::Red);
    assert_eq!(screen.color_of("+new"), Color::Green);

    screen.press(KeyCode::Tab);
    screen.press(KeyCode::Char(' '));
    screen.settle();
    screen.assert_shows("[x] M dosya adı.txt");
    screen.press(KeyCode::Char('u'));
    screen.settle();
    screen.assert_shows("[ ] M dosya adı.txt");
    screen.press(KeyCode::Char('s'));
    screen.settle();

    screen.press(KeyCode::Char('c'));
    screen.type_text("Güncelle qr");
    screen.press(KeyCode::Enter);
    screen.app.handle_event(&Event::Paste("gövde\r\nmetni".into()));
    screen.draw();
    screen.assert_shows("metni");
    screen.press_control('s');
    screen.settle();
    screen.assert_shows("Committed");
    screen.assert_shows("Güncelle qr");
    screen.assert_shows("Uncommitted changes (0)");
    assert_eq!(test.git(["log", "-1", "--format=%B"]).trim(), "Güncelle qr\ngövde\nmetni");
}

#[test]
fn shows_the_files_and_diff_of_an_old_commit() {
    let test = TestRepository::with_commit(&[("one", "first\n"), ("two\nlines", "second\n")]);
    let mut screen = Screen::open(&test);
    screen.assert_shows("No file selected");
    screen.press(KeyCode::Down);
    screen.settle();
    screen.assert_shows("A two\\nlines");
    screen.assert_shows("+first");
    screen.press(KeyCode::Tab);
    screen.press(KeyCode::Down);
    screen.settle();
    screen.assert_shows("+second");

    // Files of a commit can be neither staged nor unstaged.
    screen.press(KeyCode::Char(' '));
    assert!(!screen.app.is_acting());
}

#[test]
fn an_empty_repository_is_shown_without_errors() {
    let mut screen = Screen::open(&TestRepository::empty());
    screen.assert_shows("0 commits");
    screen.assert_shows("Uncommitted changes (0)");
    screen.press(KeyCode::Char('c'));
    screen.draw();
    screen.assert_shows("Nothing is staged");
}

#[test]
fn further_pages_load_when_the_selection_gets_near() {
    let test = TestRepository::empty();
    test.import_commits(450);
    let mut screen = Screen::open(&test);
    screen.assert_shows("200+ commits");
    screen.press(KeyCode::End);
    screen.settle();
    screen.assert_shows("400+ commits");
    screen.press(KeyCode::End);
    screen.settle();
    screen.press(KeyCode::End);
    screen.settle();
    screen.assert_shows("450 commits");
    screen.assert_shows(" Commit 1 ");
}

#[test]
fn a_rejected_commit_keeps_the_message() {
    let test = TestRepository::empty();
    test.install_hook("pre-commit", "echo 'kural ihlali'; exit 1");
    test.write("f", "x\n");
    test.git(["add", "f"]);
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Char('c'));
    screen.type_text("Draft");
    screen.press_control('s');
    screen.settle();
    screen.assert_shows("kural ihlali");
    screen.press(KeyCode::Enter);
    screen.press(KeyCode::Char('c'));
    screen.draw();
    screen.assert_hides("kural ihlali");
    screen.assert_shows("Draft");
}

/// Starts a commit whose hook does not end by itself, and returns the hook's process id.
fn start_endless_commit(test: &TestRepository) -> (Screen, String) {
    test.install_hook("pre-commit", "sleep 300 & echo $! > .git/pid; wait");
    test.write("f", "x\n");
    test.git(["add", "f"]);
    let mut screen = Screen::open(test);
    screen.press(KeyCode::Char('c'));
    screen.type_text("Draft");
    screen.press_control('s');
    wait_until("the hook runs", || {
        screen.app.advance();
        recorded_pid(&test.file(".git/pid")).is_some()
    });
    let pid = recorded_pid(&test.file(".git/pid")).unwrap();
    (screen, pid)
}

#[test]
fn escape_cancels_a_running_commit() {
    let test = TestRepository::empty();
    let (mut screen, pid) = start_endless_commit(&test);
    screen.press(KeyCode::Char('q'));
    assert!(!screen.app.should_quit(), "a running action must not be abandoned by accident");
    screen.press(KeyCode::Esc);
    screen.settle();
    screen.assert_shows("Cancelled");
    screen.assert_shows("[x] A f");
    wait_until("the hook is gone", || !is_running(&pid));
    assert_eq!(test.commit_count(), 0);
}

#[test]
fn closing_the_app_stops_a_running_commit() {
    let test = TestRepository::empty();
    let (screen, pid) = start_endless_commit(&test);
    drop(screen);
    wait_until("the hook is gone", || !is_running(&pid));
    assert!(!test.file(".git/index.lock").exists());
}

#[test]
fn reload_finds_changes_made_elsewhere() {
    let test = TestRepository::with_commit(&[("f", "one\n")]);
    let mut screen = Screen::open(&test);
    test.write("f", "two\n");
    test.git(["commit", "--quiet", "--all", "--message=Elsewhere"]);
    test.write("new", "");
    screen.press(KeyCode::Char('r'));
    screen.settle();
    screen.assert_shows("Elsewhere");
    screen.assert_shows("[ ] ? new");
}

#[test]
fn a_repository_that_disappears_is_an_error_on_screen() {
    let test = TestRepository::with_commit(&[("f", "")]);
    let mut screen = Screen::open(&test);
    fs::remove_dir_all(test.file(".git")).unwrap();
    screen.press(KeyCode::Char('r'));
    screen.settle();
    screen.assert_shows("not a git repository");
}

#[test]
fn moving_quickly_ends_with_the_right_diff() {
    let names: Vec<String> = (0..30).map(|number| format!("file{number:02}")).collect();
    let files: Vec<(&str, &str)> = names.iter().map(|name| (name.as_str(), name.as_str())).collect();
    let test = TestRepository::with_commit(&files);
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Down);
    screen.settle();
    screen.press(KeyCode::Tab);
    for _ in 0..29 {
        screen.press(KeyCode::Down);
        screen.app.advance();
    }
    screen.settle();
    screen.assert_shows("+file29");
}

#[test]
fn any_screen_size_can_be_drawn() {
    let test = TestRepository::with_commit(&[("f", "x\n")]);
    test.write("f", "y\n");
    test.git(["add", "f"]);
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Char('c'));
    screen.type_text("Message");
    for (width, height) in [(0, 0), (1, 1), (2, 2), (5, 4), (20, 6), (300, 100)] {
        screen.terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        screen.draw();
    }
}

#[test]
fn the_end_of_a_long_hook_explanation_is_visible() {
    let test = TestRepository::empty();
    test.install_hook(
        "pre-commit",
        "echo FIRST-LINE; for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14; do printf '%0100d\\n' $i; done; echo REASON-AT-END; exit 1",
    );
    test.write("f", "x\n");
    test.git(["add", "f"]);
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Char('c'));
    screen.type_text("Draft");
    screen.press_control('s');
    screen.settle();
    screen.assert_shows("REASON-AT-END");
    screen.press(KeyCode::Home);
    screen.draw();
    screen.assert_shows("FIRST-LINE");
    screen.press(KeyCode::End);
    screen.draw();
    screen.assert_shows("REASON-AT-END");
    screen.press(KeyCode::Esc);
    screen.draw();
    screen.assert_hides("REASON-AT-END");
}

#[test]
fn escape_during_a_late_hook_reports_the_commit() {
    let test = TestRepository::empty();
    test.install_hook("post-commit", "echo $$ > .git/pid; sleep 300");
    test.write("f", "x\n");
    test.git(["add", "f"]);
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Char('c'));
    screen.type_text("Late");
    screen.press_control('s');
    wait_until("the hook runs", || {
        screen.app.advance();
        recorded_pid(&test.file(".git/pid")).is_some()
    });
    screen.press(KeyCode::Esc);
    screen.settle();
    screen.assert_shows("Committed, but its last hook was stopped");
    screen.assert_hides("Cancelled");
    assert_eq!(screen.app.message.text(), "");
}

#[test]
fn a_cancelled_diff_does_not_look_like_it_is_loading() {
    let test = TestRepository::with_commit(&[("f", "one\n"), (".gitattributes", "f filter=slow\n")]);
    // Another size lets `git status` see the change without running the filter.
    test.write("f", "longer\n");
    let mut screen = Screen::open(&test);
    test.git(["config", "filter.slow.clean", "touch .git/started; sleep 300"]);
    screen.press(KeyCode::Char('r'));
    wait_until("the filter runs", || {
        screen.app.advance();
        test.file(".git/started").exists()
    });
    screen.press(KeyCode::Esc);
    screen.settle();
    screen.assert_shows("Cancelled");
    screen.assert_hides("Loading");
}

#[test]
fn control_s_outside_the_commit_dialog_stages_nothing() {
    let test = TestRepository::with_commit(&[("f", "one\n")]);
    test.write("f", "two\n");
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Tab);
    screen.press_control('s');
    screen.settle();
    screen.assert_shows("[ ] M f");
    assert_eq!(test.git(["diff", "--cached", "--name-only"]), "");
}

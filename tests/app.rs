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

/// Rows of the screen that contain `text`, from top to bottom.
fn rows_with(screen: &Screen, text: &str) -> Vec<usize> {
    let screen_text = screen.text();
    screen_text.lines().enumerate().filter(|(_, line)| line.contains(text)).map(|(row, _)| row).collect()
}

fn staged_names(test: &TestRepository) -> Vec<String> {
    test.git(["diff", "--cached", "--name-only"]).lines().map(str::to_owned).collect()
}

/// A repository whose tracked files are all edited but not staged.
fn repository_with_edited_files(names: &[&str]) -> TestRepository {
    let old: Vec<_> = names.iter().map(|name| (*name, "old\n")).collect();
    let test = TestRepository::with_commit(&old);
    let numbered: String = (0..200).map(|number| format!("row{number:03}\n")).collect();
    names.iter().for_each(|name| test.write(name, &numbered));
    test
}

#[test]
fn reload_keeps_the_selected_file_and_its_scroll_position() {
    let test = repository_with_edited_files(&["a", "b", "c", "d", "e"]);
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Tab);
    (0..3).for_each(|_| screen.press(KeyCode::Down));
    screen.settle();
    screen.press(KeyCode::Tab);
    (0..3).for_each(|_| {
        screen.press(KeyCode::PageDown);
        screen.draw();
    });
    screen.settle();
    let before = screen.text();
    assert!(!before.contains("+row000"));

    screen.press(KeyCode::Char('r'));
    screen.settle();
    assert_eq!(screen.app.files.selected().unwrap().change.path.to_str(), Some("d"));
    assert_eq!(rows_with(&screen, "+row"), (1..28).collect::<Vec<_>>());
    let without_footer = |text: &str| text.lines().take(29).collect::<Vec<_>>().join("\n");
    assert_eq!(without_footer(&screen.text()), without_footer(&before));
}

#[test]
fn reload_keeps_the_selected_commit_when_newer_ones_appear() {
    let test = TestRepository::empty();
    test.import_commits(450);
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::End);
    screen.settle();
    screen.press(KeyCode::End);
    screen.settle();
    let selected = screen.app.history.selected_commit().unwrap().clone();
    let row = rows_with(&screen, &selected.short_id);

    test.git(["commit", "--quiet", "--allow-empty", "--message=Newer"]);
    test.git(["tag", "new-tag", &selected.id]);
    screen.press(KeyCode::Char('r'));
    screen.settle();
    let reloaded = screen.app.history.selected_commit().unwrap();
    assert_eq!(reloaded.id, selected.id);
    assert_eq!(rows_with(&screen, &selected.short_id), row);
    screen.assert_shows("tag: new-tag");
}

#[test]
fn reload_returns_to_the_top_when_the_selected_commit_is_gone() {
    let test = TestRepository::with_commit(&[("f", "one\n")]);
    test.write("f", "two\n");
    test.git(["commit", "--quiet", "--all", "--message=Doomed"]);
    test.write("f", "three\n");
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Down);
    screen.settle();
    test.git(["update-ref", "HEAD", "HEAD~1"]);
    screen.press(KeyCode::Char('r'));
    screen.settle();
    screen.assert_hides("Doomed");
    assert!(screen.app.history.selected_commit().is_none());
    screen.assert_shows("+three");
}

#[test]
fn staging_one_file_after_another_skips_none() {
    let test = repository_with_edited_files(&["a", "b", "c"]);
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Tab);
    for key in [KeyCode::Char(' '), KeyCode::Down, KeyCode::Char(' ')] {
        screen.press(key);
        screen.settle();
    }
    assert_eq!(staged_names(&test), ["a", "b"]);
}

#[test]
fn staging_the_second_of_two_files_keeps_the_first_staged() {
    let test = repository_with_edited_files(&["a", "b"]);
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Tab);
    for key in [KeyCode::Char(' '), KeyCode::Down, KeyCode::Char(' ')] {
        screen.press(key);
        screen.settle();
    }
    assert_eq!(staged_names(&test), ["a", "b"]);
    // The same key on the same file takes the last step back.
    screen.press(KeyCode::Char(' '));
    screen.settle();
    assert_eq!(staged_names(&test), ["a"]);
}

#[test]
fn the_quit_key_is_visible_in_80_columns() {
    let mut screen = Screen::open(&TestRepository::empty());
    screen.terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    screen.draw();
    screen.assert_shows("Esc cancel");
    screen.assert_shows("q quit");
    screen.app.notice = "A long notice that pushes the help aside ".repeat(3);
    screen.draw();
    screen.assert_shows("q quit");
}

/// Starts a merge that stops before its commit because of a conflict, and resolves it.
fn repository_in_a_merge() -> TestRepository {
    let test = TestRepository::with_commit(&[("f", "base\n")]);
    test.git(["checkout", "--quiet", "-b", "side"]);
    test.write("f", "side\n");
    test.git(["commit", "--quiet", "--all", "--message=Side"]);
    test.git(["checkout", "--quiet", "main"]);
    test.write("f", "main\n");
    test.git(["commit", "--quiet", "--all", "--message=Main"]);
    let merge = std::process::Command::new("git").current_dir(test.path()).args(["merge", "side"]).output();
    assert!(!merge.unwrap().status.success());
    test.write("f", "both\n");
    test.git(["add", "f"]);
    test
}

#[test]
fn a_merge_starts_with_the_message_git_prepared() {
    let test = repository_in_a_merge();
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Char('c'));
    screen.draw();
    screen.assert_shows("Merge branch 'side'");
    screen.assert_hides("Conflicts");
    screen.type_text(" (edited)");
    screen.press_control('s');
    screen.settle();
    assert_eq!(test.git(["log", "-1", "--format=%B"]).trim(), "Merge branch 'side' (edited)");
    assert_eq!(test.git(["log", "-1", "--format=%P"]).split_whitespace().count(), 2);
}

#[test]
fn the_prepared_message_does_not_outlive_its_merge() {
    let test = repository_in_a_merge();
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Char('c'));
    screen.press(KeyCode::Esc);
    test.git(["merge", "--abort"]);
    test.write("f", "unrelated\n");
    test.git(["add", "f"]);
    screen.press(KeyCode::Char('r'));
    screen.settle();
    screen.press(KeyCode::Char('c'));
    assert_eq!(screen.app.message.text(), "");
}

#[test]
fn a_detached_head_and_a_single_commit_are_worded_properly() {
    let test = TestRepository::with_commit(&[("f", "")]);
    test.git(["checkout", "--quiet", "--detach"]);
    let screen = Screen::open(&test);
    screen.assert_shows(" (detached) ");
    screen.assert_shows(" 1 commit ");
}

#[test]
fn a_nested_repository_without_commits_is_explained() {
    let test = TestRepository::empty();
    fs::create_dir(test.file("nested")).unwrap();
    test.git(["init", "--quiet", "nested"]);
    test.write("nested/f", "x\n");
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Tab);
    screen.press(KeyCode::Char('s'));
    screen.settle();
    screen.assert_shows("a git repository without commits");
}

#[test]
fn keys_pressed_while_staging_are_not_lost() {
    let test = repository_with_edited_files(&["a", "b", "c", "d"]);
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Tab);
    for _ in 0..3 {
        screen.press(KeyCode::Char(' '));
        screen.app.advance();
        screen.press(KeyCode::Down);
    }
    screen.settle();
    assert_eq!(staged_names(&test), ["a", "b", "c"]);
    assert_eq!(screen.app.files.selected().unwrap().change.path.to_str(), Some("d"));
}

#[test]
fn reloading_does_not_load_more_and_more_commits() {
    let test = TestRepository::empty();
    test.import_commits(1000);
    let mut screen = Screen::open(&test);
    for _ in 0..3 {
        screen.press(KeyCode::Char('r'));
        screen.settle();
        assert_eq!(screen.app.history.commits.len(), 200);
    }
    // New commits alone do not make the list grow either.
    for _ in 0..2 {
        test.git(["commit", "--quiet", "--allow-empty", "--message=Newer"]);
        screen.press(KeyCode::Char('r'));
        screen.settle();
        assert_eq!(screen.app.history.commits.len(), 200);
    }
    screen.assert_shows("200+ commits");
}

#[test]
fn a_selected_commit_pushed_off_the_loaded_page_stays_selected() {
    let test = TestRepository::empty();
    test.import_commits(1000);
    let mut screen = Screen::open(&test);
    (0..149).for_each(|_| screen.press(KeyCode::Down));
    screen.settle();
    let selected = screen.app.history.selected_commit().unwrap().id.clone();
    for number in 0..60 {
        test.git(["commit", "--quiet", "--allow-empty", &format!("--message=Newer {number}")]);
    }
    screen.press(KeyCode::Char('r'));
    screen.settle();
    assert_eq!(screen.app.history.selected_commit().unwrap().id, selected);
    // Loading continues from there without gaps or repetitions.
    screen.press(KeyCode::End);
    screen.settle();
    let mut ids: Vec<_> = screen.app.history.commits.iter().map(|commit| &commit.id).collect();
    let loaded = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(
        (ids.len(), screen.app.history.commits[loaded - 1].subject.as_str()),
        (loaded, &*format!("Commit {}", 1060 - loaded + 1))
    );
}

#[test]
fn an_ignored_second_press_stays_visible() {
    let test = repository_with_edited_files(&["a", "b"]);
    let mut screen = Screen::open(&test);
    screen.press(KeyCode::Tab);
    screen.press(KeyCode::Char(' '));
    screen.press(KeyCode::Char(' '));
    screen.settle();
    assert_eq!(staged_names(&test), ["a"]);
    screen.assert_shows("Key ignored");
    screen.press(KeyCode::Char(' '));
    screen.settle();
    screen.assert_shows("Unstaged");
    screen.assert_hides("Key ignored");
}

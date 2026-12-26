//! The compiled program in the console of the tests, driven by key events.
#![cfg(windows)]

mod common;

use std::fs::File;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, ExitStatus};
use std::sync::{Mutex, MutexGuard, PoisonError};

use common::{TestRepository, is_running, recorded_pid, wait_until};
use windows_sys::Win32::System::Console::{
    AllocConsole, CONSOLE_SCREEN_BUFFER_INFO, COORD, CTRL_BREAK_EVENT, ENABLE_LINE_INPUT,
    GenerateConsoleCtrlEvent, GetConsoleMode, GetConsoleScreenBufferInfo, INPUT_RECORD, INPUT_RECORD_0,
    KEY_EVENT, KEY_EVENT_RECORD, KEY_EVENT_RECORD_0, LEFT_CTRL_PRESSED, RIGHT_ALT_PRESSED,
    ReadConsoleOutputCharacterW, WriteConsoleInputW,
};
use windows_sys::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP;

const PROGRAM: &str = env!("CARGO_BIN_EXE_ledger-git");
const NO_MODIFIER: u32 = 0;
/// Enough for a character that is typed as it is.
const NO_KEY: u16 = 0;
const VK_TAB: u16 = 0x09;
const VK_S: u16 = 0x53;

/// The tests share one console.
static CONSOLE: Mutex<()> = Mutex::new(());

struct Session {
    program: Child,
    keyboard: File,
    _turn: MutexGuard<'static, ()>,
}

impl Session {
    fn start(test: &TestRepository) -> Self {
        let turn = CONSOLE.lock().unwrap_or_else(PoisonError::into_inner);
        // SAFETY: the function takes no arguments. It fails when there is a console already.
        unsafe { AllocConsole() };
        let keyboard = open_console("CONIN$");
        assert!(receives_lines(&keyboard));
        let program = Command::new(PROGRAM)
            .arg(test.path())
            .stdin(keyboard.try_clone().unwrap())
            .stdout(open_console("CONOUT$"))
            // Ctrl+Break is sent to a process group, which must not contain the tests.
            .creation_flags(CREATE_NEW_PROCESS_GROUP)
            .spawn()
            .unwrap();
        Self { program, keyboard, _turn: turn }
    }

    fn type_text(&self, text: &str) {
        text.chars().for_each(|character| self.press(character, NO_KEY, NO_MODIFIER));
    }

    fn press_tab(&self) {
        self.press('\t', VK_TAB, NO_MODIFIER);
    }

    fn press_ctrl_s(&self) {
        self.press('\x13', VK_S, LEFT_CTRL_PRESSED);
    }

    fn press(&self, character: char, key: u16, modifiers: u32) {
        let unicode = character.encode_utf16(&mut [0; 2])[0];
        let event = KEY_EVENT_RECORD {
            bKeyDown: 1,
            wRepeatCount: 1,
            wVirtualKeyCode: key,
            wVirtualScanCode: 0,
            uChar: KEY_EVENT_RECORD_0 { UnicodeChar: unicode },
            dwControlKeyState: modifiers,
        };
        let record = INPUT_RECORD { EventType: KEY_EVENT as u16, Event: INPUT_RECORD_0 { KeyEvent: event } };
        let mut written = 0;
        // SAFETY: the pointers are valid during the call, and the handle belongs to an open file.
        let result = unsafe { WriteConsoleInputW(self.keyboard.as_raw_handle(), &record, 1, &mut written) };
        assert_ne!(result, 0);
    }

    fn wait_for(&self, text: &str) {
        wait_until(&format!("{text:?} is on the screen"), || screen_text().contains(text));
    }

    fn press_ctrl_break(&self) {
        // SAFETY: the function takes no pointers, and the child leads a process group of its own.
        assert_ne!(unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, self.program.id()) }, 0);
    }

    fn wait_for_exit(&mut self) -> ExitStatus {
        let mut status = None;
        wait_until("the program ends", || {
            status = self.program.try_wait().unwrap();
            status.is_some()
        });
        status.unwrap()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // Only matters when a test failed before the program ended.
        let _ = self.program.kill();
        let _ = self.program.wait();
    }
}

fn open_console(name: &str) -> File {
    File::options().read(true).write(true).open(name).unwrap()
}

/// In raw mode, which the screen uses, a program receives single keys instead of lines.
fn receives_lines(keyboard: &File) -> bool {
    let mut mode = 0;
    // SAFETY: the pointer is valid during the call, and the handle belongs to an open file.
    assert_ne!(unsafe { GetConsoleMode(keyboard.as_raw_handle(), &mut mode) }, 0);
    mode & ENABLE_LINE_INPUT != 0
}

fn screen_text() -> String {
    // Opened every time, because the program draws on a second screen of the console.
    let screen = open_console("CONOUT$");
    let mut size = CONSOLE_SCREEN_BUFFER_INFO::default();
    let mut read = 0;
    // SAFETY: the pointers are valid during the calls, and the length is that of the buffer.
    unsafe {
        assert_ne!(GetConsoleScreenBufferInfo(screen.as_raw_handle(), &mut size), 0);
        let mut text = vec![0; size.dwSize.X as usize * size.dwSize.Y as usize];
        let start = COORD { X: 0, Y: 0 };
        let length = text.len() as u32;
        ReadConsoleOutputCharacterW(screen.as_raw_handle(), text.as_mut_ptr(), length, start, &mut read);
        String::from_utf16_lossy(&text[..read as usize])
    }
}

#[test]
fn commits_through_the_console_and_restores_it() {
    let test = TestRepository::empty();
    test.write("new.txt", "content\n");
    test.git(["add", "new.txt"]);
    let mut session = Session::start(&test);
    session.wait_for("new.txt");
    session.type_text("c");
    session.wait_for("Ctrl+S");
    session.type_text("Merhaba ");
    // Typed with AltGr.
    session.press('@', NO_KEY, LEFT_CTRL_PRESSED | RIGHT_ALT_PRESSED);
    session.press_ctrl_s();
    session.wait_for("Committed");
    session.type_text("q");
    assert!(session.wait_for_exit().success());
    assert!(receives_lines(&session.keyboard));
    assert_eq!(test.git(["log", "--format=%s"]).trim(), "Merhaba @");
}

#[test]
fn ctrl_break_stops_git_with_its_hook_and_restores_the_console() {
    let test = TestRepository::empty();
    test.install_hook("pre-commit", "sleep 300 & echo $! > .git/pid; wait");
    test.write("staged.txt", "x\n");
    test.git(["add", "staged.txt"]);
    let mut session = Session::start(&test);
    session.wait_for("staged.txt");
    session.type_text("c");
    session.wait_for("Ctrl+S");
    session.type_text("Message");
    session.press_ctrl_s();
    let pid_file = test.file(".git/pid");
    wait_until("the hook runs", || recorded_pid(&pid_file).is_some());
    session.press_ctrl_break();
    assert!(session.wait_for_exit().success());
    assert!(receives_lines(&session.keyboard));
    let hook = recorded_pid(&pid_file).unwrap();
    wait_until("the hook is gone", || !is_running(&hook));
    assert_eq!(test.commit_count(), 0);
}

/// Git holds the lock of the index while the filter reads the file.
#[test]
fn a_stopped_git_removes_its_lock() {
    let test = TestRepository::with_commit(&[(".gitattributes", "slow.txt filter=slow\n")]);
    let filter = "if test -e .git/index.lock; then touch .git/started; sleep 300; fi; cat";
    test.git(["config", "filter.slow.clean", filter]);
    test.write("slow.txt", "x\n");
    let mut session = Session::start(&test);
    session.wait_for("slow.txt");
    session.press_tab();
    session.type_text("s");
    wait_until("git stages the file", || test.file(".git/started").exists());
    assert!(test.file(".git/index.lock").exists());
    session.press_ctrl_break();
    assert!(session.wait_for_exit().success());
    assert!(!test.file(".git/index.lock").exists());
}

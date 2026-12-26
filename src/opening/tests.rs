use std::fs;

use super::*;

#[test]
fn an_application_opens_its_window() {
    let of = |program: &str| interface_of(Path::new(program));
    assert_eq!(of("/Applications/ledger-git.app/Contents/MacOS/ledger-git"), Interface::Window);
    assert_eq!(of("/Users/ada/My Apps/Renamed.app/Contents/MacOS/ledger-git"), Interface::Window);
    assert_eq!(of("/usr/local/bin/ledger-git"), Interface::Terminal);
    assert_eq!(of("/src/Contents/MacOS/ledger-git"), Interface::Terminal);
    assert_eq!(of("/src/x.app/ledger-git"), Interface::Terminal);
}

#[test]
fn asks_for_a_folder_outside_of_a_repository() {
    let directory = tempfile::tempdir().unwrap();
    let Opening::Choice { problem } = from_directory(directory.path()) else { panic!("no repository") };
    assert_eq!(problem, None);
}

#[test]
fn says_why_a_repository_cannot_be_opened() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join(".git"), "gitdir: missing\n").unwrap();
    let Opening::Choice { problem } = from_directory(directory.path()) else { panic!("broken repository") };
    // The words differ between versions of git, but they must be passed on.
    let explanation = Repository::discover(directory.path()).unwrap_err().to_string();
    assert!(!explanation.is_empty());
    assert_eq!(problem, Some(explanation));
}

#[test]
fn a_typed_folder_may_start_at_home() {
    let home = Some(Path::new("/home/ada"));
    let typed = |text| typed_folder(text, home);
    assert_eq!(typed(" ~/kod/kitap "), Some("/home/ada/kod/kitap".into()));
    assert_eq!(typed("~"), Some("/home/ada".into()));
    if cfg!(windows) {
        assert_eq!(typed(r"~\kod"), Some("/home/ada/kod".into()));
    }
    assert_eq!(typed("~deniz/kod"), Some("~deniz/kod".into()));
    assert_eq!(typed("/srv/my repo"), Some("/srv/my repo".into()));
    assert_eq!(typed("  "), None);
    assert_eq!(typed_folder("~/kod", None), Some("~/kod".into()));
}

use super::*;

fn parse_strings(arguments: &[&str]) -> Result<Invocation, ArgumentError> {
    parse(arguments.iter().map(OsString::from))
}

fn open(path: &str, interface: Interface) -> Result<Invocation, ArgumentError> {
    Ok(Invocation::Open { path: path.into(), interface })
}

#[test]
fn defaults_to_the_current_directory() {
    assert_eq!(parse_strings(&[]), open(".", Interface::Terminal));
}

#[test]
fn accepts_one_path() {
    assert_eq!(parse_strings(&["my repo"]), open("my repo", Interface::Terminal));
    assert_eq!(parse_strings(&["a", "b"]), Err(ArgumentError::TooManyPaths));
}

#[test]
fn recognises_options_and_rejects_unknown_ones() {
    assert_eq!(parse_strings(&["--help"]), Ok(Invocation::ShowHelp));
    assert_eq!(parse_strings(&["-V"]), Ok(Invocation::ShowVersion));
    assert_eq!(parse_strings(&["--push"]), Err(ArgumentError::UnknownOption("--push".into())));
}

#[test]
fn the_window_can_be_asked_for_before_or_after_the_path() {
    assert_eq!(parse_strings(&["--gui"]), open(".", Interface::Window));
    assert_eq!(parse_strings(&["repo", "--gui"]), open("repo", Interface::Window));
}

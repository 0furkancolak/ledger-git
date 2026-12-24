use super::*;

fn parse_strings(arguments: &[&str]) -> Result<Invocation, ArgumentError> {
    parse(arguments.iter().map(OsString::from))
}

#[test]
fn defaults_to_the_current_directory() {
    assert_eq!(parse_strings(&[]), Ok(Invocation::Open(".".into())));
}

#[test]
fn accepts_one_path() {
    assert_eq!(parse_strings(&["my repo"]), Ok(Invocation::Open("my repo".into())));
    assert_eq!(parse_strings(&["a", "b"]), Err(ArgumentError::TooManyPaths));
}

#[test]
fn recognises_options_and_rejects_unknown_ones() {
    assert_eq!(parse_strings(&["--help"]), Ok(Invocation::ShowHelp));
    assert_eq!(parse_strings(&["-V"]), Ok(Invocation::ShowVersion));
    assert_eq!(parse_strings(&["--push"]), Err(ArgumentError::UnknownOption("--push".into())));
}

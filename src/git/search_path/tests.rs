use super::*;

#[test]
fn adds_what_is_missing_behind_what_was_given() {
    let short = Some(OsStr::new("/usr/bin:/bin:/usr/sbin:/sbin"));
    assert_eq!(
        extended(short),
        "/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/usr/local/bin:/opt/local/bin"
    );
    let own_order = Some(OsStr::new("/usr/local/bin:/home/ada/bin"));
    assert_eq!(extended(own_order), "/usr/local/bin:/home/ada/bin:/opt/homebrew/bin:/opt/local/bin");
    assert_eq!(extended(None), "/usr/bin:/bin:/opt/homebrew/bin:/usr/local/bin:/opt/local/bin");
}

#[test]
fn never_looks_for_programs_inside_the_repository() {
    let packages = "/opt/homebrew/bin:/usr/local/bin:/opt/local/bin";
    assert_eq!(extended(Some(OsStr::new(""))), packages);
    assert_eq!(extended(Some(OsStr::new(".:/bin::tools"))), OsString::from(format!("/bin:{packages}")));
}

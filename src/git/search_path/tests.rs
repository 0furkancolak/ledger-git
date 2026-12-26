use super::*;

#[cfg(unix)]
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

#[cfg(unix)]
#[test]
fn never_looks_for_programs_inside_the_repository() {
    let packages = "/opt/homebrew/bin:/usr/local/bin:/opt/local/bin";
    assert_eq!(extended(Some(OsStr::new(""))), packages);
    assert_eq!(extended(Some(OsStr::new(".:/bin::tools"))), OsString::from(format!("/bin:{packages}")));
}

#[cfg(windows)]
#[test]
fn adds_git_for_windows_and_never_looks_inside_the_repository() {
    let given = Some(OsStr::new(r"C:\Windows;.;D:\tools;;bin"));
    assert_eq!(extended(given), r"C:\Windows;D:\tools;C:\Program Files\Git\cmd");
    let own_order = Some(OsStr::new(r"C:\Program Files\Git\cmd;C:\Windows"));
    assert_eq!(extended(own_order), r"C:\Program Files\Git\cmd;C:\Windows");
    assert_eq!(extended(None), r"C:\Windows\System32;C:\Program Files\Git\cmd");
}

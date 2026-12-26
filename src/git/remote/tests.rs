use super::*;

#[test]
fn ssh_is_told_not_to_ask() {
    assert_eq!(without_questions("ssh").as_deref(), Some("ssh -oBatchMode=yes"));
    assert_eq!(
        without_questions("/usr/bin/ssh -i ~/.ssh/key").as_deref(),
        Some("/usr/bin/ssh -oBatchMode=yes -i ~/.ssh/key")
    );
    assert_eq!(
        without_questions("C:/Windows/System32/OpenSSH/ssh.exe").as_deref(),
        Some("C:/Windows/System32/OpenSSH/ssh.exe -oBatchMode=yes")
    );
    assert_eq!(without_questions("plink -batch"), None);
}

#[test]
fn the_distance_is_read() {
    assert_eq!(Distance::parse("+2 -1"), Some(Distance { ahead: 2, behind: 1 }));
    // Git prints this when counting was turned off.
    assert_eq!(Distance::parse("+? -?"), None);
}

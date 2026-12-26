use std::process::Stdio;

use super::*;

#[test]
fn a_process_gets_a_session_without_the_terminal() {
    let mut command = Command::new("sh");
    command.args(["-c", "read line"]).stdin(Stdio::piped());
    let mut group = ProcessGroup::spawn(&mut command).unwrap();
    let pid = Pid::from_child(&group.leader);
    assert_eq!(rustix::process::getsid(Some(pid)).unwrap(), pid);
    assert_eq!(rustix::process::getpgid(Some(pid)).unwrap(), pid);
    group.terminate().unwrap();
}

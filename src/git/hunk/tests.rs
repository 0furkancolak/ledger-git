use super::*;

#[test]
fn paths_are_quoted_byte_by_byte() {
    assert_eq!(quoted(b"a/", Path::new("düz \"ad\"\\\n")), r#""a/d\303\274z \"ad\"\\\012""#);
}

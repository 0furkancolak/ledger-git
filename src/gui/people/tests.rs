use super::*;

#[test]
fn initials_come_from_the_first_and_last_name() {
    let names = [("Deniz Örnek", "DÖ"), ("ada", "A"), ("Ada B. C. Can", "AC"), ("", ""), ("(x) -", "X")];
    for (name, expected) in names {
        assert_eq!(initials(name), expected, "{name}");
    }
}

//! Lossless round-trip invariants for hand-crafted edge cases.

use surge_profile::Profile;

/// Assert `parse(input).to_string() == input` exactly.
fn assert_round_trip(input: &str) {
    let profile = Profile::parse(input).unwrap();
    assert_eq!(profile.to_string(), input, "round-trip mismatch");
}

#[test]
fn empty_input() {
    assert_round_trip("");
}

#[test]
fn only_newline() {
    assert_round_trip("\n");
    assert_round_trip("\n\n\n");
}

#[test]
fn no_trailing_newline() {
    assert_round_trip("[General]\nipv6 = false");
}

#[test]
fn crlf_line_endings() {
    assert_round_trip("[General]\r\nipv6 = false\r\n[Rule]\r\nFINAL, DIRECT\r\n");
}

#[test]
fn mixed_line_endings() {
    assert_round_trip("[General]\nipv6 = false\r\nloglevel = notify\n");
}

#[test]
fn bom_is_preserved() {
    let input = "\u{feff}[General]\nipv6 = false\n";
    let profile = Profile::parse(input).unwrap();
    assert!(profile.bom);
    assert_eq!(profile.to_string(), input);
}

#[test]
fn blank_lines_with_whitespace_preserved() {
    assert_round_trip("[General]\n   \n\t\nipv6 = false\n");
}

#[test]
fn comments_and_directives_preserved() {
    let input = "\
# top comment
; another
// third

#!MANAGED-CONFIG https://x.example/sub

[General]
ipv6 = false # inline
";
    assert_round_trip(input);
}

#[test]
fn duplicate_sections_preserved_in_order() {
    let input = "\
[Rule]
DOMAIN, a.com, DIRECT
[Rule]
DOMAIN, b.com, PROXY
";
    assert_round_trip(input);
    let profile = Profile::parse(input).unwrap();
    // Both [Rule] sections are merged when collecting rules.
    let rules = profile.rules();
    assert_eq!(rules.len(), 2);
    assert_eq!(rules[0].value.as_deref(), Some("a.com"));
    assert_eq!(rules[1].value.as_deref(), Some("b.com"));
}

#[test]
fn preamble_before_first_section() {
    let input = "#!MANAGED-CONFIG https://x\n# note\n\n[General]\nipv6 = false\n";
    let profile = Profile::parse(input).unwrap();
    assert_eq!(profile.preamble.len(), 3); // directive, comment, blank
    assert_round_trip(input);
}

#[test]
fn reparse_is_idempotent_after_serialize() {
    let input = "[General]\ndns-server = 1.1.1.1, 8.8.8.8\n\n[Rule]\nFINAL, DIRECT\n";
    let a = Profile::parse(input).unwrap();
    let b = Profile::parse(&a.to_string()).unwrap();
    assert_eq!(a, b);
}

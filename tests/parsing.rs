//! Structural parsing: line shapes, comment lexing, sections, directives.

use surge_profile::{Directive, Item, Platform, Profile, SectionName};

fn first_general_entry(profile: &Profile, key: &str) -> String {
    profile.general().get(key).unwrap().to_string()
}

#[test]
fn key_value_with_commas_in_value() {
    let p = Profile::parse("[General]\ndns-server = 1.1.1.1, 8.8.8.8\n").unwrap();
    assert_eq!(first_general_entry(&p, "dns-server"), "1.1.1.1, 8.8.8.8");
}

#[test]
fn value_may_contain_equals_and_colon() {
    let p = Profile::parse("[General]\nx = a=b=c:d\n").unwrap();
    assert_eq!(first_general_entry(&p, "x"), "a=b=c:d");
}

#[test]
fn hash_without_preceding_space_is_literal() {
    // The `#` in `pw#1` is not a comment (no whitespace before it).
    let p = Profile::parse("[General]\npassword = pw#1\n").unwrap();
    assert_eq!(first_general_entry(&p, "password"), "pw#1");
}

#[test]
fn hash_with_preceding_space_is_comment() {
    let p = Profile::parse("[General]\nx = y # the comment\n").unwrap();
    assert_eq!(first_general_entry(&p, "x"), "y");
    let entry = p
        .section(&SectionName::General)
        .unwrap()
        .entries()
        .next()
        .unwrap();
    assert_eq!(entry.inline_comment.as_deref(), Some("# the comment"));
}

#[test]
fn double_slash_in_url_is_not_a_comment() {
    let p = Profile::parse("[General]\nurl = http://example.com/path\n").unwrap();
    assert_eq!(first_general_entry(&p, "url"), "http://example.com/path");
}

#[test]
fn double_slash_with_space_is_a_comment() {
    let p = Profile::parse("[General]\nx = y // note\n").unwrap();
    assert_eq!(first_general_entry(&p, "x"), "y");
}

#[test]
fn hash_inside_quotes_is_literal() {
    let p = Profile::parse("[Header Rewrite]\n^http header-replace UA \"x # y\"\n").unwrap();
    let entry = p
        .section(&SectionName::HeaderRewrite)
        .unwrap()
        .entries()
        .next()
        .unwrap();
    assert!(entry.inline_comment.is_none());
    assert!(entry.value.contains("# y"));
}

#[test]
fn semicolon_and_slash_full_line_comments() {
    let p = Profile::parse("; one\n// two\n# three\n").unwrap();
    assert_eq!(p.preamble.len(), 3);
    assert!(p.preamble.iter().all(|i| matches!(i, Item::Comment { .. })));
}

#[test]
fn unknown_section_becomes_other() {
    let p = Profile::parse("[Wholly New Section]\nfoo = bar\n").unwrap();
    assert_eq!(
        p.sections[0].name,
        SectionName::Other("Wholly New Section".to_string())
    );
}

#[test]
fn section_name_round_trips_through_as_str() {
    for name in [
        SectionName::General,
        SectionName::ProxyGroup,
        SectionName::UrlRewrite,
        SectionName::Mitm,
    ] {
        assert_eq!(SectionName::parse(name.as_str()), name);
    }
}

#[test]
fn rule_entry_has_no_key() {
    let p = Profile::parse("[Rule]\nDOMAIN, a.com, DIRECT\n").unwrap();
    let entry = p
        .section(&SectionName::Rule)
        .unwrap()
        .entries()
        .next()
        .unwrap();
    assert!(entry.key.is_none());
    assert_eq!(entry.value, "DOMAIN, a.com, DIRECT");
}

#[test]
fn directive_managed_config() {
    let p = Profile::parse("#!MANAGED-CONFIG https://x interval=10\n").unwrap();
    match &p.preamble[0] {
        Item::Directive {
            directive: Directive::ManagedConfig { params },
            ..
        } => assert_eq!(params, "https://x interval=10"),
        other => panic!("expected managed-config, got {other:?}"),
    }
}

#[test]
fn directive_include_collected() {
    let p = Profile::parse("#!include a.dconf, b.dconf\n").unwrap();
    assert_eq!(
        p.includes(),
        vec!["a.dconf".to_string(), "b.dconf".to_string()]
    );
}

#[test]
fn directive_platform_only() {
    let p = Profile::parse("#!IOS-ONLY\n").unwrap();
    match &p.preamble[0] {
        Item::Directive {
            directive: Directive::PlatformOnly(platform),
            ..
        } => assert_eq!(*platform, Platform::Ios),
        other => panic!("expected platform-only, got {other:?}"),
    }
}

#[test]
fn directive_meta_header() {
    let p = Profile::parse("#!name=My Module\n").unwrap();
    match &p.preamble[0] {
        Item::Directive {
            directive: Directive::Meta { key, value },
            ..
        } => {
            assert_eq!(key, "name");
            assert_eq!(value, "My Module");
        }
        other => panic!("expected meta, got {other:?}"),
    }
}

#[test]
fn directive_requirement_parsed() {
    let p = Profile::parse("#!REQUIREMENT SYSTEM == 'iOS'\n").unwrap();
    let dir = p.directives().next().unwrap();
    matches!(dir, Directive::Requirement(_));
}

#[test]
fn bad_section_header_is_error_strict_but_warning_lenient() {
    let input = "[General\nx = y\n";
    assert!(Profile::parse(input).is_err());
    let (profile, warnings) = Profile::parse_lenient(input);
    assert_eq!(warnings.len(), 1);
    assert_eq!(profile.to_string(), input); // still lossless
}

#[test]
fn bad_requirement_is_error_strict_but_warning_lenient() {
    let input = "#!REQUIREMENT SYSTEM ==\n";
    assert!(Profile::parse(input).is_err());
    let (profile, warnings) = Profile::parse_lenient(input);
    assert_eq!(warnings.len(), 1);
    assert_eq!(profile.to_string(), input);
}

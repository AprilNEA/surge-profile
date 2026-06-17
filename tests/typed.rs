//! Typed views and the rich conversion surface (`From`/`Into`/`TryFrom`/…).

use surge_profile::{
    Entry, FromEntryError, GroupKind, Item, Profile, ProxyDecl, ProxyGroup, ProxyKind, Rule,
    RuleKind, Section, SectionName,
};

const SAMPLE: &str = "\
[General]
loglevel = notify
dns-server = 1.1.1.1, 8.8.8.8

[Proxy]
HK = ss, hk.example.com, 8388, encrypt-method=aes-256-gcm, password=secret
Direct = direct

[Proxy Group]
Auto = url-test, HK, Direct, url=http://example.com, interval=300

[Rule]
DOMAIN-SUFFIX, google.com, Auto, no-resolve
GEOIP, CN, DIRECT
FINAL, Auto
";

#[test]
fn rules_view() {
    let p = Profile::parse(SAMPLE).unwrap();
    let rules = p.rules();
    assert_eq!(rules.len(), 3);

    assert_eq!(rules[0].kind, RuleKind::DomainSuffix);
    assert_eq!(rules[0].value.as_deref(), Some("google.com"));
    assert_eq!(rules[0].policy, "Auto");
    assert!(rules[0].no_resolve());

    assert_eq!(rules[1].kind, RuleKind::GeoIp);

    assert_eq!(rules[2].kind, RuleKind::Final);
    assert_eq!(rules[2].value, None);
    assert_eq!(rules[2].policy, "Auto");
}

#[test]
fn unknown_rule_kind_preserved() {
    let rule = Rule::parse("BRAND-NEW-RULE, x, PROXY");
    assert_eq!(rule.kind, RuleKind::Other("BRAND-NEW-RULE".to_string()));
    assert_eq!(rule.kind.as_str(), "BRAND-NEW-RULE");
}

#[test]
fn other_variant_renders_inner_string() {
    // Regression guard: both `as_str` (borrowed) and `Display` (strum) must
    // return the *inner* token for the `Other` fallback, not "Other".
    let unknown = RuleKind::Other("X-NEW".to_string());
    assert_eq!(unknown.as_str(), "X-NEW");
    assert_eq!(unknown.to_string(), "X-NEW");
    // Known variants still render their canonical token.
    assert_eq!(RuleKind::DomainSuffix.as_str(), "DOMAIN-SUFFIX");
    assert_eq!(RuleKind::DomainSuffix.to_string(), "DOMAIN-SUFFIX");
    assert_eq!(ProxyKind::Other("brook".into()).as_str(), "brook");
    assert_eq!(GroupKind::Other("relay".into()).to_string(), "relay");
    assert_eq!(SectionName::Other("Panel".into()).as_str(), "Panel");
    // An unknown rule round-trips through the typed layer with its name intact.
    assert_eq!(Rule::parse("X-NEW, a, PROXY").to_line(), "X-NEW, a, PROXY");
}

#[test]
fn logical_rule_keeps_parenthesized_group() {
    let rule = Rule::parse("AND, ((DOMAIN, a.com), (DEST-PORT, 80)), PROXY");
    assert_eq!(rule.kind, RuleKind::And);
    assert_eq!(
        rule.value.as_deref(),
        Some("((DOMAIN, a.com), (DEST-PORT, 80))")
    );
    assert_eq!(rule.policy, "PROXY");
}

#[test]
fn proxies_view() {
    let p = Profile::parse(SAMPLE).unwrap();
    let proxies = p.proxies();
    assert_eq!(proxies.len(), 2);

    let hk = &proxies[0];
    assert_eq!(hk.name, "HK");
    assert_eq!(hk.kind, ProxyKind::Shadowsocks);
    assert_eq!(hk.server(), Some("hk.example.com"));
    assert_eq!(hk.port(), Some("8388"));
    assert_eq!(hk.get("password"), Some("secret"));
    assert_eq!(hk.get("ENCRYPT-METHOD"), Some("aes-256-gcm")); // case-insensitive

    let direct = &proxies[1];
    assert_eq!(direct.kind, ProxyKind::Direct);
    assert_eq!(direct.server(), None); // direct has no host/port
}

#[test]
fn proxy_groups_view() {
    let p = Profile::parse(SAMPLE).unwrap();
    let groups = p.proxy_groups();
    assert_eq!(groups.len(), 1);
    let auto = &groups[0];
    assert_eq!(auto.name, "Auto");
    assert_eq!(auto.kind, GroupKind::UrlTest);
    assert_eq!(auto.proxies, vec!["HK", "Direct"]);
    assert_eq!(auto.get("interval"), Some("300"));
}

#[test]
fn proxy_group_builder_and_conversions() {
    let group = ProxyGroup::new("Auto", GroupKind::UrlTest)
        .with_proxy("HK")
        .with_proxy("US")
        .with_param("url", "http://example.com")
        .with_param("interval", "300");
    assert_eq!(
        group.to_string(),
        "Auto = url-test, HK, US, url=http://example.com, interval=300"
    );

    let entry: Entry = group.into();
    assert_eq!(entry.key.as_deref(), Some("Auto"));

    let back = ProxyGroup::try_from(&entry).unwrap();
    assert_eq!(back.kind, GroupKind::UrlTest);
    assert_eq!(back.proxies, vec!["HK", "US"]);
    assert_eq!(back.get("url"), Some("http://example.com"));

    assert_eq!(
        ProxyGroup::try_from(&Entry::value_only("select, A, B")),
        Err(FromEntryError::MissingName)
    );
}

#[test]
fn general_view() {
    let p = Profile::parse(SAMPLE).unwrap();
    let general = p.general();
    assert_eq!(general.len(), 2);
    assert_eq!(general.get("loglevel"), Some("notify"));
    assert_eq!(general.get("LOGLEVEL"), Some("notify")); // case-insensitive
    assert!(general.contains_key("dns-server"));
    let keys: Vec<&str> = general.keys().collect();
    assert_eq!(keys, vec!["loglevel", "dns-server"]);
}

#[test]
fn kind_conversions_and_partial_eq() {
    assert_eq!(RuleKind::from("DOMAIN"), RuleKind::Domain);
    assert_eq!(
        "domain-suffix".parse::<RuleKind>().unwrap(),
        RuleKind::DomainSuffix
    );
    assert!(RuleKind::GeoIp == "GEOIP");
    assert_eq!(ProxyKind::from("ss"), ProxyKind::Shadowsocks);
    assert!(ProxyKind::Trojan == "trojan");
    assert_eq!(GroupKind::from("url-test"), GroupKind::UrlTest);
    assert!(GroupKind::Select == "select");
    assert_eq!(SectionName::from("Rule"), SectionName::Rule);
    assert!(SectionName::Mitm == "MITM");
}

#[test]
fn rule_from_str_and_display() {
    let rule: Rule = "DOMAIN-SUFFIX, x.com, PROXY, no-resolve".parse().unwrap();
    assert_eq!(rule.to_string(), "DOMAIN-SUFFIX, x.com, PROXY, no-resolve");
    let built = Rule::new("DOMAIN", "y.com", "DIRECT").with_option("no-resolve");
    assert_eq!(built.to_string(), "DOMAIN, y.com, DIRECT, no-resolve");
    assert_eq!(Rule::final_rule("PROXY").to_string(), "FINAL, PROXY");
}

#[test]
fn typed_to_entry_conversions() {
    let entry: Entry = Rule::final_rule("DIRECT").into();
    assert_eq!(entry.key, None);
    assert_eq!(entry.raw, "FINAL, DIRECT");

    let proxy = ProxyDecl::new("X", ProxyKind::Shadowsocks)
        .with_positional("host")
        .with_positional("8388")
        .with_param("password", "pw");
    let entry: Entry = proxy.into();
    assert_eq!(entry.key.as_deref(), Some("X"));
    assert_eq!(entry.raw, "X = ss, host, 8388, password=pw");
}

#[test]
fn entry_to_typed_conversions() {
    let entry = Entry::key_value("X", "ss, host, 8388");
    let proxy = ProxyDecl::try_from(&entry).unwrap();
    assert_eq!(proxy.name, "X");
    assert_eq!(proxy.server(), Some("host"));

    let keyless = Entry::value_only("ss, host, 8388");
    assert_eq!(
        ProxyDecl::try_from(&keyless),
        Err(FromEntryError::MissingName)
    );

    let rule_entry = Entry::value_only("DOMAIN, a.com, PROXY");
    let rule = Rule::from(&rule_entry);
    assert_eq!(rule.kind, RuleKind::Domain);
}

#[test]
fn build_profile_programmatically() {
    let mut p = Profile::new();
    p.set_general("loglevel", "notify")
        .push_proxy(ProxyDecl::new("Direct", ProxyKind::Direct))
        .push_rule(Rule::new("DOMAIN-SUFFIX", "google.com", "Direct"))
        .push_rule(Rule::final_rule("Direct"));

    let text = p.to_string();
    assert!(text.contains("[General]\nloglevel = notify"));
    assert!(text.contains("[Proxy]\nDirect = direct"));
    assert!(text.contains("[Rule]\nDOMAIN-SUFFIX, google.com, Direct\nFINAL, Direct"));

    // Re-parsing recovers the same typed data.
    let reparsed = Profile::parse(&text).unwrap();
    assert_eq!(reparsed.rules().len(), 2);
    assert_eq!(reparsed.general().get("loglevel"), Some("notify"));
}

#[test]
fn set_general_replaces_existing() {
    let mut p = Profile::parse("[General]\nloglevel = notify\n").unwrap();
    p.set_general("loglevel", "warning");
    assert_eq!(p.general().get("loglevel"), Some("warning"));
    assert_eq!(p.general().len(), 1);
}

#[test]
fn build_from_iterator_of_sections() {
    let profile: Profile = [
        Section::with(
            SectionName::General,
            [Item::from(Entry::key_value("ipv6", "false"))],
        ),
        Section::with(SectionName::Rule, [Item::from(Rule::final_rule("DIRECT"))]),
    ]
    .into_iter()
    .collect();

    assert_eq!(profile.sections.len(), 2);
    assert_eq!(profile.general().get("ipv6"), Some("false"));
    assert_eq!(profile.rules()[0].policy, "DIRECT");
}

#[test]
fn index_and_iteration() {
    let p = Profile::parse(SAMPLE).unwrap();
    assert_eq!(p[&SectionName::General].name, SectionName::General);
    let names: Vec<&SectionName> = p.iter().map(|s| &s.name).collect();
    assert_eq!(
        names,
        vec![
            &SectionName::General,
            &SectionName::Proxy,
            &SectionName::ProxyGroup,
            &SectionName::Rule,
        ]
    );
    // &Section iterates over items.
    let rule_section = p.section(&SectionName::Rule).unwrap();
    assert_eq!(rule_section.into_iter().count(), 3);
}

#[test]
fn profile_from_str() {
    let p: Profile = SAMPLE.parse().unwrap();
    assert_eq!(p.rules().len(), 3);
}

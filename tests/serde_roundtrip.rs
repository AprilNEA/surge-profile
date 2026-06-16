//! The public data model survives a serde JSON round-trip (feature-gated).

#![cfg(feature = "serde")]

use surge_profile::{Profile, Requirement};

const SAMPLE: &str = "\
#!MANAGED-CONFIG https://x

[General]
loglevel = notify
dns-server = 1.1.1.1, 8.8.8.8 # dns

[Proxy]
HK = ss, hk.example.com, 8388, password=secret

[Rule]
DOMAIN-SUFFIX, google.com, HK, no-resolve
FINAL, DIRECT
";

#[test]
fn profile_json_round_trip() {
    let profile = Profile::parse(SAMPLE).unwrap();
    let json = serde_json::to_string_pretty(&profile).unwrap();
    let back: Profile = serde_json::from_str(&json).unwrap();
    assert_eq!(profile, back);
    // And the deserialized profile still renders identically.
    assert_eq!(back.to_string(), SAMPLE);
}

#[test]
fn requirement_json_round_trip() {
    let req = Requirement::parse("SYSTEM == 'iOS' AND CORE_VERSION >= 1500").unwrap();
    let json = serde_json::to_string(&req).unwrap();
    let back: Requirement = serde_json::from_str(&json).unwrap();
    assert_eq!(req, back);
}

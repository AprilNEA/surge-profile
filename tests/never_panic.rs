//! The iron law: `Profile::parse_lenient` must never panic, and round-trip
//! must hold, for *any* input. A cheap stand-in for fuzzing.

use surge_profile::Profile;

const ADVERSARIAL: &[&str] = &[
    "",
    "\0",
    "[",
    "[]",
    "[General",
    "]",
    "=",
    "= = =",
    ",,,,,,",
    "#",
    "#!",
    "#!REQUIREMENT",
    "#!REQUIREMENT (((",
    "#!include",
    "#!MANAGED-CONFIG",
    "key =",
    "= value",
    "\"unbalanced",
    "((((((((((",
    "a = b = c = d, e, f # g // h ; i",
    "[a]\n[b]\n[c]\n",
    "\r\n\r\n",
    "\u{feff}",
    "🦀 = 🦀, 🦀",
    "[Rule]\nAND, ((, PROXY\n",
    "DOMAIN, , , , ,",
];

#[test]
fn lenient_never_panics_and_round_trips() {
    for input in ADVERSARIAL {
        let (profile, _warnings) = Profile::parse_lenient(input);
        assert_eq!(
            &profile.to_string(),
            input,
            "round-trip failed for {input:?}"
        );
        // Building typed views must also never panic.
        let _ = profile.rules();
        let _ = profile.proxies();
        let _ = profile.proxy_groups();
        let _ = profile.general();
    }
}

#[test]
fn pathological_lengths() {
    let long_value = "x".repeat(100_000);
    let input = format!("[General]\nkey = {long_value}\n");
    let (profile, _) = Profile::parse_lenient(&input);
    assert_eq!(profile.to_string(), input);

    let many_commas = ",".repeat(10_000);
    let input = format!("[Rule]\nDOMAIN{many_commas}\n");
    let (profile, _) = Profile::parse_lenient(&input);
    assert_eq!(profile.to_string(), input);
}

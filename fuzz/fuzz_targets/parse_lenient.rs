#![no_main]

//! Fuzz target enforcing the iron law: lenient parsing never panics, and the
//! document model always round-trips back to the exact input.
//!
//! Run with: `cargo +nightly fuzz run parse_lenient`

use libfuzzer_sys::fuzz_target;
use surge_profile::Profile;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let (profile, _warnings) = Profile::parse_lenient(text);

        // Round-trip must be byte-for-byte lossless.
        assert_eq!(profile.to_string(), text);

        // Building typed views must also never panic.
        let _ = profile.rules();
        let _ = profile.proxies();
        let _ = profile.proxy_groups();
        let _ = profile.general();
        let _ = profile.includes();
    }
});

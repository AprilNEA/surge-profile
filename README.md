# surge-profile

[![crates.io](https://img.shields.io/crates/v/surge-profile.svg)](https://crates.io/crates/surge-profile)
[![docs.rs](https://img.shields.io/docsrs/surge-profile)](https://docs.rs/surge-profile)
[![CI](https://github.com/AprilNEA/surge-profile/actions/workflows/ci.yml/badge.svg)](https://github.com/AprilNEA/surge-profile/actions/workflows/ci.yml)
![license](https://img.shields.io/crates/l/surge-profile.svg)
![unsafe forbidden](https://img.shields.io/badge/unsafe-forbidden-success.svg)

A **lossless** parser and serializer for the [Surge](https://manual.nssurge.com/)
proxy **profile** (configuration) format, written in safe, lean Rust.

The Surge format has no formal specification: it is `INI`-like, but every section
has its own per-line grammar and real-world configurations are wildly varied.
`surge-profile` therefore follows [Postel's law](https://en.wikipedia.org/wiki/Robustness_principle)
— *be liberal in what you accept* — and is built around **two layers**.

## Quickstart

```toml
[dependencies]
surge-profile = "0.1"
```

```rust
use surge_profile::Profile;

let src = "\
[General]
dns-server = 223.5.5.5, 119.29.29.29 # AliDNS

[Rule]
DOMAIN-SUFFIX, google.com, PROXY, no-resolve
FINAL, DIRECT
";

let profile = Profile::parse(src).unwrap();

// Layer 1 is byte-for-byte lossless:
assert_eq!(profile.to_string(), src);

// Layer 2 gives typed views built on demand:
assert_eq!(profile.general().get("dns-server"), Some("223.5.5.5, 119.29.29.29"));

let rules = profile.rules();
assert_eq!(rules[0].kind, surge_profile::RuleKind::DomainSuffix);
assert_eq!(rules[0].value.as_deref(), Some("google.com"));
assert!(rules[0].no_resolve());
```

## The two-layer model

Modelled after `toml` / `toml_edit`:

1. **The document model** — [`Profile`], [`Section`], [`Item`], [`Entry`],
   [`Directive`]. Produced directly by [`Profile::parse`]. It preserves section
   and line ordering, blank lines, comments, line terminators (LF/CRLF) and a
   UTF-8 BOM, so an unmodified document round-trips exactly.

2. **Typed views** — [`Rule`], [`ProxyDecl`], [`ProxyGroup`], [`GeneralView`].
   Built on demand from layer 1. Every enum that may grow as Surge evolves
   ([`SectionName`], [`RuleKind`], [`ProxyKind`], [`GroupKind`]) is
   `#[non_exhaustive]` with an `Other` fallback, so an unknown kind is preserved
   rather than dropped — and modelling it later is never a breaking change.

## Editing & building

```rust
use surge_profile::{Profile, ProxyDecl, ProxyKind, Rule};

let mut profile = Profile::new();
profile
    .set_general("loglevel", "notify")
    .push_proxy(ProxyDecl::new("HK", ProxyKind::Shadowsocks)
        .with_positional("hk.example.com")
        .with_positional("8388")
        .with_param("password", "secret"))
    .push_rule(Rule::new("DOMAIN-SUFFIX", "google.com", "HK"))
    .push_rule(Rule::final_rule("DIRECT"));

print!("{profile}");
```

A rich conversion surface is provided throughout: `FromStr` (`let p: Profile =
s.parse()?`), `From<&str>`/`From<String>` for the kind enums, `From<Rule>`/
`From<ProxyDecl>`/`From<ProxyGroup>` for [`Entry`], `TryFrom<&Entry>` for the
typed declarations, `IntoIterator`/`Index`/`FromIterator`/`Extend` on [`Profile`]
and [`Section`], and `Display`/`AsRef<str>`/`PartialEq<&str>` on the kind enums.

## `#!REQUIREMENT` expressions

The conditional `#!REQUIREMENT` mini-language is parsed into an AST and can be
evaluated against an environment:

```rust
use surge_profile::requirement::{Env, Requirement};

let req = Requirement::parse("SYSTEM == 'iOS' AND SYSTEM_VERSION >= 14.0").unwrap();
let env = Env::new().system("iOS").system_version("15.2");
assert!(req.evaluate(&env));
```

## I/O is never performed

`#!include` and `#!MANAGED-CONFIG` are parsed into [`Directive`] nodes and
recorded ([`Profile::includes`] collects them) — fetching and merging them is
left to you. A library that parses text should not touch the filesystem or
network.

## Feature flags

| feature | default | effect |
| ------- | ------- | ------ |
| `serde` | no | derive `Serialize`/`Deserialize` for the public data model |

The only required dependency is [`strum`](https://crates.io/crates/strum), used to
derive the token ⇄ variant mapping for the kind enums from a single source of
truth. Enabling `serde` additionally pulls in `serde`.

## Robustness

- `#![forbid(unsafe_code)]` — there is no `unsafe` in this crate.
- `Profile::parse_lenient` never fails and never panics on any input; the
  iron law is exercised by the `never_panic` test suite and `cargo fuzz`.
- The `tests/corpus/` directory holds real-world-shaped configurations; for a
  format without a spec, the corpus *is* the spec.

## MSRV

Rust **1.74**.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

[`Profile`]: https://docs.rs/surge-profile/latest/surge_profile/struct.Profile.html
[`Section`]: https://docs.rs/surge-profile/latest/surge_profile/struct.Section.html
[`Item`]: https://docs.rs/surge-profile/latest/surge_profile/enum.Item.html
[`Entry`]: https://docs.rs/surge-profile/latest/surge_profile/struct.Entry.html
[`Directive`]: https://docs.rs/surge-profile/latest/surge_profile/enum.Directive.html
[`Profile::parse`]: https://docs.rs/surge-profile/latest/surge_profile/struct.Profile.html#method.parse
[`Profile::new`]: https://docs.rs/surge-profile/latest/surge_profile/struct.Profile.html#method.new
[`Profile::includes`]: https://docs.rs/surge-profile/latest/surge_profile/struct.Profile.html#method.includes
[`Rule`]: https://docs.rs/surge-profile/latest/surge_profile/struct.Rule.html
[`ProxyDecl`]: https://docs.rs/surge-profile/latest/surge_profile/struct.ProxyDecl.html
[`ProxyGroup`]: https://docs.rs/surge-profile/latest/surge_profile/struct.ProxyGroup.html
[`GeneralView`]: https://docs.rs/surge-profile/latest/surge_profile/struct.GeneralView.html
[`SectionName`]: https://docs.rs/surge-profile/latest/surge_profile/enum.SectionName.html
[`RuleKind`]: https://docs.rs/surge-profile/latest/surge_profile/enum.RuleKind.html
[`ProxyKind`]: https://docs.rs/surge-profile/latest/surge_profile/enum.ProxyKind.html
[`GroupKind`]: https://docs.rs/surge-profile/latest/surge_profile/enum.GroupKind.html

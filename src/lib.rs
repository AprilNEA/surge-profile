#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![cfg_attr(docsrs, feature(doc_cfg))]

//! `surge-profile` — a lossless parser and serializer for the
//! [Surge](https://manual.nssurge.com/) proxy **profile** (configuration) format.
//!
//! The Surge profile format has no formal specification: it is `INI`-like, but
//! every section has its own per-line grammar, and third-party configurations
//! in the wild are wildly varied. This crate therefore follows
//! [Postel's law](https://en.wikipedia.org/wiki/Robustness_principle) — *be
//! liberal in what you accept* — and is built around **two layers**:
//!
//! 1. **A faithful document model** ([`Profile`]) produced directly by
//!    [`Profile::parse`]. It preserves section/line ordering, blank lines,
//!    comments and the original text, so that an unmodified document round-trips
//!    byte-for-byte:
//!
//!    ```
//!    use surge_profile::Profile;
//!    let src = "[General]\ndns-server = 223.5.5.5 # ali\n\n[Rule]\nFINAL, DIRECT\n";
//!    let profile = Profile::parse(src).unwrap();
//!    assert_eq!(profile.to_string(), src);
//!    ```
//!
//! 2. **Typed views** built on demand from the document layer
//!    ([`Rule`], [`ProxyDecl`], [`ProxyGroup`], [`GeneralView`]). Every enum that
//!    may grow as Surge evolves is `#[non_exhaustive]` and carries an `Other`
//!    fallback, so unknown rule/proxy/section kinds are preserved rather than
//!    dropped — and adding support for them later is never a breaking change.
//!
//!    ```
//!    use surge_profile::{Profile, RuleKind};
//!    let profile = Profile::parse("[Rule]\nDOMAIN-SUFFIX, google.com, PROXY, no-resolve\n").unwrap();
//!    let rules = profile.rules();
//!    assert_eq!(rules[0].kind, RuleKind::DomainSuffix);
//!    assert_eq!(rules[0].value.as_deref(), Some("google.com"));
//!    assert_eq!(rules[0].policy, "PROXY");
//!    assert!(rules[0].options.iter().any(|o| o == "no-resolve"));
//!    ```
//!
//! The library never performs I/O: `#!include` and `#!MANAGED-CONFIG` directives
//! are parsed into [`Directive`] nodes and recorded, but fetching/merging them is
//! left to the caller.
//!
//! See the module-level docs of [`requirement`] for the `#!REQUIREMENT`
//! expression language (parsing + evaluation).

#[macro_use]
mod macros;

mod document;
mod error;
mod lexer;
mod parse;
mod render;

pub mod requirement;
pub mod typed;

pub use document::{Directive, Entry, Eol, Item, Platform, Profile, Section, SectionName};
pub use error::{ParseError, Span, Warning};
pub use requirement::{CompareOp, Env, Expr, Operand, Requirement, RequirementError, StringOp};
pub use typed::{
    FromEntryError, GeneralView, GroupKind, ProxyDecl, ProxyGroup, ProxyKind, Rule, RuleKind,
};

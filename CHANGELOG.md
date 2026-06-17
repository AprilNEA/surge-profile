# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
While the version is `0.x`, the public API may change between minor releases.

## [Unreleased]

## [0.2.0]

### Changed

- The token ⇄ variant mapping for the kind enums (`RuleKind`, `ProxyKind`,
  `GroupKind`, `SectionName`) is now derived with [`strum`](https://crates.io/crates/strum)
  from a single `#[strum(serialize = "...")]` table, replacing the internal
  `str_enum!` macro. `strum` is now a (small) required dependency.
- **Breaking:** `<KindEnum as FromStr>::Err` changed from `core::convert::Infallible`
  to `strum::ParseError` for `RuleKind`/`ProxyKind`/`GroupKind`/`SectionName`.
  The inherent `parse`/`as_str`, `From<&str>`/`From<String>`, `Display`,
  `AsRef<str>` and `PartialEq<&str>` surfaces are unchanged.

[0.2.0]: https://github.com/AprilNEA/surge-profile/releases/tag/v0.2.0

## [0.1.0]

Initial release.

### Added

- **Document model (layer 1):** `Profile`, `Section`, `Item`, `Entry`,
  `Directive`, `SectionName`, `Eol`, with byte-for-byte lossless round-trip
  via `Display` (preserves ordering, comments, blank lines, LF/CRLF, BOM, and
  trailing-newline presence).
- **Parsing:** `Profile::parse` (strict, almost infallible) and
  `Profile::parse_lenient` (never fails; reports `Warning`s). Correct handling
  of the whitespace-before-delimiter inline-comment rule, quoted values, and the
  key-vs-keyless line distinction.
- **Typed views (layer 2):** `Rule`/`RuleKind`, `ProxyDecl`/`ProxyKind`,
  `ProxyGroup`/`GroupKind`, `GeneralView`. All kind enums are `#[non_exhaustive]`
  with an `Other` fallback.
- **`#!REQUIREMENT` engine:** `Requirement`, `Expr`, `Env`, with a recursive
  descent parser and an evaluator (version-aware comparisons, string operators,
  glob `LIKE`/`MATCHES`).
- **Editing/building:** `Profile::new`, `get_or_create_section`, `push_rule`,
  `push_proxy`, `push_proxy_group`, `set_general`, plus builder methods on the
  typed declarations.
- **Conversion surface:** `FromStr` for `Profile`/`Requirement`/`Rule`/kinds;
  `From<&str>`/`From<String>` for kinds and `SectionName`; `From`/`TryFrom`
  between `Entry` and typed declarations; `IntoIterator`, `Index<&SectionName>`,
  `FromIterator<Section>`, `Extend` on `Profile`/`Section`;
  `Display`/`AsRef<str>`/`PartialEq<&str>` on kind enums.
- **Optional `serde` feature** deriving `Serialize`/`Deserialize` for the model.
- Documentation (`#![deny(missing_docs)]`), a real-world corpus, round-trip,
  parsing, requirement, typed, and never-panic test suites, and a `cargo fuzz`
  target.

[Unreleased]: https://github.com/AprilNEA/surge-profile/compare/v0.2.0...HEAD
[0.1.0]: https://github.com/AprilNEA/surge-profile/releases/tag/v0.1.0

//! The faithful document model (layer 1).
//!
//! These types are the direct product of parsing. They preserve ordering,
//! blank lines, comments and the original line text so that an unmodified
//! [`Profile`] round-trips byte-for-byte through its [`Display`](std::fmt::Display)
//! implementation.

use core::fmt;
use std::ops::Index;

use crate::error::Span;
use crate::requirement::Requirement;
use crate::typed::{ProxyDecl, ProxyGroup, Rule};

/// Line terminator recorded for each physical line, so that the exact bytes
/// (LF vs CRLF, and the presence/absence of a trailing newline) can be
/// reproduced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Eol {
    /// `\n`
    #[default]
    Lf,
    /// `\r\n`
    Crlf,
    /// No terminator (only valid on the final line of a file).
    None,
}

impl Eol {
    /// The literal bytes this terminator renders to.
    pub fn as_str(self) -> &'static str {
        match self {
            Eol::Lf => "\n",
            Eol::Crlf => "\r\n",
            Eol::None => "",
        }
    }
}

/// A parsed Surge profile, preserving section and line ordering.
///
/// Construct one with [`Profile::parse`] / [`Profile::parse_lenient`], or build
/// one programmatically with [`Profile::new`] and the editing helpers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Profile {
    /// Whether the source began with a UTF-8 byte-order mark.
    pub bom: bool,
    /// Items appearing before the first `[Section]` header (the
    /// `#!MANAGED-CONFIG` line, file-level comments, blank lines, ...).
    pub preamble: Vec<Item>,
    /// The sections, in source order. The same section name may appear more
    /// than once; typed accessors merge such occurrences by appending.
    pub sections: Vec<Section>,
}

/// One `[Section]` and the lines belonging to it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Section {
    /// The interpreted section name.
    pub name: SectionName,
    /// The exact text of the header line (without its terminator), e.g.
    /// `"[Proxy Group]"`. Preserved for lossless rendering.
    pub header_raw: String,
    /// Terminator of the header line.
    pub header_eol: Eol,
    /// The lines inside this section, in order.
    pub items: Vec<Item>,
    /// Location of the header line.
    pub span: Span,
}

impl Section {
    /// Create an empty section with a canonical `[name]` header.
    pub fn new(name: SectionName) -> Self {
        let header_raw = format!("[{}]", name.as_str());
        Section {
            name,
            header_raw,
            header_eol: Eol::Lf,
            items: Vec::new(),
            span: Span::default(),
        }
    }

    /// Append an item to the section.
    pub fn push(&mut self, item: Item) {
        self.items.push(item);
    }

    /// Iterate over the typed [`Entry`] values in this section.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.items.iter().filter_map(|i| match i {
            Item::Entry(e) => Some(e),
            _ => None,
        })
    }
}

/// A single line within a section (or in the preamble).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Item {
    /// An empty or whitespace-only line.
    Blank {
        /// Exact text (whitespace only) of the line.
        raw: String,
        /// Line terminator.
        eol: Eol,
    },
    /// A full-line comment (starting with `#`, `;` or `//`).
    Comment {
        /// Exact text of the comment line, including the delimiter and indent.
        raw: String,
        /// Line terminator.
        eol: Eol,
    },
    /// A `#!` directive line (`#!MANAGED-CONFIG`, `#!include`, `#!REQUIREMENT`, ...).
    Directive {
        /// The interpreted directive.
        directive: Directive,
        /// Exact text of the line.
        raw: String,
        /// Line terminator.
        eol: Eol,
    },
    /// A real configuration line, not yet typed.
    Entry(Entry),
}

impl Item {
    /// Return the underlying [`Entry`] if this item is one.
    pub fn as_entry(&self) -> Option<&Entry> {
        match self {
            Item::Entry(e) => Some(e),
            _ => None,
        }
    }
}

/// A configuration line whose comment has been split off but whose original
/// text can be reproduced.
///
/// The `key`/`value` fields are the structural *interpretation* of the line;
/// `raw` holds the exact original text and is what gets rendered. The three
/// line shapes are distinguished as:
///
/// * `key = value` — `key` is `Some`.
/// * `name = type, args...` — `key` is `Some` (the name), `value` is the rest.
/// * `type, args...` (e.g. a `[Rule]` line) — `key` is `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Entry {
    /// Left-hand side of `=` (proxy/group name, or a `[General]` key); `None`
    /// for keyless lines such as `[Rule]` entries.
    pub key: Option<String>,
    /// Right-hand side / positional argument string, with any inline comment
    /// already removed and surrounding whitespace trimmed.
    pub value: String,
    /// Inline comment text (starting at the `#`/`;`/`//` delimiter), if any.
    pub inline_comment: Option<String>,
    /// Exact original text of the line (without terminator).
    pub raw: String,
    /// Line terminator.
    pub eol: Eol,
    /// Source location.
    pub span: Span,
}

impl Entry {
    /// Build a `key = value` entry with canonical formatting.
    pub fn key_value(key: impl Into<String>, value: impl Into<String>) -> Self {
        let key = key.into();
        let value = value.into();
        let raw = format!("{key} = {value}");
        Entry {
            key: Some(key),
            value,
            inline_comment: None,
            raw,
            eol: Eol::Lf,
            span: Span::default(),
        }
    }

    /// Build a keyless entry (e.g. a `[Rule]` line) with canonical formatting.
    pub fn value_only(value: impl Into<String>) -> Self {
        let value = value.into();
        Entry {
            key: None,
            raw: value.clone(),
            value,
            inline_comment: None,
            eol: Eol::Lf,
            span: Span::default(),
        }
    }
}

/// A `#!` directive. Looks like a comment, but carries semantics.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum Directive {
    /// `#!MANAGED-CONFIG <url> [interval=..] [strict=..]` — managed-profile header.
    /// The full text after the keyword is preserved verbatim.
    ManagedConfig {
        /// Everything after `#!MANAGED-CONFIG`, trimmed.
        params: String,
    },
    /// `#!include a.dconf, b.dconf` / `#!include https://.../x.conf`.
    Include {
        /// The comma-separated include targets.
        targets: Vec<String>,
    },
    /// `#!REQUIREMENT <expr>` — a parsed condition expression.
    Requirement(Requirement),
    /// `#!IOS-ONLY` / `#!MACOS-ONLY` / `#!TVOS-ONLY` — platform shorthands.
    PlatformOnly(Platform),
    /// A module metadata header such as `#!name=...` or `#!desc=...`.
    Meta {
        /// The key (e.g. `name`, `desc`, `system`).
        key: String,
        /// The value after `=`.
        value: String,
    },
    /// Any other / unrecognized `#!` directive, preserved verbatim.
    Other {
        /// The keyword immediately after `#!`.
        keyword: String,
        /// The remaining text, trimmed.
        rest: String,
    },
}

/// A platform referenced by a `#!{IOS,MACOS,TVOS}-ONLY` shorthand.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum Platform {
    /// iOS
    Ios,
    /// macOS
    Macos,
    /// tvOS
    Tvos,
}

/// The name of a section, with an [`Other`](SectionName::Other) fallback for
/// names this version does not model. Section names are matched
/// case-sensitively, as Surge treats them.
///
/// The token ⇄ variant mapping is defined once via `strum`; the inherent
/// `parse`/`as_str` and the `From`/`PartialEq<&str>` conveniences are added by
/// the `token_conversions!` helper.
#[derive(Debug, Clone, PartialEq, Eq, Hash, strum::EnumString, strum::AsRefStr, strum::Display)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum SectionName {
    /// `[General]`
    #[strum(serialize = "General")]
    General,
    /// `[Replica]`
    #[strum(serialize = "Replica")]
    Replica,
    /// `[Proxy]`
    #[strum(serialize = "Proxy")]
    Proxy,
    /// `[Proxy Group]`
    #[strum(serialize = "Proxy Group")]
    ProxyGroup,
    /// `[Rule]`
    #[strum(serialize = "Rule")]
    Rule,
    /// `[Host]`
    #[strum(serialize = "Host")]
    Host,
    /// `[URL Rewrite]`
    #[strum(serialize = "URL Rewrite")]
    UrlRewrite,
    /// `[Header Rewrite]`
    #[strum(serialize = "Header Rewrite")]
    HeaderRewrite,
    /// `[Body Rewrite]`
    #[strum(serialize = "Body Rewrite")]
    BodyRewrite,
    /// `[MITM]`
    #[strum(serialize = "MITM")]
    Mitm,
    /// `[Script]`
    #[strum(serialize = "Script")]
    Script,
    /// An unrecognized section name, preserved verbatim.
    #[strum(default)]
    Other(String),
}

token_conversions!(SectionName);

impl Profile {
    /// Create an empty profile.
    pub fn new() -> Self {
        Profile::default()
    }

    /// Return the first section with the given name, if any.
    pub fn section(&self, name: &SectionName) -> Option<&Section> {
        self.sections.iter().find(|s| &s.name == name)
    }

    /// Return a mutable reference to the first section with the given name.
    pub fn section_mut(&mut self, name: &SectionName) -> Option<&mut Section> {
        self.sections.iter_mut().find(|s| &s.name == name)
    }

    /// Iterate over every section with the given name (handles duplicates).
    pub fn sections_named<'a>(
        &'a self,
        name: &'a SectionName,
    ) -> impl Iterator<Item = &'a Section> + 'a {
        self.sections.iter().filter(move |s| &s.name == name)
    }

    /// Get the first section with `name`, creating it (appended at the end) if
    /// it does not yet exist.
    pub fn get_or_create_section(&mut self, name: SectionName) -> &mut Section {
        if let Some(idx) = self.sections.iter().position(|s| s.name == name) {
            &mut self.sections[idx]
        } else {
            self.ensure_trailing_newline();
            self.sections.push(Section::new(name));
            self.sections.last_mut().expect("just pushed")
        }
    }

    /// Iterate over all [`Directive`]s anywhere in the document.
    pub fn directives(&self) -> impl Iterator<Item = &Directive> {
        let in_preamble = self.preamble.iter();
        let in_sections = self.sections.iter().flat_map(|s| s.items.iter());
        in_preamble.chain(in_sections).filter_map(|i| match i {
            Item::Directive { directive, .. } => Some(directive),
            _ => None,
        })
    }

    /// Collect the include targets from every `#!include` directive.
    pub fn includes(&self) -> Vec<String> {
        self.directives()
            .filter_map(|d| match d {
                Directive::Include { targets } => Some(targets.clone()),
                _ => None,
            })
            .flatten()
            .collect()
    }

    /// Ensure the last physical line of the document ends with a terminator, so
    /// that appending a new line does not glue it onto the previous one.
    pub(crate) fn ensure_trailing_newline(&mut self) {
        if let Some(eol) = self.last_eol_mut() {
            if *eol == Eol::None {
                *eol = Eol::Lf;
            }
        }
    }

    fn last_eol_mut(&mut self) -> Option<&mut Eol> {
        if let Some(section) = self.sections.last_mut() {
            if let Some(item) = section.items.last_mut() {
                return Some(item_eol_mut(item));
            }
            return Some(&mut section.header_eol);
        }
        if let Some(item) = self.preamble.last_mut() {
            return Some(item_eol_mut(item));
        }
        None
    }
}

fn item_eol_mut(item: &mut Item) -> &mut Eol {
    match item {
        Item::Blank { eol, .. } | Item::Comment { eol, .. } | Item::Directive { eol, .. } => eol,
        Item::Entry(e) => &mut e.eol,
    }
}

// ===========================================================================
// Programmatic editing helpers (typed)
// ===========================================================================

impl Profile {
    /// Append a rule to the `[Rule]` section, creating it if necessary.
    pub fn push_rule(&mut self, rule: Rule) -> &mut Self {
        let item = Item::from(rule);
        self.get_or_create_section(SectionName::Rule).push(item);
        self
    }

    /// Append a proxy to the `[Proxy]` section, creating it if necessary.
    pub fn push_proxy(&mut self, proxy: ProxyDecl) -> &mut Self {
        let item = Item::from(proxy);
        self.get_or_create_section(SectionName::Proxy).push(item);
        self
    }

    /// Append a proxy group to the `[Proxy Group]` section, creating it if
    /// necessary.
    pub fn push_proxy_group(&mut self, group: ProxyGroup) -> &mut Self {
        let item = Item::from(group);
        self.get_or_create_section(SectionName::ProxyGroup)
            .push(item);
        self
    }

    /// Set a `[General]` key, replacing the first existing entry with the same
    /// key (case-insensitive) or appending a new one.
    pub fn set_general(&mut self, key: impl Into<String>, value: impl Into<String>) -> &mut Self {
        let key = key.into();
        let value = value.into();
        let section = self.get_or_create_section(SectionName::General);
        let mut replaced = false;
        for item in &mut section.items {
            if let Item::Entry(entry) = item {
                if entry
                    .key
                    .as_deref()
                    .is_some_and(|k| k.eq_ignore_ascii_case(&key))
                {
                    *entry = Entry::key_value(key.clone(), value.clone());
                    replaced = true;
                    break;
                }
            }
        }
        if !replaced {
            section.push(Item::Entry(Entry::key_value(key, value)));
        }
        self
    }
}

// ===========================================================================
// Iteration
// ===========================================================================

impl Profile {
    /// Iterate over the sections in source order.
    pub fn iter(&self) -> std::slice::Iter<'_, Section> {
        self.sections.iter()
    }
}

impl<'a> IntoIterator for &'a Profile {
    type Item = &'a Section;
    type IntoIter = std::slice::Iter<'a, Section>;
    fn into_iter(self) -> Self::IntoIter {
        self.sections.iter()
    }
}

impl Section {
    /// Iterate over the items (lines) in this section, in order.
    pub fn iter(&self) -> std::slice::Iter<'_, Item> {
        self.items.iter()
    }

    /// Build a section with the given name and items.
    pub fn with(name: SectionName, items: impl IntoIterator<Item = Item>) -> Self {
        let mut section = Section::new(name);
        section.items.extend(items);
        section
    }
}

impl<'a> IntoIterator for &'a Section {
    type Item = &'a Item;
    type IntoIter = std::slice::Iter<'a, Item>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

impl Index<&SectionName> for Profile {
    type Output = Section;
    /// Index by section name. Panics if no such section exists; use
    /// [`Profile::section`] for a non-panicking lookup.
    fn index(&self, name: &SectionName) -> &Section {
        self.section(name)
            .unwrap_or_else(|| panic!("no `[{}]` section", name.as_str()))
    }
}

// ===========================================================================
// Building from iterators / collections
// ===========================================================================

impl FromIterator<Section> for Profile {
    fn from_iter<I: IntoIterator<Item = Section>>(iter: I) -> Self {
        Profile {
            bom: false,
            preamble: Vec::new(),
            sections: iter.into_iter().collect(),
        }
    }
}

impl Extend<Section> for Profile {
    fn extend<I: IntoIterator<Item = Section>>(&mut self, iter: I) {
        self.sections.extend(iter);
    }
}

impl From<Vec<Section>> for Profile {
    fn from(sections: Vec<Section>) -> Self {
        Profile {
            bom: false,
            preamble: Vec::new(),
            sections,
        }
    }
}

impl Extend<Item> for Section {
    fn extend<I: IntoIterator<Item = Item>>(&mut self, iter: I) {
        self.items.extend(iter);
    }
}

// ===========================================================================
// `Item` conversions
// ===========================================================================

impl From<Entry> for Item {
    fn from(entry: Entry) -> Self {
        Item::Entry(entry)
    }
}

impl From<Rule> for Item {
    fn from(rule: Rule) -> Self {
        Item::Entry(Entry::from(rule))
    }
}

impl From<ProxyDecl> for Item {
    fn from(proxy: ProxyDecl) -> Self {
        Item::Entry(Entry::from(proxy))
    }
}

impl From<ProxyGroup> for Item {
    fn from(group: ProxyGroup) -> Self {
        Item::Entry(Entry::from(group))
    }
}

impl From<Directive> for Item {
    fn from(directive: Directive) -> Self {
        let raw = directive.to_line();
        Item::Directive {
            directive,
            raw,
            eol: Eol::Lf,
        }
    }
}

// ===========================================================================
// `Platform`
// ===========================================================================

impl Platform {
    /// The `SYSTEM` value this platform corresponds to (`iOS`, `macOS`, `tvOS`).
    pub fn system_value(&self) -> &'static str {
        match self {
            Platform::Ios => "iOS",
            Platform::Macos => "macOS",
            Platform::Tvos => "tvOS",
        }
    }

    /// The directive keyword token (`IOS`, `MACOS`, `TVOS`).
    fn keyword(&self) -> &'static str {
        match self {
            Platform::Ios => "IOS",
            Platform::Macos => "MACOS",
            Platform::Tvos => "TVOS",
        }
    }
}

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.system_value())
    }
}

impl From<Platform> for Requirement {
    /// Expand a platform shorthand into its equivalent `SYSTEM == '...'`
    /// requirement.
    fn from(platform: Platform) -> Self {
        let expr = format!("SYSTEM == '{}'", platform.system_value());
        Requirement::parse(&expr).expect("generated requirement is always valid")
    }
}

// ===========================================================================
// `Directive` rendering
// ===========================================================================

impl Directive {
    /// Render this directive as a canonical `#!` line.
    pub fn to_line(&self) -> String {
        match self {
            Directive::ManagedConfig { params } if params.is_empty() => {
                "#!MANAGED-CONFIG".to_string()
            }
            Directive::ManagedConfig { params } => format!("#!MANAGED-CONFIG {params}"),
            Directive::Include { targets } => format!("#!include {}", targets.join(", ")),
            Directive::Requirement(req) => format!("#!REQUIREMENT {}", req.as_str()),
            Directive::PlatformOnly(platform) => format!("#!{}-ONLY", platform.keyword()),
            Directive::Meta { key, value } => format!("#!{key}={value}"),
            Directive::Other { keyword, rest } if rest.is_empty() => format!("#!{keyword}"),
            Directive::Other { keyword, rest } => format!("#!{keyword} {rest}"),
        }
    }
}

impl fmt::Display for Directive {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_line())
    }
}

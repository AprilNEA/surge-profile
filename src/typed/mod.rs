//! Typed views (layer 2), built on demand from the document model.
//!
//! Every kind enum here is `#[non_exhaustive]` with an `Other` fallback, so a
//! configuration using a rule/proxy/group kind this version does not model is
//! preserved rather than rejected, and modelling it later is not a breaking
//! change.

mod general;
mod group;
mod proxy;
mod rule;

pub use general::GeneralView;
pub use group::{GroupKind, ProxyGroup};
pub use proxy::{ProxyDecl, ProxyKind};
pub use rule::{Rule, RuleKind};

use core::fmt;

use crate::document::{Profile, SectionName};

/// Error returned when converting an [`Entry`](crate::Entry) into a typed view
/// that requires structure the entry lacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum FromEntryError {
    /// The entry has no name (left-hand side of `=`), which `[Proxy]` and
    /// `[Proxy Group]` declarations require.
    MissingName,
}

impl fmt::Display for FromEntryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FromEntryError::MissingName => f.write_str("entry has no name (missing `key = `)"),
        }
    }
}

impl std::error::Error for FromEntryError {}

impl Profile {
    /// Parse every line of every `[Rule]` section into a [`Rule`], in order.
    /// Duplicate `[Rule]` sections are concatenated.
    pub fn rules(&self) -> Vec<Rule> {
        self.collect_section(&SectionName::Rule, |entry| Some(Rule::parse(&entry.value)))
    }

    /// Parse every entry of every `[Proxy]` section into a [`ProxyDecl`].
    pub fn proxies(&self) -> Vec<ProxyDecl> {
        self.collect_section(&SectionName::Proxy, |entry| {
            entry
                .key
                .as_deref()
                .map(|name| ProxyDecl::parse(name, &entry.value))
        })
    }

    /// Parse every entry of every `[Proxy Group]` section into a [`ProxyGroup`].
    pub fn proxy_groups(&self) -> Vec<ProxyGroup> {
        self.collect_section(&SectionName::ProxyGroup, |entry| {
            entry
                .key
                .as_deref()
                .map(|name| ProxyGroup::parse(name, &entry.value))
        })
    }

    /// A key/value view over the `[General]` section.
    pub fn general(&self) -> GeneralView<'_> {
        GeneralView::from_profile(self)
    }

    /// Helper: map every [`Entry`](crate::Entry) of every section named `name`.
    fn collect_section<T>(
        &self,
        name: &SectionName,
        mut f: impl FnMut(&crate::document::Entry) -> Option<T>,
    ) -> Vec<T> {
        let mut out = Vec::new();
        for section in self.sections_named(name) {
            for entry in section.entries() {
                if let Some(value) = f(entry) {
                    out.push(value);
                }
            }
        }
        out
    }
}

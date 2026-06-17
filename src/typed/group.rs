//! Typed `[Proxy Group]` declarations.

use core::fmt;

use crate::document::Entry;
use crate::lexer::{split_args, split_param};
use crate::typed::FromEntryError;

/// The kind of a proxy group. Unknown kinds become [`GroupKind::Other`].
///
/// The token ⇄ variant mapping is defined once via `strum`; the inherent
/// `parse`/`as_str` and the `From`/`PartialEq<&str>` conveniences are added by
/// the `token_conversions!` helper.
#[derive(Debug, Clone, PartialEq, Eq, strum::EnumString, strum::AsRefStr, strum::Display)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[strum(ascii_case_insensitive)]
#[non_exhaustive]
pub enum GroupKind {
    /// `select`
    #[strum(serialize = "select")]
    Select,
    /// `url-test`
    #[strum(serialize = "url-test")]
    UrlTest,
    /// `fallback`
    #[strum(serialize = "fallback")]
    Fallback,
    /// `load-balance`
    #[strum(serialize = "load-balance")]
    LoadBalance,
    /// `smart`
    #[strum(serialize = "smart")]
    Smart,
    /// `ssid`
    #[strum(serialize = "ssid")]
    Ssid,
    /// `external`
    #[strum(serialize = "external")]
    External,
    /// `subnet`
    #[strum(serialize = "subnet")]
    Subnet,
    /// An unrecognized group kind, preserved verbatim.
    #[strum(default)]
    Other(String),
}

token_conversions!(GroupKind);

/// A parsed proxy group, e.g. `Auto = url-test, A, B, url=..., interval=300`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ProxyGroup {
    /// The group name (left of `=`).
    pub name: String,
    /// The group kind (first positional token).
    pub kind: GroupKind,
    /// Member policy names (positional arguments after the kind).
    pub proxies: Vec<String>,
    /// Inline `key=value` parameters (`url`, `interval`, `tolerance`, ...).
    pub params: Vec<(String, String)>,
}

impl ProxyGroup {
    /// Parse a proxy group from its name and value string.
    pub fn parse(name: &str, value: &str) -> ProxyGroup {
        let tokens = split_args(value);
        let kind = tokens
            .first()
            .map(|t| GroupKind::parse(t))
            .unwrap_or_else(|| GroupKind::Other(String::new()));

        let mut proxies = Vec::new();
        let mut params = Vec::new();
        for token in tokens.iter().skip(1) {
            match split_param(token) {
                Some((k, v)) => params.push((k, v)),
                None => proxies.push(token.clone()),
            }
        }
        ProxyGroup {
            name: name.to_string(),
            kind,
            proxies,
            params,
        }
    }

    /// Construct a proxy group from a name and kind.
    pub fn new(name: impl Into<String>, kind: impl Into<GroupKind>) -> ProxyGroup {
        ProxyGroup {
            name: name.into(),
            kind: kind.into(),
            proxies: Vec::new(),
            params: Vec::new(),
        }
    }

    /// Add a member policy (builder style).
    pub fn with_proxy(mut self, proxy: impl Into<String>) -> Self {
        self.proxies.push(proxy.into());
        self
    }

    /// Add an inline `key=value` parameter (builder style).
    pub fn with_param(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.params.push((key.into(), value.into()));
        self
    }

    /// Look up an inline parameter by key (case-insensitive).
    pub fn get(&self, key: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }

    /// Render the value portion of the group (everything after `name =`).
    pub fn to_value(&self) -> String {
        let mut parts: Vec<String> = vec![self.kind.to_string()];
        parts.extend(self.proxies.iter().cloned());
        parts.extend(self.params.iter().map(|(k, v)| format!("{k}={v}")));
        parts.join(", ")
    }
}

impl fmt::Display for ProxyGroup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} = {}", self.name, self.to_value())
    }
}

impl From<ProxyGroup> for Entry {
    fn from(group: ProxyGroup) -> Self {
        Entry::key_value(group.name.clone(), group.to_value())
    }
}

impl TryFrom<&Entry> for ProxyGroup {
    type Error = FromEntryError;
    fn try_from(entry: &Entry) -> Result<Self, Self::Error> {
        let name = entry.key.as_deref().ok_or(FromEntryError::MissingName)?;
        Ok(ProxyGroup::parse(name, &entry.value))
    }
}

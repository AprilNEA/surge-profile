//! Typed `[Proxy]` declarations.

use core::fmt;

use crate::document::Entry;
use crate::lexer::{split_args, split_param};
use crate::typed::FromEntryError;

/// The kind of a proxy. Unknown kinds become [`ProxyKind::Other`].
///
/// The token ⇄ variant mapping is defined once via `strum`; the inherent
/// `parse`/`as_str` and the `From`/`PartialEq<&str>` conveniences are added by
/// the `token_conversions!` helper.
#[derive(Debug, Clone, PartialEq, Eq, strum::EnumString, strum::AsRefStr, strum::Display)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[strum(ascii_case_insensitive)]
#[non_exhaustive]
pub enum ProxyKind {
    /// `direct`
    #[strum(serialize = "direct")]
    Direct,
    /// `reject`
    #[strum(serialize = "reject")]
    Reject,
    /// `ss` (Shadowsocks)
    #[strum(serialize = "ss")]
    Shadowsocks,
    /// `vmess`
    #[strum(serialize = "vmess")]
    Vmess,
    /// `vless`
    #[strum(serialize = "vless")]
    Vless,
    /// `trojan`
    #[strum(serialize = "trojan")]
    Trojan,
    /// `http`
    #[strum(serialize = "http")]
    Http,
    /// `https`
    #[strum(serialize = "https")]
    Https,
    /// `socks5`
    #[strum(serialize = "socks5")]
    Socks5,
    /// `socks5-tls`
    #[strum(serialize = "socks5-tls")]
    Socks5Tls,
    /// `snell`
    #[strum(serialize = "snell")]
    Snell,
    /// `wireguard`
    #[strum(serialize = "wireguard")]
    Wireguard,
    /// `hysteria2`
    #[strum(serialize = "hysteria2")]
    Hysteria2,
    /// `tuic`
    #[strum(serialize = "tuic")]
    Tuic,
    /// `external`
    #[strum(serialize = "external")]
    External,
    /// An unrecognized proxy kind, preserved verbatim.
    #[strum(default)]
    Other(String),
}

token_conversions!(ProxyKind);

impl ProxyKind {
    /// Whether this kind conventionally takes a `host, port` pair as its first
    /// two positional arguments.
    pub fn has_host_port(&self) -> bool {
        !matches!(self, ProxyKind::Direct | ProxyKind::Reject)
    }
}

/// A parsed proxy declaration, e.g.
/// `Foo = ss, example.com, 8388, encrypt-method=aes-256-gcm, password=xxxx`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ProxyDecl {
    /// The proxy name (left of `=`).
    pub name: String,
    /// The proxy kind (first positional token).
    pub kind: ProxyKind,
    /// Positional arguments after the kind (typically `host`, `port`),
    /// preserved in order.
    pub positional: Vec<String>,
    /// Inline `key=value` parameters, preserved in order.
    pub params: Vec<(String, String)>,
}

impl ProxyDecl {
    /// Parse a proxy declaration from its name and value string.
    pub fn parse(name: &str, value: &str) -> ProxyDecl {
        let tokens = split_args(value);
        let kind = tokens
            .first()
            .map(|t| ProxyKind::parse(t))
            .unwrap_or_else(|| ProxyKind::Other(String::new()));

        let mut positional = Vec::new();
        let mut params = Vec::new();
        for token in tokens.iter().skip(1) {
            match split_param(token) {
                Some((k, v)) => params.push((k, v)),
                None => positional.push(token.clone()),
            }
        }
        ProxyDecl {
            name: name.to_string(),
            kind,
            positional,
            params,
        }
    }

    /// Construct a proxy declaration from a name and kind.
    pub fn new(name: impl Into<String>, kind: impl Into<ProxyKind>) -> ProxyDecl {
        ProxyDecl {
            name: name.into(),
            kind: kind.into(),
            positional: Vec::new(),
            params: Vec::new(),
        }
    }

    /// Add a positional argument (builder style).
    pub fn with_positional(mut self, value: impl Into<String>) -> Self {
        self.positional.push(value.into());
        self
    }

    /// Add an inline `key=value` parameter (builder style).
    pub fn with_param(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.params.push((key.into(), value.into()));
        self
    }

    /// The server host, by convention the first positional argument.
    pub fn server(&self) -> Option<&str> {
        if self.kind.has_host_port() {
            self.positional.first().map(String::as_str)
        } else {
            None
        }
    }

    /// The server port, by convention the second positional argument.
    pub fn port(&self) -> Option<&str> {
        if self.kind.has_host_port() {
            self.positional.get(1).map(String::as_str)
        } else {
            None
        }
    }

    /// Look up an inline parameter by key (case-insensitive).
    pub fn get(&self, key: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }

    /// Render the value portion of the declaration (everything after `name =`).
    pub fn to_value(&self) -> String {
        let mut parts: Vec<String> = vec![self.kind.to_string()];
        parts.extend(self.positional.iter().cloned());
        parts.extend(self.params.iter().map(|(k, v)| format!("{k}={v}")));
        parts.join(", ")
    }
}

impl fmt::Display for ProxyDecl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} = {}", self.name, self.to_value())
    }
}

impl From<ProxyDecl> for Entry {
    fn from(proxy: ProxyDecl) -> Self {
        Entry::key_value(proxy.name.clone(), proxy.to_value())
    }
}

impl TryFrom<&Entry> for ProxyDecl {
    type Error = FromEntryError;
    fn try_from(entry: &Entry) -> Result<Self, Self::Error> {
        let name = entry.key.as_deref().ok_or(FromEntryError::MissingName)?;
        Ok(ProxyDecl::parse(name, &entry.value))
    }
}

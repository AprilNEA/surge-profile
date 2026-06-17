//! Typed `[Rule]` lines.

use core::convert::Infallible;
use core::fmt;
use core::str::FromStr;

use crate::document::Entry;
use crate::lexer::split_args;

/// The kind of a routing rule. Unknown kinds become [`RuleKind::Other`].
///
/// The token ⇄ variant mapping is defined once via `strum`; the inherent
/// `parse`/`as_str` and the `From`/`PartialEq<&str>` conveniences are added by
/// the `token_conversions!` helper.
#[derive(Debug, Clone, PartialEq, Eq, strum::EnumString, strum::AsRefStr, strum::Display)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[strum(ascii_case_insensitive)]
#[non_exhaustive]
pub enum RuleKind {
    /// `DOMAIN`
    #[strum(serialize = "DOMAIN")]
    Domain,
    /// `DOMAIN-SUFFIX`
    #[strum(serialize = "DOMAIN-SUFFIX")]
    DomainSuffix,
    /// `DOMAIN-KEYWORD`
    #[strum(serialize = "DOMAIN-KEYWORD")]
    DomainKeyword,
    /// `DOMAIN-SET`
    #[strum(serialize = "DOMAIN-SET")]
    DomainSet,
    /// `DOMAIN-WILDCARD`
    #[strum(serialize = "DOMAIN-WILDCARD")]
    DomainWildcard,
    /// `IP-CIDR`
    #[strum(serialize = "IP-CIDR")]
    IpCidr,
    /// `IP-CIDR6`
    #[strum(serialize = "IP-CIDR6")]
    IpCidr6,
    /// `IP-ASN`
    #[strum(serialize = "IP-ASN")]
    IpAsn,
    /// `GEOIP`
    #[strum(serialize = "GEOIP")]
    GeoIp,
    /// `USER-AGENT`
    #[strum(serialize = "USER-AGENT")]
    UserAgent,
    /// `URL-REGEX`
    #[strum(serialize = "URL-REGEX")]
    UrlRegex,
    /// `PROCESS-NAME`
    #[strum(serialize = "PROCESS-NAME")]
    ProcessName,
    /// `DEST-PORT`
    #[strum(serialize = "DEST-PORT")]
    DestPort,
    /// `IN-PORT`
    #[strum(serialize = "IN-PORT")]
    InPort,
    /// `SRC-PORT`
    #[strum(serialize = "SRC-PORT")]
    SrcPort,
    /// `SRC-IP`
    #[strum(serialize = "SRC-IP")]
    SrcIp,
    /// `PROTOCOL`
    #[strum(serialize = "PROTOCOL")]
    Protocol,
    /// `RULE-SET`
    #[strum(serialize = "RULE-SET")]
    RuleSet,
    /// `SUBNET`
    #[strum(serialize = "SUBNET")]
    Subnet,
    /// `DEVICE-NAME`
    #[strum(serialize = "DEVICE-NAME")]
    DeviceName,
    /// `AND` (logical rule)
    #[strum(serialize = "AND")]
    And,
    /// `OR` (logical rule)
    #[strum(serialize = "OR")]
    Or,
    /// `NOT` (logical rule)
    #[strum(serialize = "NOT")]
    Not,
    /// `FINAL` (catch-all; has no matcher value)
    #[strum(serialize = "FINAL")]
    Final,
    /// An unrecognized rule kind, preserved verbatim.
    #[strum(default)]
    Other(String),
}

token_conversions!(RuleKind);

impl RuleKind {
    /// Whether this kind has no matcher value (only `FINAL`).
    pub fn is_valueless(&self) -> bool {
        matches!(self, RuleKind::Final)
    }
}

/// A parsed routing rule, e.g. `DOMAIN-SUFFIX, google.com, PROXY, no-resolve`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Rule {
    /// The rule kind.
    pub kind: RuleKind,
    /// The matcher value (e.g. the domain or CIDR). `None` for `FINAL`. For
    /// logical rules (`AND`/`OR`/`NOT`) this holds the raw, parenthesized
    /// sub-rule group.
    pub value: Option<String>,
    /// The target policy (proxy/group name, or `DIRECT`/`REJECT`).
    pub policy: String,
    /// Trailing options/flags such as `no-resolve` (preserved verbatim).
    pub options: Vec<String>,
}

impl Rule {
    /// Parse a `[Rule]` line value (the whole line, since rule lines are
    /// keyless).
    pub fn parse(value: &str) -> Rule {
        let tokens = split_args(value);
        let first = tokens.first().cloned().unwrap_or_default();
        let kind = RuleKind::parse(&first);

        if kind.is_valueless() {
            Rule {
                kind,
                value: None,
                policy: tokens.get(1).cloned().unwrap_or_default(),
                options: tokens.iter().skip(2).cloned().collect(),
            }
        } else {
            Rule {
                kind,
                value: tokens.get(1).cloned(),
                policy: tokens.get(2).cloned().unwrap_or_default(),
                options: tokens.iter().skip(3).cloned().collect(),
            }
        }
    }

    /// Construct a rule with a matcher value (e.g. `DOMAIN-SUFFIX, x, POLICY`).
    pub fn new(
        kind: impl Into<RuleKind>,
        value: impl Into<String>,
        policy: impl Into<String>,
    ) -> Rule {
        Rule {
            kind: kind.into(),
            value: Some(value.into()),
            policy: policy.into(),
            options: Vec::new(),
        }
    }

    /// Construct a `FINAL, POLICY` rule.
    pub fn final_rule(policy: impl Into<String>) -> Rule {
        Rule {
            kind: RuleKind::Final,
            value: None,
            policy: policy.into(),
            options: Vec::new(),
        }
    }

    /// Add a trailing option/flag (builder style).
    pub fn with_option(mut self, option: impl Into<String>) -> Self {
        self.options.push(option.into());
        self
    }

    /// Whether the rule carries the `no-resolve` option.
    pub fn no_resolve(&self) -> bool {
        self.options
            .iter()
            .any(|o| o.eq_ignore_ascii_case("no-resolve"))
    }

    /// Render this rule as a `[Rule]` line value.
    pub fn to_line(&self) -> String {
        let mut parts: Vec<String> = vec![self.kind.to_string()];
        if let Some(value) = &self.value {
            parts.push(value.clone());
        }
        if !self.policy.is_empty() {
            parts.push(self.policy.clone());
        }
        parts.extend(self.options.iter().cloned());
        parts.join(", ")
    }
}

impl fmt::Display for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_line())
    }
}

impl From<&str> for Rule {
    fn from(s: &str) -> Self {
        Rule::parse(s)
    }
}

impl From<String> for Rule {
    fn from(s: String) -> Self {
        Rule::parse(&s)
    }
}

impl FromStr for Rule {
    type Err = Infallible;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Rule::parse(s))
    }
}

impl From<&Entry> for Rule {
    fn from(entry: &Entry) -> Self {
        Rule::parse(&entry.value)
    }
}

impl From<Rule> for Entry {
    fn from(rule: Rule) -> Self {
        Entry::value_only(rule.to_line())
    }
}

//! Typed `[Rule]` lines.

use core::convert::Infallible;
use core::fmt;
use core::str::FromStr;

use crate::document::Entry;
use crate::lexer::split_args;

str_enum! {
    /// The kind of a routing rule. Unknown kinds become [`RuleKind::Other`].
    #[derive(Debug, Clone, PartialEq, Eq)]
    #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
    #[non_exhaustive]
    pub enum RuleKind {
        case_insensitive: true,
        other: "An unrecognized rule kind, preserved verbatim.",
        /// `DOMAIN`
        Domain = "DOMAIN",
        /// `DOMAIN-SUFFIX`
        DomainSuffix = "DOMAIN-SUFFIX",
        /// `DOMAIN-KEYWORD`
        DomainKeyword = "DOMAIN-KEYWORD",
        /// `DOMAIN-SET`
        DomainSet = "DOMAIN-SET",
        /// `DOMAIN-WILDCARD`
        DomainWildcard = "DOMAIN-WILDCARD",
        /// `IP-CIDR`
        IpCidr = "IP-CIDR",
        /// `IP-CIDR6`
        IpCidr6 = "IP-CIDR6",
        /// `IP-ASN`
        IpAsn = "IP-ASN",
        /// `GEOIP`
        GeoIp = "GEOIP",
        /// `USER-AGENT`
        UserAgent = "USER-AGENT",
        /// `URL-REGEX`
        UrlRegex = "URL-REGEX",
        /// `PROCESS-NAME`
        ProcessName = "PROCESS-NAME",
        /// `DEST-PORT`
        DestPort = "DEST-PORT",
        /// `IN-PORT`
        InPort = "IN-PORT",
        /// `SRC-PORT`
        SrcPort = "SRC-PORT",
        /// `SRC-IP`
        SrcIp = "SRC-IP",
        /// `PROTOCOL`
        Protocol = "PROTOCOL",
        /// `RULE-SET`
        RuleSet = "RULE-SET",
        /// `SUBNET`
        Subnet = "SUBNET",
        /// `DEVICE-NAME`
        DeviceName = "DEVICE-NAME",
        /// `AND` (logical rule)
        And = "AND",
        /// `OR` (logical rule)
        Or = "OR",
        /// `NOT` (logical rule)
        Not = "NOT",
        /// `FINAL` (catch-all; has no matcher value)
        Final = "FINAL",
    }
}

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

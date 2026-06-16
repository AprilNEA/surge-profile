//! Text → document model. The structural parser.

use core::str::FromStr;

use crate::document::{Entry, Eol, Item, Profile, Section, SectionName};
use crate::error::{ParseError, Span, Warning};
use crate::lexer;

impl Profile {
    /// Parse a Surge profile, failing only on genuinely malformed structure
    /// (an unterminated section header, or an invalid `#!REQUIREMENT`
    /// expression).
    ///
    /// Unknown sections, rule kinds, proxy kinds and parameters are *never* an
    /// error — they are preserved verbatim in the document model.
    ///
    /// # Errors
    /// Returns [`ParseError`] for the two structural problems above. For an
    /// infallible variant that records them as warnings instead, use
    /// [`Profile::parse_lenient`].
    pub fn parse(input: &str) -> Result<Profile, ParseError> {
        parse_inner(input, true).map(|(profile, _)| profile)
    }

    /// Parse a Surge profile without ever failing. Problems that
    /// [`Profile::parse`] would reject are downgraded to [`Warning`]s, and the
    /// offending lines are preserved (as comments or raw entries).
    pub fn parse_lenient(input: &str) -> (Profile, Vec<Warning>) {
        // `strict = false` guarantees `Ok`.
        parse_inner(input, false).expect("lenient parsing never fails")
    }
}

impl FromStr for Profile {
    type Err = ParseError;
    /// Equivalent to [`Profile::parse`], enabling `let p: Profile = s.parse()?;`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Profile::parse(s)
    }
}

fn parse_inner(input: &str, strict: bool) -> Result<(Profile, Vec<Warning>), ParseError> {
    let mut profile = Profile::default();
    let mut warnings = Vec::new();

    let (bom, body) = lexer::strip_bom(input);
    profile.bom = bom;

    let mut current: Option<Section> = None;

    for (idx, (content, eol)) in lexer::split_lines(body).into_iter().enumerate() {
        let line_no = idx + 1;
        let trimmed = content.trim_start();

        let item = if trimmed.is_empty() {
            Some(Item::Blank {
                raw: content.to_string(),
                eol,
            })
        } else if trimmed.starts_with("#!") {
            let (directive, err) = lexer::parse_directive(trimmed);
            if let Some(e) = err {
                if strict {
                    return Err(ParseError::BadRequirement {
                        line: line_no,
                        source: e,
                    });
                }
                warnings.push(Warning {
                    line: line_no,
                    message: format!("invalid REQUIREMENT expression: {e}"),
                });
            }
            Some(Item::Directive {
                directive,
                raw: content.to_string(),
                eol,
            })
        } else if lexer::is_comment_start(trimmed) {
            Some(Item::Comment {
                raw: content.to_string(),
                eol,
            })
        } else if trimmed.starts_with('[') {
            match trimmed.find(']') {
                Some(close) => {
                    let name = SectionName::parse(trimmed[1..close].trim());
                    if let Some(section) = current.take() {
                        profile.sections.push(section);
                    }
                    current = Some(Section {
                        name,
                        header_raw: content.to_string(),
                        header_eol: eol,
                        items: Vec::new(),
                        span: Span::new(line_no),
                    });
                    None
                }
                None => {
                    if strict {
                        return Err(ParseError::BadSectionHeader { line: line_no });
                    }
                    warnings.push(Warning {
                        line: line_no,
                        message: "section header missing `]`; treated as a comment".to_string(),
                    });
                    Some(Item::Comment {
                        raw: content.to_string(),
                        eol,
                    })
                }
            }
        } else {
            Some(Item::Entry(parse_entry(content, eol, line_no)))
        };

        if let Some(item) = item {
            match current.as_mut() {
                Some(section) => section.items.push(item),
                None => profile.preamble.push(item),
            }
        }
    }

    if let Some(section) = current.take() {
        profile.sections.push(section);
    }

    Ok((profile, warnings))
}

/// Split one content line into a typed [`Entry`], keeping the raw text.
fn parse_entry(content: &str, eol: Eol, line_no: usize) -> Entry {
    let (value_region, inline_comment) = match lexer::find_inline_comment(content) {
        Some(i) => (&content[..i], Some(content[i..].to_string())),
        None => (content, None),
    };

    let (key, value) = match lexer::find_kv_split(value_region) {
        Some(eq) => (
            Some(value_region[..eq].trim().to_string()),
            value_region[eq + 1..].trim().to_string(),
        ),
        None => (None, value_region.trim().to_string()),
    };

    Entry {
        key,
        value,
        inline_comment,
        raw: content.to_string(),
        eol,
        span: Span::new(line_no),
    }
}

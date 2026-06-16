//! Lexical helpers: splitting the input into lines, classifying each line, and
//! the comma/`key=value`/comment splitters shared by the parser and the typed
//! layer.
//!
//! Everything here is `pub(crate)`; it is the machinery behind
//! [`Profile::parse`](crate::Profile::parse).

use crate::document::{Directive, Eol, Platform};
use crate::requirement::{Requirement, RequirementError};

/// A line's content (without terminator) paired with its terminator.
pub(crate) type Line<'a> = (&'a str, Eol);

/// Strip a leading UTF-8 BOM. Returns `(had_bom, rest)`.
pub(crate) fn strip_bom(input: &str) -> (bool, &str) {
    match input.strip_prefix('\u{feff}') {
        Some(rest) => (true, rest),
        None => (false, input),
    }
}

/// Split `input` into physical lines, recording each line's terminator so the
/// exact bytes can be reproduced.
pub(crate) fn split_lines(input: &str) -> Vec<Line<'_>> {
    let mut out = Vec::new();
    let mut rest = input;
    loop {
        match rest.find('\n') {
            Some(nl) => {
                let mut line = &rest[..nl];
                let after = &rest[nl + 1..];
                let eol = if line.ends_with('\r') {
                    line = &line[..line.len() - 1];
                    Eol::Crlf
                } else {
                    Eol::Lf
                };
                out.push((line, eol));
                if after.is_empty() {
                    break;
                }
                rest = after;
            }
            None => {
                if !rest.is_empty() {
                    out.push((rest, Eol::None));
                }
                break;
            }
        }
    }
    out
}

/// Is this trimmed line a full-line comment? (`#`, `;` or `//`, but not `#!`.)
pub(crate) fn is_comment_start(trimmed: &str) -> bool {
    trimmed.starts_with('#') || trimmed.starts_with(';') || trimmed.starts_with("//")
}

/// Find the byte index where an inline comment begins, respecting the rule that
/// the delimiter (`#`, `;`, `//`) must be **preceded by whitespace**, and that
/// delimiters inside double quotes are literal.
///
/// Returns the index of the delimiter character, or `None` if there is no
/// inline comment.
pub(crate) fn find_inline_comment(s: &str) -> Option<usize> {
    let mut in_quote = false;
    let mut prev_ws = true; // start-of-string counts as preceded by whitespace
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    let mut i = 0;
    while i < chars.len() {
        let (idx, c) = chars[i];
        if c == '"' {
            in_quote = !in_quote;
            prev_ws = false;
            i += 1;
            continue;
        }
        if !in_quote && prev_ws {
            if c == '#' || c == ';' {
                return Some(idx);
            }
            if c == '/' && matches!(chars.get(i + 1), Some((_, '/'))) {
                return Some(idx);
            }
        }
        prev_ws = c.is_whitespace();
        i += 1;
    }
    None
}

/// Find the byte index of the top-level `=` that separates a `key = value`
/// line, but only if it occurs *before* the first top-level comma. Returns
/// `None` for keyless (positional) lines such as `[Rule]` entries.
pub(crate) fn find_kv_split(s: &str) -> Option<usize> {
    let mut depth: i32 = 0;
    let mut in_quote = false;
    for (i, c) in s.char_indices() {
        match c {
            '"' => in_quote = !in_quote,
            '(' if !in_quote => depth += 1,
            ')' if !in_quote => depth = depth.saturating_sub(1),
            ',' if !in_quote && depth == 0 => return None,
            '=' if !in_quote && depth == 0 => return Some(i),
            _ => {}
        }
    }
    None
}

/// Split a value string on top-level commas, respecting double quotes and
/// parenthesis nesting (the latter matters for logical `AND`/`OR`/`NOT` rules).
/// Each returned token is trimmed.
pub(crate) fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth: i32 = 0;
    let mut in_quote = false;
    let mut start = 0usize;
    for (i, c) in s.char_indices() {
        match c {
            '"' => in_quote = !in_quote,
            '(' if !in_quote => depth += 1,
            ')' if !in_quote => depth = depth.saturating_sub(1),
            ',' if !in_quote && depth == 0 => {
                out.push(s[start..i].trim().to_string());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(s[start..].trim().to_string());
    out
}

/// Split a single token into `key=value` if it contains a top-level `=`
/// (respecting double quotes). Returns `None` for bare flag tokens.
pub(crate) fn split_param(token: &str) -> Option<(String, String)> {
    let mut in_quote = false;
    for (i, c) in token.char_indices() {
        match c {
            '"' => in_quote = !in_quote,
            '=' if !in_quote => {
                return Some((
                    token[..i].trim().to_string(),
                    token[i + 1..].trim().to_string(),
                ));
            }
            _ => {}
        }
    }
    None
}

/// Parse a `#!` directive line (the argument is the trimmed line, starting with
/// `#!`). Returns the interpreted [`Directive`] plus an optional
/// [`RequirementError`] when a `#!REQUIREMENT` expression failed to parse (in
/// which case the directive falls back to [`Directive::Other`]).
pub(crate) fn parse_directive(trimmed: &str) -> (Directive, Option<RequirementError>) {
    debug_assert!(trimmed.starts_with("#!"));
    let body = &trimmed[2..];
    let kw_end = body
        .find(|c: char| c.is_whitespace() || c == '=' || c == ':')
        .unwrap_or(body.len());
    let keyword = &body[..kw_end];
    let rest_full = &body[kw_end..];
    let upper = keyword.to_ascii_uppercase();

    match upper.as_str() {
        "MANAGED-CONFIG" => (
            Directive::ManagedConfig {
                params: rest_full.trim().to_string(),
            },
            None,
        ),
        "INCLUDE" => {
            let rest = rest_full.trim_start_matches([':', '=', ' ', '\t']);
            let targets = rest
                .split(',')
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .collect();
            (Directive::Include { targets }, None)
        }
        "REQUIREMENT" => {
            let expr = rest_full.trim_start().trim_start_matches([':', '=']).trim();
            match Requirement::parse(expr) {
                Ok(req) => (Directive::Requirement(req), None),
                Err(e) => (
                    Directive::Other {
                        keyword: keyword.to_string(),
                        rest: expr.to_string(),
                    },
                    Some(e),
                ),
            }
        }
        "IOS-ONLY" => (Directive::PlatformOnly(Platform::Ios), None),
        "MACOS-ONLY" => (Directive::PlatformOnly(Platform::Macos), None),
        "TVOS-ONLY" => (Directive::PlatformOnly(Platform::Tvos), None),
        _ => {
            let trimmed_rest = rest_full.trim_start();
            if let Some(value) = trimmed_rest.strip_prefix('=') {
                (
                    Directive::Meta {
                        key: keyword.to_string(),
                        value: value.trim().to_string(),
                    },
                    None,
                )
            } else {
                (
                    Directive::Other {
                        keyword: keyword.to_string(),
                        rest: rest_full.trim().to_string(),
                    },
                    None,
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_lines_records_terminators() {
        assert_eq!(split_lines(""), Vec::<Line>::new());
        assert_eq!(split_lines("a"), vec![("a", Eol::None)]);
        assert_eq!(split_lines("a\n"), vec![("a", Eol::Lf)]);
        assert_eq!(split_lines("a\r\n"), vec![("a", Eol::Crlf)]);
        assert_eq!(split_lines("a\nb"), vec![("a", Eol::Lf), ("b", Eol::None)]);
        assert_eq!(split_lines("\n\n"), vec![("", Eol::Lf), ("", Eol::Lf)]);
    }

    #[test]
    fn inline_comment_space_rule() {
        assert_eq!(find_inline_comment("a=b#c"), None);
        assert_eq!(find_inline_comment("a # c"), Some(2));
        assert_eq!(find_inline_comment("a ; c"), Some(2));
        assert_eq!(find_inline_comment("http://x"), None);
        assert_eq!(find_inline_comment("a // c"), Some(2));
        assert_eq!(find_inline_comment("\"a # b\""), None); // inside quotes
    }

    #[test]
    fn kv_split_only_before_first_comma() {
        assert_eq!(find_kv_split("k = v"), Some(2));
        assert_eq!(find_kv_split("DOMAIN, x, y"), None);
        assert_eq!(find_kv_split("k = a=b, c"), Some(2));
    }

    #[test]
    fn split_args_respects_quotes_and_parens() {
        assert_eq!(split_args("a, b, c"), vec!["a", "b", "c"]);
        assert_eq!(split_args("AND, (x, y), z"), vec!["AND", "(x, y)", "z"]);
        assert_eq!(split_args("\"a, b\", c"), vec!["\"a, b\"", "c"]);
    }

    #[test]
    fn param_split() {
        assert_eq!(
            split_param("password=secret"),
            Some(("password".to_string(), "secret".to_string()))
        );
        assert_eq!(split_param("no-resolve"), None);
    }
}

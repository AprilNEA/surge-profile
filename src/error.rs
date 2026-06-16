//! Error, warning and source-location types.

use core::fmt;

pub use crate::requirement::RequirementError;

/// A location in the source text.
///
/// Only a 1-based line number is tracked; this is sufficient for the
/// line-oriented Surge format and keeps the model small. A line number of `0`
/// denotes a node that was constructed programmatically rather than parsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Span {
    /// 1-based line number, or `0` for synthesized nodes.
    pub line: usize,
}

impl Span {
    /// Create a span for the given 1-based line number.
    pub fn new(line: usize) -> Self {
        Self { line }
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 {
            f.write_str("<synthetic>")
        } else {
            write!(f, "line {}", self.line)
        }
    }
}

/// A hard parse error.
///
/// The structural parser ([`Profile::parse`](crate::Profile::parse)) is
/// deliberately almost infallible; these variants only arise for genuinely
/// malformed structure. Use [`Profile::parse_lenient`](crate::Profile::parse_lenient)
/// to turn them into [`Warning`]s instead.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ParseError {
    /// A line opened a section with `[` but never closed it with `]`.
    BadSectionHeader {
        /// 1-based line number.
        line: usize,
    },
    /// A `#!REQUIREMENT` directive carried an expression that failed to parse.
    BadRequirement {
        /// 1-based line number.
        line: usize,
        /// The underlying expression error.
        source: RequirementError,
    },
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::BadSectionHeader { line } => {
                write!(f, "line {line}: malformed section header (missing `]`)")
            }
            ParseError::BadRequirement { line, source } => {
                write!(f, "line {line}: invalid REQUIREMENT expression: {source}")
            }
        }
    }
}

impl std::error::Error for ParseError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ParseError::BadRequirement { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// A non-fatal problem encountered during lenient parsing or typed-view
/// construction.
///
/// Returned by [`Profile::parse_lenient`](crate::Profile::parse_lenient). The
/// offending line is always preserved in the document model (as a comment or
/// raw [`Entry`](crate::Entry)); the warning merely flags it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Warning {
    /// 1-based line number the warning refers to.
    pub line: usize,
    /// Human-readable description of the problem.
    pub message: String,
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

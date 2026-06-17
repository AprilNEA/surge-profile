//! The `#!REQUIREMENT` expression language: parsing and evaluation.
//!
//! Surge gates configuration lines on a small boolean expression language. The
//! variables are `CORE_VERSION`, `SYSTEM`, `SYSTEM_VERSION`, `DEVICE_MODEL` and
//! `LANGUAGE`; string literals are single-quoted (e.g. `SYSTEM == 'iOS'`).
//!
//! ```
//! use surge_profile::requirement::{Requirement, Env};
//! let req = Requirement::parse("SYSTEM == 'iOS' AND SYSTEM_VERSION >= 14.0").unwrap();
//! let env = Env::new().system("iOS").system_version("15.2");
//! assert!(req.evaluate(&env));
//! ```
//!
//! ## Operators
//! `= == >= => <= =< > < != <>` (comparison), `AND && OR || NOT !` (boolean),
//! and the string operators `BEGINSWITH CONTAINS ENDSWITH LIKE MATCHES`.
//!
//! ## Limitations
//! `LIKE` and `MATCHES` are evaluated with simple glob matching (`*` matches any
//! sequence, `?` any single character). Full regular expressions are not
//! supported (the crate pulls in no regex dependency).

use core::cmp::Ordering;
use core::fmt;

/// An error from parsing a `#!REQUIREMENT` expression.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum RequirementError {
    /// The expression was empty.
    Empty,
    /// Input ended while more tokens were expected.
    UnexpectedEnd,
    /// An unexpected token was found at the given byte position.
    UnexpectedToken {
        /// Byte offset within the expression text.
        pos: usize,
        /// A description of what was found.
        found: String,
    },
    /// A single-quoted string was never closed.
    UnterminatedString {
        /// Byte offset of the opening quote.
        pos: usize,
    },
    /// Trailing tokens remained after a complete expression.
    Trailing {
        /// Byte offset of the first leftover token.
        pos: usize,
    },
}

impl fmt::Display for RequirementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RequirementError::Empty => f.write_str("empty expression"),
            RequirementError::UnexpectedEnd => f.write_str("unexpected end of expression"),
            RequirementError::UnexpectedToken { pos, found } => {
                write!(f, "unexpected token `{found}` at position {pos}")
            }
            RequirementError::UnterminatedString { pos } => {
                write!(f, "unterminated string starting at position {pos}")
            }
            RequirementError::Trailing { pos } => {
                write!(f, "unexpected trailing input at position {pos}")
            }
        }
    }
}

impl std::error::Error for RequirementError {}

/// A comparison operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum CompareOp {
    /// `=` or `==`
    Eq,
    /// `!=` or `<>`
    Ne,
    /// `<`
    Lt,
    /// `<=` or `=<`
    Le,
    /// `>`
    Gt,
    /// `>=` or `=>`
    Ge,
}

/// A string-matching operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum StringOp {
    /// `BEGINSWITH`
    BeginsWith,
    /// `ENDSWITH`
    EndsWith,
    /// `CONTAINS`
    Contains,
    /// `LIKE` (glob)
    Like,
    /// `MATCHES` (glob; see module limitations)
    Matches,
}

/// An operand: a variable reference, a quoted string, or a numeric/version
/// literal.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Operand {
    /// A bareword treated as a variable; if unset in the [`Env`], it evaluates
    /// to its own name (so unquoted literals also work).
    Var(String),
    /// A single-quoted string literal.
    Str(String),
    /// A numeric or dotted-version literal (e.g. `1500`, `14.0.1`).
    Num(String),
}

/// A parsed requirement expression (abstract syntax tree).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Expr {
    /// `a AND b`
    And(Box<Expr>, Box<Expr>),
    /// `a OR b`
    Or(Box<Expr>, Box<Expr>),
    /// `NOT a`
    Not(Box<Expr>),
    /// A comparison such as `CORE_VERSION >= 1500`.
    Compare {
        /// Left operand.
        lhs: Operand,
        /// The operator.
        op: CompareOp,
        /// Right operand.
        rhs: Operand,
    },
    /// A string operation such as `DEVICE_MODEL CONTAINS 'iPhone'`.
    StringOp {
        /// Left operand.
        lhs: Operand,
        /// The operator.
        op: StringOp,
        /// Right operand.
        rhs: Operand,
    },
}

/// A `#!REQUIREMENT` expression: its AST plus the original source text.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Requirement {
    expr: Expr,
    raw: String,
}

impl Requirement {
    /// Parse a requirement expression.
    ///
    /// # Errors
    /// Returns [`RequirementError`] if the expression is empty or malformed.
    pub fn parse(input: &str) -> Result<Requirement, RequirementError> {
        let tokens = lex(input)?;
        if tokens.is_empty() {
            return Err(RequirementError::Empty);
        }
        let mut parser = Parser { tokens, pos: 0 };
        let expr = parser.parse_or()?;
        if parser.pos != parser.tokens.len() {
            return Err(RequirementError::Trailing {
                pos: parser.tokens[parser.pos].pos(),
            });
        }
        Ok(Requirement {
            expr,
            raw: input.to_string(),
        })
    }

    /// Evaluate the expression against an environment.
    ///
    /// Missing variables evaluate to their own name (treated as a literal), and
    /// comparisons fall back to lexicographic order when operands are not both
    /// numeric/version-like.
    pub fn evaluate(&self, env: &Env) -> bool {
        eval(&self.expr, env)
    }

    /// The parsed AST.
    pub fn expr(&self) -> &Expr {
        &self.expr
    }

    /// The original expression text.
    pub fn as_str(&self) -> &str {
        &self.raw
    }
}

impl fmt::Display for Requirement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.raw)
    }
}

impl core::str::FromStr for Requirement {
    type Err = RequirementError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Requirement::parse(s)
    }
}

impl TryFrom<&str> for Requirement {
    type Error = RequirementError;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        Requirement::parse(s)
    }
}

impl AsRef<str> for Requirement {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

/// An environment of variable bindings used to [`evaluate`](Requirement::evaluate)
/// a requirement. Variable lookup is case-insensitive.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Env {
    vars: Vec<(String, String)>,
}

impl Env {
    /// Create an empty environment.
    pub fn new() -> Self {
        Env::default()
    }

    /// Set a variable (builder style), replacing any existing binding.
    pub fn set(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.insert(key, value);
        self
    }

    /// Set a variable in place, replacing any existing binding.
    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();
        if let Some(slot) = self
            .vars
            .iter_mut()
            .find(|(k, _)| k.eq_ignore_ascii_case(&key))
        {
            slot.1 = value;
        } else {
            self.vars.push((key, value));
        }
    }

    /// Look up a variable (case-insensitive).
    pub fn get(&self, key: &str) -> Option<&str> {
        self.vars
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }

    /// Set `CORE_VERSION` (builder style).
    pub fn core_version(self, v: impl Into<String>) -> Self {
        self.set("CORE_VERSION", v)
    }
    /// Set `SYSTEM` (builder style).
    pub fn system(self, v: impl Into<String>) -> Self {
        self.set("SYSTEM", v)
    }
    /// Set `SYSTEM_VERSION` (builder style).
    pub fn system_version(self, v: impl Into<String>) -> Self {
        self.set("SYSTEM_VERSION", v)
    }
    /// Set `DEVICE_MODEL` (builder style).
    pub fn device_model(self, v: impl Into<String>) -> Self {
        self.set("DEVICE_MODEL", v)
    }
    /// Set `LANGUAGE` (builder style).
    pub fn language(self, v: impl Into<String>) -> Self {
        self.set("LANGUAGE", v)
    }
}

// ---------------------------------------------------------------------------
// Lexer
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Not,
    BeginsWith,
    EndsWith,
    Contains,
    Like,
    Matches,
    LParen,
    RParen,
}

#[derive(Debug, Clone)]
enum Token {
    Word(String, usize),
    Str(String, usize),
    Op(Op, usize),
}

impl Token {
    fn pos(&self) -> usize {
        match self {
            Token::Word(_, p) | Token::Str(_, p) | Token::Op(_, p) => *p,
        }
    }
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '.' || c == '-' || c == '+'
}

fn lex(input: &str) -> Result<Vec<Token>, RequirementError> {
    let chars: Vec<char> = input.chars().collect();
    // Byte offset of each char, for accurate error positions.
    let offsets: Vec<usize> = input.char_indices().map(|(i, _)| i).collect();
    let byte_at = |i: usize| offsets.get(i).copied().unwrap_or(input.len());

    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        let pos = byte_at(i);
        match c {
            '(' => {
                tokens.push(Token::Op(Op::LParen, pos));
                i += 1;
            }
            ')' => {
                tokens.push(Token::Op(Op::RParen, pos));
                i += 1;
            }
            '\'' => {
                let start = pos;
                i += 1;
                let mut buf = String::new();
                while i < chars.len() && chars[i] != '\'' {
                    buf.push(chars[i]);
                    i += 1;
                }
                if i >= chars.len() {
                    return Err(RequirementError::UnterminatedString { pos: start });
                }
                i += 1; // closing quote
                tokens.push(Token::Str(buf, start));
            }
            '&' => {
                if chars.get(i + 1) == Some(&'&') {
                    tokens.push(Token::Op(Op::And, pos));
                    i += 2;
                } else {
                    return Err(RequirementError::UnexpectedToken {
                        pos,
                        found: "&".to_string(),
                    });
                }
            }
            '|' => {
                if chars.get(i + 1) == Some(&'|') {
                    tokens.push(Token::Op(Op::Or, pos));
                    i += 2;
                } else {
                    return Err(RequirementError::UnexpectedToken {
                        pos,
                        found: "|".to_string(),
                    });
                }
            }
            '!' => {
                if chars.get(i + 1) == Some(&'=') {
                    tokens.push(Token::Op(Op::Ne, pos));
                    i += 2;
                } else {
                    tokens.push(Token::Op(Op::Not, pos));
                    i += 1;
                }
            }
            '=' => match chars.get(i + 1) {
                Some('=') => {
                    tokens.push(Token::Op(Op::Eq, pos));
                    i += 2;
                }
                Some('>') => {
                    tokens.push(Token::Op(Op::Ge, pos));
                    i += 2;
                }
                Some('<') => {
                    tokens.push(Token::Op(Op::Le, pos));
                    i += 2;
                }
                _ => {
                    tokens.push(Token::Op(Op::Eq, pos));
                    i += 1;
                }
            },
            '>' => {
                if chars.get(i + 1) == Some(&'=') {
                    tokens.push(Token::Op(Op::Ge, pos));
                    i += 2;
                } else {
                    tokens.push(Token::Op(Op::Gt, pos));
                    i += 1;
                }
            }
            '<' => match chars.get(i + 1) {
                Some('=') => {
                    tokens.push(Token::Op(Op::Le, pos));
                    i += 2;
                }
                Some('>') => {
                    tokens.push(Token::Op(Op::Ne, pos));
                    i += 2;
                }
                _ => {
                    tokens.push(Token::Op(Op::Lt, pos));
                    i += 1;
                }
            },
            _ if is_word_char(c) => {
                let start = pos;
                let mut buf = String::new();
                while i < chars.len() && is_word_char(chars[i]) {
                    buf.push(chars[i]);
                    i += 1;
                }
                match buf.to_ascii_uppercase().as_str() {
                    "AND" => tokens.push(Token::Op(Op::And, start)),
                    "OR" => tokens.push(Token::Op(Op::Or, start)),
                    "NOT" => tokens.push(Token::Op(Op::Not, start)),
                    "BEGINSWITH" => tokens.push(Token::Op(Op::BeginsWith, start)),
                    "ENDSWITH" => tokens.push(Token::Op(Op::EndsWith, start)),
                    "CONTAINS" => tokens.push(Token::Op(Op::Contains, start)),
                    "LIKE" => tokens.push(Token::Op(Op::Like, start)),
                    "MATCHES" => tokens.push(Token::Op(Op::Matches, start)),
                    _ => tokens.push(Token::Word(buf, start)),
                }
            }
            _ => {
                return Err(RequirementError::UnexpectedToken {
                    pos,
                    found: c.to_string(),
                });
            }
        }
    }
    Ok(tokens)
}

// ---------------------------------------------------------------------------
// Parser (recursive descent: OR < AND < NOT < comparison/primary)
// ---------------------------------------------------------------------------

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek_op(&self) -> Option<Op> {
        match self.tokens.get(self.pos) {
            Some(Token::Op(op, _)) => Some(*op),
            _ => None,
        }
    }

    fn parse_or(&mut self) -> Result<Expr, RequirementError> {
        let mut left = self.parse_and()?;
        while self.peek_op() == Some(Op::Or) {
            self.pos += 1;
            let right = self.parse_and()?;
            left = Expr::Or(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, RequirementError> {
        let mut left = self.parse_not()?;
        while self.peek_op() == Some(Op::And) {
            self.pos += 1;
            let right = self.parse_not()?;
            left = Expr::And(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_not(&mut self) -> Result<Expr, RequirementError> {
        if self.peek_op() == Some(Op::Not) {
            self.pos += 1;
            Ok(Expr::Not(Box::new(self.parse_not()?)))
        } else {
            self.parse_primary()
        }
    }

    fn parse_primary(&mut self) -> Result<Expr, RequirementError> {
        if self.peek_op() == Some(Op::LParen) {
            self.pos += 1;
            let expr = self.parse_or()?;
            match self.tokens.get(self.pos) {
                Some(Token::Op(Op::RParen, _)) => {
                    self.pos += 1;
                    return Ok(expr);
                }
                Some(tok) => {
                    return Err(RequirementError::UnexpectedToken {
                        pos: tok.pos(),
                        found: "expected `)`".to_string(),
                    });
                }
                None => return Err(RequirementError::UnexpectedEnd),
            }
        }

        let lhs = self.parse_operand()?;
        let op = match self.tokens.get(self.pos) {
            Some(Token::Op(op, _)) => *op,
            Some(tok) => {
                return Err(RequirementError::UnexpectedToken {
                    pos: tok.pos(),
                    found: "expected an operator".to_string(),
                })
            }
            None => return Err(RequirementError::UnexpectedEnd),
        };
        self.pos += 1;
        let rhs = self.parse_operand()?;
        build_binary(lhs, op, rhs, self.pos)
    }

    fn parse_operand(&mut self) -> Result<Operand, RequirementError> {
        match self.tokens.get(self.pos) {
            Some(Token::Word(w, _)) => {
                let w = w.clone();
                self.pos += 1;
                if parse_version(&w).is_some() {
                    Ok(Operand::Num(w))
                } else {
                    Ok(Operand::Var(w))
                }
            }
            Some(Token::Str(s, _)) => {
                let s = s.clone();
                self.pos += 1;
                Ok(Operand::Str(s))
            }
            Some(Token::Op(_, pos)) => Err(RequirementError::UnexpectedToken {
                pos: *pos,
                found: "expected an operand".to_string(),
            }),
            None => Err(RequirementError::UnexpectedEnd),
        }
    }
}

fn build_binary(lhs: Operand, op: Op, rhs: Operand, pos: usize) -> Result<Expr, RequirementError> {
    let cmp = |op| {
        Ok(Expr::Compare {
            lhs: lhs.clone(),
            op,
            rhs: rhs.clone(),
        })
    };
    let sop = |op| {
        Ok(Expr::StringOp {
            lhs: lhs.clone(),
            op,
            rhs: rhs.clone(),
        })
    };
    match op {
        Op::Eq => cmp(CompareOp::Eq),
        Op::Ne => cmp(CompareOp::Ne),
        Op::Lt => cmp(CompareOp::Lt),
        Op::Le => cmp(CompareOp::Le),
        Op::Gt => cmp(CompareOp::Gt),
        Op::Ge => cmp(CompareOp::Ge),
        Op::BeginsWith => sop(StringOp::BeginsWith),
        Op::EndsWith => sop(StringOp::EndsWith),
        Op::Contains => sop(StringOp::Contains),
        Op::Like => sop(StringOp::Like),
        Op::Matches => sop(StringOp::Matches),
        Op::And | Op::Or | Op::Not | Op::LParen | Op::RParen => {
            Err(RequirementError::UnexpectedToken {
                pos,
                found: "expected a comparison or string operator".to_string(),
            })
        }
    }
}

// ---------------------------------------------------------------------------
// Evaluation
// ---------------------------------------------------------------------------

fn eval(expr: &Expr, env: &Env) -> bool {
    match expr {
        Expr::And(a, b) => eval(a, env) && eval(b, env),
        Expr::Or(a, b) => eval(a, env) || eval(b, env),
        Expr::Not(a) => !eval(a, env),
        Expr::Compare { lhs, op, rhs } => {
            let a = resolve(lhs, env);
            let b = resolve(rhs, env);
            let ord = cmp_values(&a, &b);
            match op {
                CompareOp::Eq => ord == Ordering::Equal,
                CompareOp::Ne => ord != Ordering::Equal,
                CompareOp::Lt => ord == Ordering::Less,
                CompareOp::Le => ord != Ordering::Greater,
                CompareOp::Gt => ord == Ordering::Greater,
                CompareOp::Ge => ord != Ordering::Less,
            }
        }
        Expr::StringOp { lhs, op, rhs } => {
            let a = resolve(lhs, env);
            let b = resolve(rhs, env);
            match op {
                StringOp::BeginsWith => a.starts_with(&b),
                StringOp::EndsWith => a.ends_with(&b),
                StringOp::Contains => a.contains(&b),
                StringOp::Like | StringOp::Matches => glob_match(&b, &a),
            }
        }
    }
}

fn resolve(operand: &Operand, env: &Env) -> String {
    match operand {
        Operand::Str(s) => s.clone(),
        Operand::Num(n) => n.clone(),
        Operand::Var(v) => env.get(v).map(str::to_string).unwrap_or_else(|| v.clone()),
    }
}

fn parse_version(s: &str) -> Option<Vec<u64>> {
    if s.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    for part in s.split('.') {
        if part.is_empty() {
            return None;
        }
        parts.push(part.parse::<u64>().ok()?);
    }
    Some(parts)
}

fn cmp_values(a: &str, b: &str) -> Ordering {
    if let (Some(va), Some(vb)) = (parse_version(a), parse_version(b)) {
        let n = va.len().max(vb.len());
        for i in 0..n {
            let x = va.get(i).copied().unwrap_or(0);
            let y = vb.get(i).copied().unwrap_or(0);
            match x.cmp(&y) {
                Ordering::Equal => continue,
                other => return other,
            }
        }
        Ordering::Equal
    } else {
        a.cmp(b)
    }
}

/// Glob matcher supporting `*` (any sequence) and `?` (any single character).
fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star: Option<usize> = None;
    let mut mark = 0usize;
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_ordering() {
        assert_eq!(cmp_values("1500", "1500"), Ordering::Equal);
        assert_eq!(cmp_values("1501", "1500"), Ordering::Greater);
        assert_eq!(cmp_values("14.0", "14.0.1"), Ordering::Less);
        assert_eq!(cmp_values("14.2", "14.10"), Ordering::Less);
        // Non-numeric falls back to lexicographic.
        assert_eq!(cmp_values("iOS", "macOS"), Ordering::Less);
    }

    #[test]
    fn glob() {
        assert!(glob_match("en-*", "en-US"));
        assert!(glob_match("iPhone??,?", "iPhone15,2"));
        assert!(glob_match("*", ""));
        assert!(glob_match("a*c", "abbbc"));
        assert!(!glob_match("a*c", "abbb"));
        assert!(glob_match("?", "x"));
        assert!(!glob_match("?", "xx"));
    }

    #[test]
    fn lex_aliases() {
        // `=>` and `=<` are accepted aliases for `>=` and `<=`.
        let toks = lex("a => 1").unwrap();
        assert!(matches!(toks[1], Token::Op(Op::Ge, _)));
        let toks = lex("a =< 1").unwrap();
        assert!(matches!(toks[1], Token::Op(Op::Le, _)));
    }
}

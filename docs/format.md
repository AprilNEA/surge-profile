# Surge profile format notes

The Surge profile format has **no official specification**. The notes below are
distilled from the [Surge manual](https://manual.nssurge.com/) and from
real-world configurations, and describe how `surge-profile` models each
construct. Treat this as a living document — extend it as the corpus grows.

## Overall structure

Text is divided into sections by `[Section]` headers. Sections fall into two
broad shapes:

- **Scalar sections** (`[General]`, `[Replica]`, `[MITM]`): `key = value` lines.
- **List sections** (`[Proxy]`, `[Proxy Group]`, `[Rule]`, `[Host]`,
  `[URL Rewrite]`, `[Header Rewrite]`, `[Body Rewrite]`, `[Script]`):
  comma-separated lines.

Anything before the first header (a `#!MANAGED-CONFIG` line, top-of-file
comments) is the **preamble**.

## Line shapes

There are three line shapes; recognizing them is most of the parser:

1. **`key = value`** — scalar assignment, e.g.
   `dns-server = 223.5.5.5, 119.29.29.29` (note the comma *inside* the value).
2. **`name = type, args...`** — a named, typed entry (`[Proxy]`,
   `[Proxy Group]`), e.g.
   `MyProxy = ss, example.com, 8388, encrypt-method=aes-256-gcm, password=xxxx`.
3. **`type, args...`** — a keyless typed line (`[Rule]`), e.g.
   `DOMAIN-SUFFIX, google.com, PROXY, no-resolve`.

`surge-profile` distinguishes shape 1/2 from shape 3 with one rule: the line has
a key **iff** a top-level `=` occurs *before* the first top-level comma. Inside
shapes 1 and 2 the comma list often ends with inline `key=value` parameters
(`password=xxxx`, `tolerance=100`), split out by the typed layer.

## Ordering

In ordered sections (`[Rule]`) line order is semantic — the first matching rule
wins. In unordered sections (`[General]`) order is irrelevant. The document
model preserves order regardless.

## Comments

Full-line comments start with `#`, `;` or `//`. Inline comments use the same
delimiters, with one easy-to-miss lexical rule: **the delimiter must be preceded
by whitespace** to count as a comment. Therefore:

- `password=ab#cd` — the `#` is a literal.
- `dns-server = 8.8.8.8 # note` — the `#` starts a comment.
- `url = http://x/y` — the `//` is a literal (preceded by `:`).

Delimiters inside double quotes are also literal (relevant for
`[Header Rewrite]`). `surge-profile` implements all of this in
`find_inline_comment`.

## `#!` directives

Lines beginning with `#!` look like comments but carry meaning:

- `#!MANAGED-CONFIG <url> [interval=..] [strict=..]` — managed-profile header.
- `#!include a.dconf, b.dconf` / `#!include https://.../managed.conf` — split /
  linked profiles.
- `#!REQUIREMENT <expr>` — a line-level condition (see below).
- `#!IOS-ONLY` / `#!MACOS-ONLY` / `#!TVOS-ONLY` — platform shorthands.
- `#!name=`, `#!desc=`, `#!system=`, ... — module metadata headers.

These map to the [`Directive`](../src/document.rs) enum. **No I/O is performed**
for `#!include` / `#!MANAGED-CONFIG`; they are recorded for the caller to
resolve.

## `#!REQUIREMENT` expression language

A small boolean language:

- **Variables**: `CORE_VERSION`, `SYSTEM`, `SYSTEM_VERSION`, `DEVICE_MODEL`,
  `LANGUAGE`.
- **Comparison**: `= == >= => <= =< > < != <>`.
- **Boolean**: `AND && OR || NOT !`.
- **String**: `BEGINSWITH CONTAINS ENDSWITH LIKE MATCHES`.
- **Literals**: single-quoted strings (`'macOS'`), numbers and dotted versions.

Precedence (loosest to tightest): `OR` < `AND` < `NOT` < comparison/string-op.
Comparisons between dotted-version/integer operands compare component-wise;
otherwise they compare lexicographically. `LIKE`/`MATCHES` use glob matching
(`*`, `?`); full regular expressions are out of scope for the dependency-free
build. See the [`requirement`](../src/requirement.rs) module.

## Boundary cases the parser must handle

(All covered by the test suite.)

- Values containing `=`, `,`, `#`, `:` (URLs, base64 passwords, `server:port`).
- Double-quoted values; surrounding-whitespace trimming.
- `\r\n` line endings and a leading BOM.
- Empty sections; a file with no trailing newline.
- Repeated section headers — merged by append order, not last-wins.
- Unknown sections / rule kinds / proxy kinds — preserved, never dropped.

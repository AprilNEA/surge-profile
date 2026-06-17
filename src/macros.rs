//! Internal glue for the strum-backed kind enums.
//!
//! `strum` is the single source of truth for the token ⇄ variant mapping: each
//! variant carries `#[strum(serialize = "...")]`, and the derives generate
//! [`FromStr`](core::str::FromStr), an infallible `From<&str>` (thanks to the
//! `#[strum(default)]` fallback), [`Display`](core::fmt::Display) and
//! [`AsRef<str>`](AsRef). [`token_conversions!`] only adds the conveniences
//! strum does *not* generate — the inherent `parse`/`as_str` methods,
//! `From<String>`, and `PartialEq<str>`/`PartialEq<&str>` — each delegating to
//! the strum-derived impls.

/// Generate the inherent `parse`/`as_str` methods and the `From<String>` /
/// `PartialEq` string conversions for a strum-backed kind enum that has an
/// `Other(String)` fallback variant.
macro_rules! token_conversions {
    ($Name:ident) => {
        impl $Name {
            /// Interpret a token, using the `Other` fallback for unrecognized
            /// input. Never fails.
            pub fn parse(token: &str) -> Self {
                <Self as ::core::str::FromStr>::from_str(token)
                    .unwrap_or_else(|_| $Name::Other(token.to_string()))
            }

            /// The canonical string representation of this value.
            pub fn as_str(&self) -> &str {
                // strum's `AsRefStr` returns the variant name ("Other") for the
                // `default` variant, so special-case it; known variants borrow
                // their canonical token from the strum-derived `AsRef<str>`.
                match self {
                    $Name::Other(inner) => inner.as_str(),
                    known => <Self as ::core::convert::AsRef<str>>::as_ref(known),
                }
            }
        }

        impl ::core::convert::From<::std::string::String> for $Name {
            fn from(s: ::std::string::String) -> Self {
                $Name::parse(&s)
            }
        }

        impl ::core::cmp::PartialEq<str> for $Name {
            fn eq(&self, other: &str) -> bool {
                self.as_str() == other
            }
        }

        impl ::core::cmp::PartialEq<&str> for $Name {
            fn eq(&self, other: &&str) -> bool {
                self.as_str() == *other
            }
        }
    };
}

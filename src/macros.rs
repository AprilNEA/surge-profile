//! Internal macro support shared by the "string-backed" kind enums.
//!
//! [`str_enum!`] generates an enum with a string canonical form for each
//! variant plus an `Other(String)` fallback, and derives the full conversion
//! surface from a single token table: `parse`/`as_str`, `From<&str>`/
//! `From<String>`/`FromStr`, `AsRef<str>`, `Display`, and `PartialEq<str>`/
//! `PartialEq<&str>`. This is the dependency-free alternative to `strum` —
//! one source of truth, zero proc-macro dependencies.

/// Compare two tokens, optionally ASCII-case-insensitively.
pub(crate) fn str_eq(case_insensitive: bool, a: &str, b: &str) -> bool {
    if case_insensitive {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

/// Define a string-backed enum with an `Other(String)` fallback and its full
/// conversion surface, from a single `Variant = "token"` table.
///
/// `case_insensitive: true|false` controls how `parse` matches tokens; the
/// `other:` field is the doc comment for the generated `Other` variant.
macro_rules! str_enum {
    (
        $(#[$enum_meta:meta])*
        $vis:vis enum $Name:ident {
            case_insensitive: $ci:expr,
            other: $other_doc:literal,
            $(
                $(#[$vmeta:meta])*
                $Variant:ident = $lit:literal,
            )+
        }
    ) => {
        $(#[$enum_meta])*
        $vis enum $Name {
            $(
                $(#[$vmeta])*
                $Variant,
            )+
            #[doc = $other_doc]
            Other(::std::string::String),
        }

        impl $Name {
            /// Interpret a token, falling back to `Other` for unrecognized input.
            pub fn parse(token: &str) -> Self {
                $(
                    if $crate::macros::str_eq($ci, token, $lit) {
                        return $Name::$Variant;
                    }
                )+
                $Name::Other(token.to_string())
            }

            /// The canonical string representation of this value.
            pub fn as_str(&self) -> &str {
                match self {
                    $( $Name::$Variant => $lit, )+
                    $Name::Other(s) => s,
                }
            }
        }

        impl ::core::convert::From<&str> for $Name {
            fn from(s: &str) -> Self {
                $Name::parse(s)
            }
        }

        impl ::core::convert::From<::std::string::String> for $Name {
            fn from(s: ::std::string::String) -> Self {
                $Name::parse(&s)
            }
        }

        impl ::core::str::FromStr for $Name {
            type Err = ::core::convert::Infallible;
            fn from_str(s: &str) -> ::core::result::Result<Self, Self::Err> {
                ::core::result::Result::Ok($Name::parse(s))
            }
        }

        impl ::core::convert::AsRef<str> for $Name {
            fn as_ref(&self) -> &str {
                self.as_str()
            }
        }

        impl ::core::fmt::Display for $Name {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                f.write_str(self.as_str())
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

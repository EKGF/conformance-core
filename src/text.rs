//! Text with a rule: the macro behind the small value types of the index.

/// A text that breaks the rule of the type it was meant for.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{value:?} is not a valid {kind}: {rule}")]
pub struct ValueError {
    kind:  &'static str,
    value: String,
    rule:  &'static str,
}

impl ValueError {
    pub(crate) fn new(
        kind: &'static str,
        value: String,
        rule: &'static str,
    ) -> Self {
        Self { kind, value, rule }
    }

    /// The refused text.
    #[must_use]
    pub fn value(&self) -> &str { &self.value }
}

/// Declares a type that holds a text for which `$check` is true.
///
/// `$pattern` is the same rule as a regular expression. It goes into the
/// JSON Schema, and a test compares it with `$check` on the examples.
macro_rules! text_type {
    (
        $(#[$meta:meta])*
        $name:ident, $kind:literal,
        rule: $rule:literal,
        pattern: $pattern:literal,
        check: $check:expr,
        good: [$($good:literal),* $(,)?],
        bad: [$($bad:literal),* $(,)?]
        $(, longest: $longest:literal)? $(,)?
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            /// Checks the rule of this type and keeps the text.
            ///
            /// # Errors
            /// When the text breaks the rule.
            pub fn new(value: impl Into<String>) -> Result<Self, $crate::text::ValueError> {
                let value = value.into();
                let check: fn(&str) -> bool = $check;
                if check(&value) {
                    Ok(Self(value))
                } else {
                    Err($crate::text::ValueError::new($kind, value, $rule))
                }
            }

            /// The text.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = $crate::text::ValueError;
            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl std::str::FromStr for $name {
            type Err = $crate::text::ValueError;
            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Self::new(value)
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }

        #[cfg(test)]
        impl schemars::JsonSchema for $name {
            fn schema_name() -> std::borrow::Cow<'static, str> {
                stringify!($name).into()
            }
            fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
                schemars::json_schema!({
                    "type": "string", "description": $rule, "pattern": $pattern
                    $(, "maxLength": $longest)?
                })
            }
        }

        #[cfg(test)]
        impl $crate::text::Examples for $name {
            const PATTERN: &'static str = $pattern;
            const GOOD: &'static [&'static str] = &[$($good),*];
            const BAD: &'static [&'static str] = &[$($bad),*];
        }
    };
}
pub(crate) use text_type;

/// Examples that the rule and the pattern of a text type must agree on.
#[cfg(test)]
pub(crate) trait Examples: std::str::FromStr {
    const PATTERN: &'static str;
    const GOOD: &'static [&'static str];
    const BAD: &'static [&'static str];

    fn check() {
        let pattern = regex::Regex::new(Self::PATTERN)
            .expect("the pattern is a regular expression");
        for good in Self::GOOD {
            assert!(
                good.parse::<Self>().is_ok(),
                "the rule refuses {good:?}"
            );
            assert!(
                pattern.is_match(good),
                "the pattern refuses {good:?}"
            );
        }
        for bad in Self::BAD {
            assert!(
                bad.parse::<Self>().is_err(),
                "the rule accepts {bad:?}"
            );
            assert!(
                !pattern.is_match(bad),
                "the pattern accepts {bad:?}"
            );
        }
    }
}

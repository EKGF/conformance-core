//! Fields that may be null but must be there.

use serde::{Deserialize, Deserializer};

/// Reads a value or null. Without this, serde also accepts that the field is
/// missing.
pub(super) fn nullable<'de, D, T>(
    deserializer: D,
) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::deserialize(deserializer)
}

/// Stands for such a field in the JSON Schema: required, and a value or null.
#[cfg(test)]
pub(super) struct Nullable<T>(std::marker::PhantomData<T>);

#[cfg(test)]
impl<T: schemars::JsonSchema> schemars::JsonSchema for Nullable<T> {
    fn inline_schema() -> bool { true }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        format!("Nullable{}", T::schema_name()).into()
    }

    fn json_schema(
        generator: &mut schemars::SchemaGenerator,
    ) -> schemars::Schema {
        let value = generator.subschema_for::<T>();
        schemars::json_schema!({ "anyOf": [value, { "type": "null" }] })
    }
}

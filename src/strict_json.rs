//! JSON parsing that refuses a key repeated inside one object.
// Import the error type - Purpose: Report schema errors
use crate::error_model::{Outcome, ToolError};
// Import the visitor traits - Purpose: Walk the document ourselves
use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
// Import the value types - Purpose: Build the usual value
use serde_json::{Map, Number, Value};

// Define the wrapper type - Purpose: Carry our own parsing rules
struct Strict(Value);

// Define the visitor - Purpose: One method per JSON kind
struct StrictVisitor;

// Implement the visitor - Purpose: Build values and watch keys
impl<'de> Visitor<'de> for StrictVisitor {
    // Name the produced type - Purpose: A plain JSON value
    type Value = Value;
    // Describe what is expected - Purpose: Used in error messages
    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result { formatter.write_str("a JSON value") }
    // Accept a boolean - Purpose: Keep it
    fn visit_bool<E>(self, value: bool) -> Result<Value, E> { Ok(Value::Bool(value)) }
    // Accept a whole number - Purpose: Keep it
    fn visit_i64<E>(self, value: i64) -> Result<Value, E> { Ok(Value::from(value)) }
    // Accept a positive number - Purpose: Keep it
    fn visit_u64<E>(self, value: u64) -> Result<Value, E> { Ok(Value::from(value)) }
    // Accept a decimal number - Purpose: Keep it
    fn visit_f64<E>(self, value: f64) -> Result<Value, E> { Ok(Number::from_f64(value).map(Value::Number).unwrap_or(Value::Null)) }
    // Accept text - Purpose: Keep it
    fn visit_str<E>(self, value: &str) -> Result<Value, E> { Ok(Value::String(value.to_string())) }
    // Accept null - Purpose: Keep it
    fn visit_unit<E>(self) -> Result<Value, E> { Ok(Value::Null) }
    // Accept a list - Purpose: Check every item
    fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        // Start an empty list - Purpose: Collect items
        let mut items = Vec::new();
        // Loop block: take each item - Purpose: Recurse with the same rules
        while let Some(Strict(item)) = access.next_element()? { items.push(item); }
        // Return the list - Purpose: Done
        Ok(Value::Array(items))
    }
    // Accept an object - Purpose: Refuse repeated keys
    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        // Start an empty object - Purpose: Collect pairs
        let mut object = Map::new();
        // Loop block: take each pair - Purpose: Check the key first
        while let Some(key) = access.next_key::<String>()? {
            // Read the value - Purpose: Recurse with the same rules
            let Strict(value) = access.next_value()?;
            // Refuse a repeat - Purpose: Two meanings are unsafe
            if object.insert(key.clone(), value).is_some() { return Err(serde::de::Error::custom(format!("the key \"{key}\" is repeated"))); }
        }
        // Return the object - Purpose: Done
        Ok(Value::Object(object))
    }
}

// Implement parsing for the wrapper - Purpose: Use the visitor
impl<'de> Deserialize<'de> for Strict {
    // Start the walk - Purpose: Any JSON kind
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Strict, D::Error> { deserializer.deserialize_any(StrictVisitor).map(Strict) }
}

// Define a function called strict_json_parse - Purpose: Give a value or a schema error naming line and column
pub fn strict_json_parse(bytes: &[u8]) -> Outcome<Value> {
    // Parse and map the error - Purpose: The parser also limits nesting depth
    serde_json::from_slice::<Strict>(bytes).map(|strict| strict.0).map_err(|problem| ToolError::tool_error_schema(&format!("the JSON document is not acceptable: {problem}")))
}

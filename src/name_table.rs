//! The name table: loading, checking and signature verification.
// Import the date type - Purpose: Check retirement dates
use crate::calendar_date::CalendarDate;
// Import the error type - Purpose: Report table problems
use crate::error_model::{Outcome, ToolError};
// Import the strict parser - Purpose: Refuse repeated keys
use crate::strict_json::strict_json_parse;
// Import signature verification - Purpose: Guard against an altered table
use ed25519_dalek::{Signature, VerifyingKey};
// Import the reading traits - Purpose: Fill the structures from JSON
use serde::Deserialize;

// Name the size limit - Purpose: Refuse a huge table
pub const MAXIMUM_TABLE_BYTES: u64 = 4 * 1024 * 1024;
// Name the entry limit - Purpose: Bound matching work
const MAXIMUM_ENTRIES: usize = 20_000;

// Derive helpers - Purpose: Read, copy and compare kinds
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
// Write kinds in snake case - Purpose: Match the file format
#[serde(rename_all = "snake_case")]
// Define the change kinds - Purpose: What happened to the old name
pub enum ChangeKind {
    // A new name - Purpose: Same service
    Renamed,
    // Gone - Purpose: No direct successor needed
    Retired,
    // A command swapped for another - Purpose: Tools and commands
    CommandReplaced,
}

// Derive helpers - Purpose: Read and copy entries
#[derive(Debug, Clone, Deserialize)]
// Refuse unknown fields - Purpose: A misspelled field must not be ignored
#[serde(deny_unknown_fields)]
// Define one table entry - Purpose: One old name and its story
pub struct NameEntry {
    // Stable label - Purpose: Findings point back to it
    pub entry_identifier: String,
    // The old name - Purpose: What is searched for
    pub old_name: String,
    // The new name - Purpose: Current wording
    #[serde(default)]
    // Store it when given - Purpose: Retired entries may lack one
    pub new_name: Option<String>,
    // The kind of change - Purpose: Shown in reports
    pub change_kind: ChangeKind,
    // The date of the change - Purpose: Past or announced
    pub retirement_date: String,
    // Advice text - Purpose: Shown instead of the new name
    #[serde(default)]
    // Store it when given - Purpose: Optional
    pub replacement: Option<String>,
    // The source address - Purpose: Every verdict has a source
    pub source_link: String,
    // The provider - Purpose: Information only
    #[serde(default)]
    // Store it when given - Purpose: Optional
    pub provider: Option<String>,
    // Case switch - Purpose: Match any capitals
    #[serde(default)]
    // Store the switch - Purpose: Default off
    pub ignore_letter_case: bool,
    // Ambiguity switch - Purpose: Several meanings
    #[serde(default)]
    // Store the switch - Purpose: Default off
    pub ambiguous: bool,
    // Correct longer phrases - Purpose: Prevent false reports
    #[serde(default)]
    // Store the phrases - Purpose: Default none
    pub allowed_phrases: Vec<String>,
    // Free note - Purpose: For maintainers
    #[serde(default)]
    // Store it when given - Purpose: Optional
    pub note: Option<String>,
}

// Derive helpers - Purpose: Read and copy the table
#[derive(Debug, Clone, Deserialize)]
// Refuse unknown fields - Purpose: Strict format
#[serde(deny_unknown_fields)]
// Define the table - Purpose: Version, date and entries
pub struct NameTable {
    // Format version - Purpose: Only 1 exists
    pub schema_version: u32,
    // The owner's version label - Purpose: Printed in reports
    pub table_version: String,
    // The date the table was checked - Purpose: Printed in reports
    pub as_of_date: String,
    // The entries - Purpose: The names
    pub entries: Vec<NameEntry>,
}

// Define a function called normalize_name - Purpose: Single spaces, as the matcher sees text
pub fn normalize_name(name: &str) -> String {
    // Join the words with one space - Purpose: Same rule for names and lines
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

// Define a function called name_table_parse - Purpose: Give a checked table or a schema error
pub fn name_table_parse(bytes: &[u8]) -> Outcome<NameTable> {
    // Refuse a huge file - Purpose: Bound memory
    if bytes.len() as u64 > MAXIMUM_TABLE_BYTES { return Err(ToolError::tool_error_schema("the table is larger than 4 mebibytes")); }
    // Parse strictly - Purpose: No repeated keys
    let value = strict_json_parse(bytes)?;
    // Fill the structure - Purpose: Types and unknown fields are checked
    let table: NameTable = serde_json::from_value(value).map_err(|problem| ToolError::tool_error_schema(&format!("the table does not match its schema: {problem}")))?;
    // Check the rules that types cannot - Purpose: Poor tables are refused
    name_table_check(&table)?;
    // Return the table - Purpose: Safe to use
    Ok(table)
}

// Define a function called name_table_check - Purpose: Apply the written rules of the Specification
fn name_table_check(table: &NameTable) -> Outcome<()> {
    // Make the refusal helper - Purpose: One message shape
    let refuse = |message: String| Err(ToolError::tool_error_schema(&message));
    // Check the version - Purpose: Only 1 is understood
    if table.schema_version != 1 { return refuse("schema_version must be 1".into()); }
    // Check the label and date - Purpose: Reports print them
    if table.table_version.trim().is_empty() || CalendarDate::calendar_date_parse(&table.as_of_date).is_none() { return refuse("table_version must not be empty and as_of_date must be a real date".into()); }
    // Check the count - Purpose: Bound work
    if table.entries.is_empty() || table.entries.len() > MAXIMUM_ENTRIES { return refuse("entries must hold between 1 and 20000 items".into()); }
    // Remember labels - Purpose: They must be unique
    let mut labels = std::collections::BTreeSet::new();
    // Remember old names and ambiguity - Purpose: Sharing needs ambiguity
    let mut old_names = std::collections::BTreeMap::new();
    // Loop block: check every entry - Purpose: Name the first poor one
    for entry in &table.entries {
        // Take the label - Purpose: Used in messages
        let label = &entry.entry_identifier;
        // Check the label - Purpose: Unique and not empty
        if label.trim().is_empty() || !labels.insert(label.clone()) { return refuse(format!("entry_identifier \"{label}\" is empty or repeated")); }
        // Gather the names - Purpose: None may be blank or huge
        let names = std::iter::once(&entry.old_name).chain(entry.new_name.iter()).chain(entry.allowed_phrases.iter());
        // Loop block: check each name - Purpose: A blank name would match everywhere
        for name in names {
            // Refuse blank or very long names - Purpose: Bound and sanity
            if normalize_name(name).is_empty() || name.len() > 300 { return refuse(format!("entry \"{label}\" has an empty or overlong name")); }
        }
        // Require a new name where it matters - Purpose: Renames need a target
        if entry.change_kind != ChangeKind::Retired && entry.new_name.is_none() { return refuse(format!("entry \"{label}\" needs new_name")); }
        // Refuse a rename to itself - Purpose: It would report nothing
        if entry.new_name.as_deref().map(normalize_name) == Some(normalize_name(&entry.old_name)) { return refuse(format!("entry \"{label}\" has the same old and new name")); }
        // Check the date - Purpose: Must be a real day
        if CalendarDate::calendar_date_parse(&entry.retirement_date).is_none() { return refuse(format!("entry \"{label}\" has a bad retirement_date")); }
        // Check the source - Purpose: A secure web address with a host
        if !entry.source_link.strip_prefix("https://").is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/') && !rest.contains(char::is_whitespace)) { return refuse(format!("entry \"{label}\" needs an https source_link")); }
        // Check sharing of an old name - Purpose: Both must be ambiguous
        if let Some(earlier) = old_names.insert(normalize_name(&entry.old_name).to_ascii_lowercase(), entry.ambiguous) && !(earlier && entry.ambiguous) { return refuse(format!("entry \"{label}\" shares an old_name, so every sharer must be ambiguous")); }
    }
    // Accept the table - Purpose: All rules hold
    Ok(())
}

// Define a function called decode_hexadecimal - Purpose: Turn hexadecimal text into bytes
fn decode_hexadecimal(text: &str) -> Option<Vec<u8>> {
    // Refuse odd or foreign text - Purpose: Only hexadecimal digits
    if !text.len().is_multiple_of(2) || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) { return None; }
    // Convert each pair - Purpose: Two digits make one byte
    (0..text.len()).step_by(2).map(|index| u8::from_str_radix(&text[index..index + 2], 16).ok()).collect()
}

// Define a function called decode_base64 - Purpose: Read the body of a key file in the common text form
fn decode_base64(text: &str) -> Option<Vec<u8>> {
    // Hold the output and the bit buffer - Purpose: Six bits arrive at a time
    let (mut output, mut buffer, mut bits) = (Vec::new(), 0u32, 0u32);
    // Loop block: take each letter - Purpose: Stop at padding
    for byte in text.bytes().filter(|byte| !byte.is_ascii_whitespace()).take_while(|byte| *byte != b'=') {
        // Find the six bit value - Purpose: The standard alphabet
        let value = match byte { b'A'..=b'Z' => byte - b'A', b'a'..=b'z' => byte - b'a' + 26, b'0'..=b'9' => byte - b'0' + 52, b'+' => 62, b'/' => 63, _ => return None };
        // Add the bits - Purpose: Fill the buffer
        buffer = ((buffer << 6) | u32::from(value)) & 0x00ff_ffff;
        // Count the bits - Purpose: Know when a byte is ready
        bits += 6;
        // Emit a byte when ready - Purpose: Eight bits
        if bits >= 8 { bits -= 8; output.push((buffer >> bits) as u8); }
    }
    // Return the bytes - Purpose: Done
    Some(output)
}

// Define a function called name_table_verify - Purpose: Check an Ed25519 signature over the exact table bytes
pub fn name_table_verify(table: &[u8], key_file: &[u8], signature_file: &[u8]) -> Outcome<()> {
    // Make the refusal - Purpose: One message shape
    let bad = |message: &str| ToolError::tool_error_schema(message);
    // Read the key file as text - Purpose: Hexadecimal or privacy enhanced mail form
    let text = std::str::from_utf8(key_file).map_err(|_| bad("the public key file is not text"))?.trim();
    // Decode the key - Purpose: The text form wraps a fixed twelve byte header
    let key: Option<Vec<u8>> = match text.strip_prefix("-----BEGIN PUBLIC KEY-----").and_then(|rest| rest.strip_suffix("-----END PUBLIC KEY-----")) {
        // Keep the last 32 bytes of a 44 byte structure - Purpose: The Ed25519 form
        Some(body) => decode_base64(body).filter(|bytes| bytes.len() == 44 && bytes.starts_with(&[0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00])).map(|bytes| bytes[12..].to_vec()),
        // Read hexadecimal - Purpose: The short form
        None => decode_hexadecimal(text),
    };
    // Build the key - Purpose: Refuse wrong lengths and bad points
    let key = key.and_then(|bytes| <[u8; 32]>::try_from(bytes).ok()).and_then(|bytes| VerifyingKey::from_bytes(&bytes).ok()).ok_or_else(|| bad("the public key is not a valid Ed25519 key"))?;
    // Read the signature - Purpose: Raw 64 bytes or 128 hexadecimal digits
    let raw = if signature_file.len() == 64 { Some(signature_file.to_vec()) } else { std::str::from_utf8(signature_file).ok().and_then(|text| decode_hexadecimal(text.trim())) };
    // Build the signature - Purpose: Exactly 64 bytes
    let signature = raw.and_then(|bytes| Signature::from_slice(&bytes).ok()).ok_or_else(|| bad("the signature file is not an Ed25519 signature"))?;
    // Verify strictly - Purpose: Refuse weak keys and altered bytes
    key.verify_strict(table, &signature).map_err(|_| bad("the table signature does not verify"))
}

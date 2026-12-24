//! Reading the files under a path, within limits.
// Import the error type - Purpose: Report unreadable input
use crate::error_model::{Outcome, ToolError};
// Import the report piece - Purpose: List skips
use crate::report_writer::Skipped;
// Import the storage door - Purpose: All reading goes through it
use crate::storage_adapter::{ReadResult, StorageAdapter};

// Name the per file limit - Purpose: Bound memory
pub const MAXIMUM_FILE_BYTES: u64 = 5 * 1024 * 1024;
// Name the file count limit - Purpose: Bound work
const MAXIMUM_FILES: usize = 200_000;
// Name the total size limit - Purpose: Bound work
const MAXIMUM_TOTAL_BYTES: u64 = 1024 * 1024 * 1024;

// Define the walk summary - Purpose: Reports show both numbers
pub struct WalkSummary {
    // Files read as text - Purpose: Count
    pub files_scanned: usize,
    // Files not read and why - Purpose: Nothing silent
    pub files_skipped: Vec<Skipped>,
}

// Define a function called document_walker_visit - Purpose: Give each readable text file to the visitor
pub fn document_walker_visit(storage: &dyn StorageAdapter, root: &str, excluded: &[String], table_location: Option<&str>, visit: &mut dyn FnMut(&str, &str) -> Outcome<()>) -> Outcome<WalkSummary> {
    // List the files - Purpose: Sorted by the adapter
    let files = storage.storage_adapter_list(root, excluded)?;
    // Refuse too many files - Purpose: Bound work
    if files.len() > MAXIMUM_FILES { return Err(ToolError::tool_error_input("more than 200000 files under the path")); }
    // Start the counts - Purpose: Fill them below
    let mut summary = WalkSummary { files_scanned: 0, files_skipped: Vec::new() };
    // Total the bytes - Purpose: Enforce the limit
    let mut total = 0u64;
    // Loop block: read each file - Purpose: One at a time keeps memory small
    for location in files {
        // Leave the table out - Purpose: It holds every old name
        if table_location.is_some_and(|table| storage.storage_adapter_same_object(table, &location)) { continue; }
        // Make the skip recorder - Purpose: One shape
        let mut skip = |reason: &str| summary.files_skipped.push(Skipped { location: location.clone(), reason: reason.to_string() });
        // Read within the limit - Purpose: An unreadable file ends the run
        let ReadResult::Bytes(bytes) = storage.storage_adapter_read(&location, MAXIMUM_FILE_BYTES)? else { skip("larger than 5 mebibytes"); continue };
        // Skip binary files - Purpose: A zero byte marks them
        if bytes.contains(&0) { skip("binary file"); continue; }
        // Skip other encodings - Purpose: Only UTF-8 is read
        let Ok(text) = String::from_utf8(bytes) else { skip("not valid UTF-8"); continue };
        // Add to the total - Purpose: Enforce the limit
        total += text.len() as u64;
        // Refuse too much text - Purpose: Bound work
        if total > MAXIMUM_TOTAL_BYTES { return Err(ToolError::tool_error_input("more than 1 gibibyte of text under the path")); }
        // Count the file - Purpose: Report it
        summary.files_scanned += 1;
        // Hand it over without a byte order mark - Purpose: Columns stay true
        visit(&location, text.strip_prefix('\u{feff}').unwrap_or(&text))?;
    }
    // Refuse an empty result - Purpose: A clean verdict on nothing would mislead
    if summary.files_scanned == 0 { return Err(ToolError::tool_error_input("no readable text file was found under the path")); }
    // Return the counts - Purpose: For the report
    Ok(summary)
}

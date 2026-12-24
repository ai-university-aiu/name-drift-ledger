//! The one door to reading and writing, and its local form.
// Import the reading trait - Purpose: Bounded reads
use std::io::Read;
// Import path types - Purpose: Walk folders
use std::path::Path;
// Import the error type - Purpose: Report failures
use crate::error_model::{Outcome, ToolError};

// Define the read answers - Purpose: Too large is not an error
pub enum ReadResult {
    // The content - Purpose: Within the limit
    Bytes(Vec<u8>),
    // Over the limit - Purpose: The caller decides
    TooLarge,
}

// Define the storage door - Purpose: The core never knows which platform answers
pub trait StorageAdapter {
    // Read at most limit bytes - Purpose: Bounded memory
    fn storage_adapter_read(&self, location: &str, limit: u64) -> Outcome<ReadResult>;
    // List the files under a location, sorted - Purpose: A file location lists itself
    fn storage_adapter_list(&self, root: &str, excluded: &[String]) -> Outcome<Vec<String>>;
    // Write a whole object - Purpose: Save reports
    fn storage_adapter_write(&self, location: &str, bytes: &[u8]) -> Outcome<()>;
    // Say whether two locations are one object - Purpose: Do not scan the table
    fn storage_adapter_same_object(&self, first: &str, second: &str) -> bool { first == second }
}

// Define the local form - Purpose: Ordinary files, no cloud
pub struct LocalStorage;

// Define a function called walk - Purpose: Collect files, never following links
fn walk(folder: &Path, excluded: &[String], depth: usize, found: &mut Vec<String>) -> Outcome<()> {
    // Make the failure message - Purpose: Name the folder
    let failed = || ToolError::tool_error_input(&format!("cannot read folder {}", folder.display()));
    // Refuse very deep trees - Purpose: Bound recursion
    if depth > 64 { return Err(failed()); }
    // Loop block: read the entries - Purpose: Any failure is unreadable input
    for entry in std::fs::read_dir(folder).map_err(|_| failed())? {
        // Take the entry - Purpose: May fail
        let entry = entry.map_err(|_| failed())?;
        // Take the name - Purpose: Compare with exclusions
        let name = entry.file_name().to_string_lossy().into_owned();
        // Skip excluded names - Purpose: Version control, build output and user choices
        if [".git", "target", "node_modules"].contains(&name.as_str()) || excluded.contains(&name) { continue; }
        // Ask the kind without following links - Purpose: A link could leave the tree
        let kind = entry.file_type().map_err(|_| failed())?;
        // Descend or collect - Purpose: Only real folders and files
        if kind.is_dir() { walk(&entry.path(), excluded, depth + 1, found)?; } else if kind.is_file() { found.push(entry.path().to_string_lossy().into_owned()); }
    }
    // Report success - Purpose: All read
    Ok(())
}

// Implement the local door - Purpose: Standard library only
impl StorageAdapter for LocalStorage {
    // Read a file within the limit - Purpose: Never load a huge file
    fn storage_adapter_read(&self, location: &str, limit: u64) -> Outcome<ReadResult> {
        // Make the failure message - Purpose: Name the file
        let failed = || ToolError::tool_error_input(&format!("cannot read {location}"));
        // Refuse cloud addresses in this build - Purpose: Say what is needed
        if location.contains("://") { return Err(ToolError::tool_error_input(&format!("{location} needs a build with the cargo feature cloud_storage"))); }
        // Refuse anything but a regular file - Purpose: A pipe or device would hang
        if !std::fs::metadata(location).map_err(|_| failed())?.is_file() { return Err(failed()); }
        // Open the file - Purpose: Read it
        let file = std::fs::File::open(location).map_err(|_| failed())?;
        // Read one byte past the limit - Purpose: Detect overflow
        let mut bytes = Vec::new();
        // Fill the buffer - Purpose: Bounded
        file.take(limit + 1).read_to_end(&mut bytes).map_err(|_| failed())?;
        // Answer by size - Purpose: Tell the caller
        Ok(if bytes.len() as u64 > limit { ReadResult::TooLarge } else { ReadResult::Bytes(bytes) })
    }
    // List a file or a folder - Purpose: Both are accepted
    fn storage_adapter_list(&self, root: &str, excluded: &[String]) -> Outcome<Vec<String>> {
        // Refuse cloud addresses in this build - Purpose: Say what is needed
        if root.contains("://") { return Err(ToolError::tool_error_input(&format!("{root} needs a build with the cargo feature cloud_storage"))); }
        // A single file lists itself - Purpose: Convenient
        if Path::new(root).is_file() { return Ok(vec![root.to_string()]); }
        // Walk the folder - Purpose: Collect
        let mut found = Vec::new();
        // Run the walk - Purpose: Errors pass up
        walk(Path::new(root), excluded, 0, &mut found)?;
        // Sort for stable reports - Purpose: Folder order varies
        found.sort();
        // Return the list - Purpose: Done
        Ok(found)
    }
    // Write a file - Purpose: Save a report
    fn storage_adapter_write(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Refuse cloud addresses in this build - Purpose: Say what is needed
        if location.contains("://") { return Err(ToolError::tool_error_input(&format!("{location} needs a build with the cargo feature cloud_storage"))); }
        // Write the bytes - Purpose: Report failure
        std::fs::write(location, bytes).map_err(|_| ToolError::tool_error_input(&format!("cannot write {location}")))
    }
    // Compare real paths - Purpose: Different spellings of one file
    fn storage_adapter_same_object(&self, first: &str, second: &str) -> bool {
        // Resolve both - Purpose: Unresolvable means different
        matches!((std::fs::canonicalize(first), std::fs::canonicalize(second)), (Ok(one), Ok(two)) if one == two)
    }
}

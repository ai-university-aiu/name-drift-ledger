// London School tests: the command runs against a recording stand-in for storage.
// Import the cell type - Purpose: Record calls through a shared reference
use std::cell::RefCell;
// Import the entry, the error type and the storage trait - Purpose: The boundary under test
use name_drift_ledger::{command_line::command_line_execute, error_model::{Outcome, ToolError}, storage_adapter::{ReadResult, StorageAdapter}};

// Define the structure called RecordingStorage - Purpose: Answer from memory and remember every call
struct RecordingStorage {
    // Field holding the call log - Purpose: Order and count are asserted
    calls: RefCell<Vec<String>>,
    // Field holding the table answer - Purpose: A test may make the table unreadable
    table_readable: bool,
    // Field holding the document answer - Purpose: 0 good, 1 too large, 2 unreadable
    document_mode: u8,
}

// Implement the storage door - Purpose: Stand in for a real store
impl StorageAdapter for RecordingStorage {
    // Define reading - Purpose: Log and answer
    fn storage_adapter_read(&self, location: &str, _limit: u64) -> Outcome<ReadResult> {
        // Log the call - Purpose: Assert order
        self.calls.borrow_mut().push(format!("read {location}"));
        // Conditional block: the table - Purpose: Separate answer for the table
        if location == "table" {
            // Conditional block: unreadable table - Purpose: Simulate a store failure
            if !self.table_readable { return Err(ToolError::tool_error_input("cannot read table")); }
            // Return the table bytes - Purpose: A tiny table
            return Ok(ReadResult::Bytes(br#"{"schema_version":1,"table_version":"t","as_of_date":"2026-01-01","entries":[{"entry_identifier":"a","old_name":"gsutil","new_name":"gcloud storage","change_kind":"command_replaced","retirement_date":"2027-01-01","source_link":"https://example.org"}]}"#.to_vec()));
        }
        // Choose the document answer - Purpose: Three behaviours
        match self.document_mode { 1 => Ok(ReadResult::TooLarge), 2 => Err(ToolError::tool_error_input("cannot read document")), _ => Ok(ReadResult::Bytes(b"gsutil".to_vec())) }
    }
    // Define listing - Purpose: One document
    fn storage_adapter_list(&self, root: &str, _excluded: &[String]) -> Outcome<Vec<String>> {
        // Log the call - Purpose: Assert order
        self.calls.borrow_mut().push(format!("list {root}"));
        // Return one name - Purpose: The document
        Ok(vec!["document".to_string()])
    }
    // Define writing - Purpose: Log only
    fn storage_adapter_write(&self, location: &str, _bytes: &[u8]) -> Outcome<()> {
        // Log the call - Purpose: Assert a single write
        self.calls.borrow_mut().push(format!("write {location}"));
        // Report success - Purpose: Nothing to store
        Ok(())
    }
}

// Define a function called drive with a mode pair - Purpose: Run one scan against the stand-in
fn drive(table_readable: bool, document_mode: u8) -> (i32, Vec<String>, String) {
    // Build the stand-in - Purpose: Configure behaviour
    let storage = RecordingStorage { calls: RefCell::new(Vec::new()), table_readable, document_mode };
    // Build arguments - Purpose: A scan with an output location
    let arguments: Vec<String> = ["scan", "--table", "table", "--path", "root", "--out", "result", "--output_format", "json"].iter().map(|text| text.to_string()).collect();
    // Make buffers - Purpose: Capture output
    let (mut out, mut error) = (Vec::new(), Vec::new());
    // Run - Purpose: Behaviour under test
    let code = command_line_execute(&arguments, &storage, &mut out, &mut error);
    // Return code, calls and errors - Purpose: Tests assert
    (code, storage.calls.into_inner(), String::from_utf8(error).unwrap())
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the order test - Purpose: Table first, then listing, reading, one write
fn table_is_read_before_documents_and_output_written_once() {
    // Run - Purpose: Normal path
    let (code, calls, _) = drive(true, 0);
    // Check - Purpose: Exact conversation with storage
    assert_eq!((code, calls), (1, ["read table", "list root", "read document", "write result"].map(String::from).to_vec()));
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the bad table test - Purpose: No document is touched and exit is 2
fn unreadable_table_stops_before_listing() {
    // Run - Purpose: Table fails
    let (code, calls, _) = drive(false, 0);
    // Check - Purpose: Only the table was tried
    assert_eq!((code, calls), (2, vec!["read table".to_string()]));
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the unreadable document test - Purpose: Exit 3 and no report written
fn unreadable_document_is_three_and_writes_nothing() {
    // Run - Purpose: Document fails
    let (code, calls, error) = drive(true, 2);
    // Check - Purpose: No write happened
    assert!(code == 3 && !calls.iter().any(|call| call.starts_with("write")) && error.contains("cannot read document"));
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the oversized only test - Purpose: Nothing readable is not a clean result
fn only_oversized_documents_is_three() {
    // Run and check - Purpose: Everything was skipped
    assert_eq!(drive(true, 1).0, 3);
}

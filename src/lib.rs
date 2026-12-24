//! name_drift_ledger: find renamed and retired names, and claims without a date or source.
// Declare the date module - Purpose: Check and count dates
pub mod calendar_date;
// Declare the claims module - Purpose: Check claim tags
pub mod claims;
// Declare the cloud module only with its feature - Purpose: The default build has no cloud code
#[cfg(feature = "cloud_storage")]
// Declare the cloud storage module - Purpose: gs, s3 and abfss locations
pub mod cloud_storage;
// Declare the command line module - Purpose: Read arguments and run commands
pub mod command_line;
// Declare the walker module - Purpose: Read files within limits
pub mod document_walker;
// Declare the error module - Purpose: Error kinds and exit codes
pub mod error_model;
// Declare the marker module - Purpose: Ignore markers and bracketed tags
pub mod ignore_marker;
// Declare the inventory module - Purpose: List services mentioned
pub mod inventory;
// Declare the matcher module - Purpose: Find names in a line
pub mod name_matcher;
// Declare the table module - Purpose: Load and check the table
pub mod name_table;
// Declare the report module - Purpose: Report shapes and their text form
pub mod report_writer;
// Declare the scanner module - Purpose: Name findings
pub mod scanner;
// Declare the storage module - Purpose: The one door to reading and writing
pub mod storage_adapter;
// Declare the strict parser module - Purpose: Refuse repeated keys
pub mod strict_json;

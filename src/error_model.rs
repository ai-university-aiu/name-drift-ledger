//! Error kinds and their exit codes.
// Define the alias called Outcome - Purpose: Every fallible step returns this
pub type Outcome<T> = Result<T, ToolError>;

// Derive helpers - Purpose: Compare and print kinds
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the error kinds - Purpose: Each kind has one exit code
pub enum ErrorKind {
    // Bad settings - Purpose: Exit 2
    Configuration,
    // Bad table or format - Purpose: Exit 2
    Schema,
    // Unreadable input - Purpose: Exit 3
    Input,
    // Unexpected failure - Purpose: Exit 4
    Internal,
}

// Derive helpers - Purpose: Print in test failures
#[derive(Debug, Clone)]
// Define the error type - Purpose: A kind and a plain message
pub struct ToolError {
    // The kind - Purpose: Chooses the exit code
    pub kind: ErrorKind,
    // The message - Purpose: Tells the reader what to fix
    pub message: String,
}

// Implement the constructors - Purpose: Short call sites
impl ToolError {
    // Make a configuration error - Purpose: Bad settings
    pub fn tool_error_configuration(message: &str) -> ToolError { ToolError { kind: ErrorKind::Configuration, message: message.to_string() } }
    // Make a schema error - Purpose: Bad table
    pub fn tool_error_schema(message: &str) -> ToolError { ToolError { kind: ErrorKind::Schema, message: message.to_string() } }
    // Make an input error - Purpose: Unreadable input
    pub fn tool_error_input(message: &str) -> ToolError { ToolError { kind: ErrorKind::Input, message: message.to_string() } }
    // Make an internal error - Purpose: Should not happen
    pub fn tool_error_internal(message: &str) -> ToolError { ToolError { kind: ErrorKind::Internal, message: message.to_string() } }
    // Give the exit code - Purpose: The published contract
    pub fn tool_error_exit_code(&self) -> i32 {
        // Choose by kind - Purpose: One code per kind
        match self.kind { ErrorKind::Configuration | ErrorKind::Schema => 2, ErrorKind::Input => 3, ErrorKind::Internal => 4 }
    }
    // Give the kind name - Purpose: Used in the structured error
    pub fn tool_error_kind_name(&self) -> &'static str {
        // Choose by kind - Purpose: Whole words
        match self.kind { ErrorKind::Configuration => "configuration", ErrorKind::Schema => "schema", ErrorKind::Input => "input", ErrorKind::Internal => "internal" }
    }
}

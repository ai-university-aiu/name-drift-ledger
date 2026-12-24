//! The program file: it only starts the command line.
// Import the command entry - Purpose: All logic lives in the library
use name_drift_ledger::command_line::command_line_execute;
// Import the standard writer trait - Purpose: Print the collected output
use std::io::Write;

// Define the entry point - Purpose: Run one command and exit with its code
fn main() -> std::process::ExitCode {
    // Collect the arguments - Purpose: Skip the program name
    let arguments: Vec<String> = std::env::args_os().skip(1).map(|text| text.to_string_lossy().into_owned()).collect();
    // Make the output buffers - Purpose: The library writes into memory
    let (mut out, mut error) = (Vec::new(), Vec::new());
    // Choose the storage for this build - Purpose: Cloud locations work only with the feature
    #[cfg(feature = "cloud_storage")]
    // Build the cloud storage - Purpose: It also serves local paths
    let storage = name_drift_ledger::cloud_storage::CloudStorage::cloud_storage_new(Box::new(name_drift_ledger::cloud_storage::EnvironmentStoreFactory));
    // Choose local storage otherwise - Purpose: Default build
    #[cfg(not(feature = "cloud_storage"))]
    // Name the local storage - Purpose: Same shape as the cloud choice
    let storage: Result<_, name_drift_ledger::error_model::ToolError> = Ok(name_drift_ledger::storage_adapter::LocalStorage);
    // Run the command or report a startup failure - Purpose: Every path gives an exit code
    let code = match storage {
        // Run with the storage - Purpose: Normal path
        Ok(storage) => std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| command_line_execute(&arguments, &storage, &mut out, &mut error))).unwrap_or(4),
        // Report the failure - Purpose: Internal error
        Err(problem) => { error.extend_from_slice(problem.message.as_bytes()); 4 }
    };
    // Print the output - Purpose: A closed pipe is ignored
    let _ = std::io::stdout().write_all(&out);
    // Print the errors - Purpose: Errors go to standard error
    let _ = std::io::stderr().write_all(&error);
    // Return the code - Purpose: Scripts read it
    std::process::ExitCode::from(code as u8)
}

// Allow unused helpers - Purpose: Each test program uses only some of them
#![allow(dead_code)]
// Import the path type - Purpose: Build test file paths
use std::path::{Path, PathBuf};
// Import the local storage and the command entry - Purpose: Drive the program in process
use name_drift_ledger::{command_line::command_line_execute, storage_adapter::LocalStorage};

// Define the constant called TABLE - Purpose: One small table shared by the tests
pub const TABLE: &str = include_str!("names.json");

// Define a function called scratch with a name - Purpose: Give each test its own empty folder under the build folder
pub fn scratch(name: &str) -> PathBuf {
    // Name the folder - Purpose: Keep test files inside the build folder
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    // Remove any earlier run - Purpose: Start empty
    let _ = std::fs::remove_dir_all(&folder);
    // Create the folder - Purpose: Tests write files into it
    std::fs::create_dir_all(&folder).unwrap();
    // Return the folder - Purpose: The test uses it
    folder
}

// Define a function called put with a folder, a name and text - Purpose: Write one test file
pub fn put(folder: &Path, name: &str, text: &[u8]) -> String {
    // Join the path - Purpose: Place the file in the folder
    let path = folder.join(name);
    // Create the parents - Purpose: Names may hold folders
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    // Write the bytes - Purpose: Make the input
    std::fs::write(&path, text).unwrap();
    // Return the path as text - Purpose: Commands take text arguments
    path.to_str().unwrap().to_string()
}

// Define a function called run with arguments - Purpose: Execute one command and collect the exit code and both outputs
pub fn run(arguments: &[&str]) -> (i32, String, String) {
    // Make the output buffers - Purpose: Capture what the program prints
    let (mut out, mut error) = (Vec::new(), Vec::new());
    // Copy the arguments - Purpose: The entry takes owned text
    let owned: Vec<String> = arguments.iter().map(|text| text.to_string()).collect();
    // Execute the command - Purpose: The behaviour under test
    let code = command_line_execute(&owned, &LocalStorage, &mut out, &mut error);
    // Return the results - Purpose: Tests assert on them
    (code, String::from_utf8(out).unwrap(), String::from_utf8(error).unwrap())
}

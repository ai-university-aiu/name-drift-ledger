// Conformance tests: fixed inputs with exact expected outputs, replayed byte for byte.
// Bring in the shared helpers - Purpose: The command runner
mod common;

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the replay - Purpose: Every case must give the same exit code and bytes
fn every_conformance_case_replays_exactly() {
    // Count the cases - Purpose: An empty suite must not pass
    let mut count = 0;
    // Loop block: visit each case folder - Purpose: Tests run from the package folder so paths are relative
    for entry in std::fs::read_dir("conformance/cases").unwrap() {
        // Take the folder - Purpose: One case
        let folder = entry.unwrap().path();
        // Read the arguments - Purpose: One per line
        let arguments = std::fs::read_to_string(folder.join("arguments.txt")).unwrap();
        // Split the lines - Purpose: The runner takes a list
        let arguments: Vec<&str> = arguments.lines().collect();
        // Run the case - Purpose: Behaviour under test
        let (code, out, error) = common::run(&arguments);
        // Join the result - Purpose: Exit code then output
        let got = format!("{code}\n{out}{error}");
        // Compare exactly - Purpose: Any change is deliberate
        assert_eq!(got, std::fs::read_to_string(folder.join("expected.txt")).unwrap(), "{}", folder.display());
        // Count it - Purpose: Report coverage
        count += 1;
    }
    // Require the full set - Purpose: Guard against missing files
    assert_eq!(count, 10);
}

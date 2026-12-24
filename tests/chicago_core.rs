// Chicago School tests: real files, real table, real commands.
// Bring in the shared helpers - Purpose: One table and one runner
mod common;
// Import the helpers - Purpose: Short names
use common::{put, run, scratch, TABLE};
// Import the signing types - Purpose: Sign a table the way a user would
use ed25519_dalek::{Signer, SigningKey};

// Define a function called report with a text - Purpose: Read a JSON report
fn report(text: &str) -> serde_json::Value {
    // Parse the report - Purpose: Assert on fields rather than on text
    serde_json::from_str(text).unwrap()
}

// Define a function called scan_text with a test name and file text - Purpose: Scan one file and return the code and the report
fn scan_text(name: &str, text: &str) -> (i32, serde_json::Value) {
    // Make the folder - Purpose: Isolate the test
    let folder = scratch(name);
    // Write the table outside the scanned folder - Purpose: Only the input is scanned
    let table = put(&folder, "names.json", TABLE.as_bytes());
    // Write the input - Purpose: The file to scan
    put(&folder, "input/a.txt", text.as_bytes());
    // Run the scan - Purpose: The behaviour under test
    let (code, out, error) = run(&["scan", "--table", &table, "--path", folder.join("input").to_str().unwrap(), "--evaluation_date", "2026-12-24", "--output_format", "json"]);
    // Show errors on failure - Purpose: Make a failing test readable
    assert!(code < 2, "{error}");
    // Return code and report - Purpose: The caller asserts
    (code, report(&out))
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the test of an old name - Purpose: File, line, column and replacement are reported
fn old_name_is_reported_with_place_and_replacement() {
    // Scan two lines - Purpose: The name is on the second line
    let (code, value) = scan_text("old_name", "hello\n  run gsutil cp a b\n");
    // Check the exit code - Purpose: A finding gives 1
    assert_eq!(code, 1);
    // Take the finding - Purpose: There is one
    let finding = &value["findings"][0];
    // Check place - Purpose: Line 2, column 7
    assert_eq!((finding["line"].as_u64(), finding["column"].as_u64()), (Some(2), Some(7)));
    // Check the replacement - Purpose: Advice is given
    assert_eq!(finding["replacements"][0], "gcloud storage");
    // Check the future date classification - Purpose: March 2027 is after the evaluation date
    assert_eq!(finding["classification"], "retirement_announced");
    // Check the table version is printed - Purpose: A reader can judge the table
    assert_eq!(value["table"]["table_version"], "test-1");
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the test of the current name guard - Purpose: A new name holding the old name is not reported
fn current_names_and_allowed_phrases_are_not_reported() {
    // Scan current names - Purpose: All are correct
    let (code, value) = scan_text("current", "Amazon SageMaker AI and Azure AD B2C and gsutilities and my_gsutil\n");
    // Check clean - Purpose: Nothing is wrong
    assert_eq!((code, value["findings"].as_array().unwrap().len()), (0, 0));
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the test of spacing - Purpose: Runs of spaces match one space and columns stay true
fn extra_spaces_still_match_and_keep_the_column() {
    // Scan with a tab - Purpose: Whitespace is flexible
    let (_, value) = scan_text("spaces", "x\t Amazon   SageMaker is here\n");
    // Check column and text - Purpose: The original text is shown
    assert_eq!((value["findings"][0]["column"].as_u64(), value["findings"][0]["matched_text"].as_str()), (Some(4), Some("Amazon   SageMaker")));
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the test of ambiguity - Purpose: Both candidates are listed once
fn ambiguous_name_lists_every_candidate() {
    // Scan the shared name - Purpose: Two entries claim it
    let (_, value) = scan_text("ambiguous", "open Studio now\n");
    // Check one finding - Purpose: No double report
    assert_eq!(value["findings"].as_array().unwrap().len(), 1);
    // Check classification and candidates - Purpose: Nothing is chosen for the reader
    assert_eq!((value["findings"][0]["classification"].as_str(), value["findings"][0]["replacements"].as_array().unwrap().len()), (Some("ambiguous"), 2));
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the test of ignore markers - Purpose: A reason suppresses, an empty reason does not
fn ignore_markers_need_a_reason() {
    // Scan marked lines - Purpose: Two suppressed, one not
    let (code, value) = scan_text("ignore", "gsutil name_drift_ignore(quoted on purpose)\nname_drift_ignore_next_line(history)\ngsutil\ngsutil name_drift_ignore()\n");
    // Check the counts - Purpose: Suppressed ones are recorded
    assert_eq!((code, value["findings"].as_array().unwrap().len(), value["ignored"].as_array().unwrap().len()), (1, 1, 2));
    // Check the recorded reason - Purpose: Reasons are kept
    assert_eq!(value["ignored"][0]["reason"], "quoted on purpose");
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the test of skipped files - Purpose: Nothing is skipped silently
fn binary_and_badly_encoded_and_huge_files_are_listed() {
    // Make the folder - Purpose: Isolate
    let folder = scratch("skips");
    // Write the table - Purpose: Needed by scan
    let table = put(&folder, "names.json", TABLE.as_bytes());
    // Write a binary file - Purpose: Holds a zero byte
    put(&folder, "in/b.bin", b"gsutil\0");
    // Write a badly encoded file - Purpose: Not UTF-8
    put(&folder, "in/c.txt", b"gsutil \xff");
    // Write a huge file - Purpose: Over the size limit
    put(&folder, "in/d.txt", &vec![b'a'; 5 * 1024 * 1024 + 1]);
    // Write a file in a folder that is never entered - Purpose: Version control data is not scanned
    put(&folder, "in/.git/e.txt", b"gsutil");
    // Write a clean file - Purpose: Something is readable
    put(&folder, "in/f.txt", b"fine");
    // Scan - Purpose: Behaviour under test
    let (code, out, _) = run(&["scan", "--table", &table, "--path", folder.join("in").to_str().unwrap(), "--output_format", "json"]);
    // Parse - Purpose: Check the lists
    let value = report(&out);
    // Check clean with three skips and one scan - Purpose: Each skip has a reason
    assert_eq!((code, value["files_scanned"].as_u64(), value["files_skipped"].as_array().unwrap().len()), (0, Some(1), 3));
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the test of the table inside the tree and of exclusions - Purpose: The table does not report itself
fn table_and_excluded_names_are_not_scanned() {
    // Make the folder - Purpose: Isolate
    let folder = scratch("exclude");
    // Write the table inside the tree - Purpose: It holds every old name
    let table = put(&folder, "names.json", TABLE.as_bytes());
    // Write an excluded file - Purpose: Skipped on request
    put(&folder, "vendor/x.txt", b"gsutil");
    // Write a clean file - Purpose: Something is readable
    put(&folder, "ok.txt", b"ok");
    // Scan - Purpose: Behaviour under test
    let (code, out, _) = run(&["scan", "--table", &table, "--path", folder.to_str().unwrap(), "--exclude_name", "vendor"]);
    // Check clean - Purpose: Nothing reported
    assert_eq!(code, 0, "{out}");
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the test of input errors - Purpose: Exit codes 2 and 3 are told apart
fn bad_table_is_two_and_missing_input_is_three() {
    // Make the folder - Purpose: Isolate
    let folder = scratch("errors");
    // Write a good table - Purpose: Reach the input check
    let table = put(&folder, "names.json", TABLE.as_bytes());
    // Check a missing path - Purpose: Unreadable input
    assert_eq!(run(&["scan", "--table", &table, "--path", "/nonexistent_name_drift"]).0, 3);
    // Check a missing table - Purpose: An unreadable table is a configuration error
    assert_eq!(run(&["scan", "--table", "/nonexistent_table", "--path", folder.to_str().unwrap()]).0, 2);
    // Check an unknown flag - Purpose: Usage error
    assert_eq!(run(&["scan", "--nope"]).0, 2);
    // Make an empty folder - Purpose: Nothing to read
    std::fs::create_dir(folder.join("empty")).unwrap();
    // Check the empty folder - Purpose: A clean result would mislead
    assert_eq!(run(&["scan", "--table", &table, "--path", folder.join("empty").to_str().unwrap()]).0, 3);
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the test of table validation - Purpose: Poor tables are refused with a reason
fn validate_refuses_poor_tables() {
    // Make the folder - Purpose: Isolate
    let folder = scratch("validate");
    // Accept the good table - Purpose: Baseline
    assert_eq!(run(&["validate", "--table", &put(&folder, "good.json", TABLE.as_bytes())]).0, 0);
    // List poor variants - Purpose: One rule each
    let variants = [
        // Repeat a key - Purpose: Ambiguous document
        TABLE.replacen("\"table_version\":\"test-1\"", "\"table_version\":\"a\",\"table_version\":\"b\"", 1),
        // Add an unknown field - Purpose: Misspellings must fail
        TABLE.replacen("\"change_kind\"", "\"surprise\":1,\"change_kind\"", 1),
        // Use a plain web address - Purpose: Sources must be secure
        TABLE.replacen("https://example.org/firehose", "http://example.org/firehose", 1),
        // Use a day that does not exist - Purpose: Strict dates
        TABLE.replacen("2024-02-09", "2024-02-30", 1),
        // Repeat a label - Purpose: Labels are unique
        TABLE.replacen("\"entry_identifier\":\"sagemaker\"", "\"entry_identifier\":\"firehose\"", 1),
        // Unmark one sharer - Purpose: Sharing needs ambiguity
        TABLE.replacen("\"ambiguous\":true", "\"ambiguous\":false", 1),
        // Drop a new name - Purpose: Renames need one
        TABLE.replacen("\"new_name\":\"Amazon Data Firehose\",", "", 1),
        // Blank a name - Purpose: Would match everywhere
        TABLE.replacen("\"old_name\":\"gsutil\"", "\"old_name\":\"  \"", 1),
        // Use an unknown version - Purpose: Refuse it
        TABLE.replacen("\"schema_version\":1", "\"schema_version\":2", 1),
    ];
    // Loop block: each variant is refused - Purpose: Schema error is exit 2
    for (index, text) in variants.iter().enumerate() {
        // Check the code - Purpose: Name the failing variant
        assert_eq!(run(&["validate", "--table", &put(&folder, "bad.json", text.as_bytes())]).0, 2, "variant {index}");
    }
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the test of signatures - Purpose: An altered table is refused
fn signature_is_verified_over_the_exact_bytes() {
    // Make the folder - Purpose: Isolate
    let folder = scratch("signature");
    // Make a fixed key - Purpose: A test key with no other use
    let key = SigningKey::from_bytes(&[7; 32]);
    // Write the table - Purpose: The signed bytes
    let table = put(&folder, "names.json", TABLE.as_bytes());
    // Write the public key as hexadecimal - Purpose: One accepted form
    let public: String = key.verifying_key().to_bytes().iter().map(|byte| format!("{byte:02x}")).collect();
    // Save the key file - Purpose: Passed by path
    let public = put(&folder, "key.txt", public.as_bytes());
    // Save the raw signature - Purpose: The form openssl writes
    let signature = put(&folder, "names.sig", &key.sign(TABLE.as_bytes()).to_bytes());
    // Verify the good table - Purpose: Accepted and marked verified
    let (code, out, _) = run(&["validate", "--table", &table, "--public_key", &public, "--signature", &signature, "--output_format", "json"]);
    // Check the status - Purpose: The report says it was verified
    assert_eq!((code, report(&out)["table"]["signature_status"].as_str()), (0, Some("verified")));
    // Alter the table - Purpose: One byte differs
    put(&folder, "names.json", TABLE.replacen("test-1", "test-2", 1).as_bytes());
    // Refuse it - Purpose: Poisoned table guard
    assert_eq!(run(&["validate", "--table", &table, "--public_key", &public, "--signature", &signature]).0, 2);
    // Refuse half a pair - Purpose: A key without a signature checks nothing
    assert_eq!(run(&["validate", "--table", &table, "--public_key", &public]).0, 2);
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the test of claims - Purpose: Every claim problem is named
fn claims_are_classified() {
    // Make the folder - Purpose: Isolate
    let folder = scratch("claims");
    // Write claims - Purpose: One per line: fresh, limit, stale, no date, no source, bad date, future, bare, unclosed
    put(&folder, "a.md", b"volatile_claim(as_of=2026-12-01; source=https://example.org/a_(b))\nvolatile_claim(as_of=2025-12-24; source=x)\nvolatile_claim(as_of=2025-12-23; source=x)\nvolatile_claim(source=x)\nvolatile_claim(as_of=2026-12-01)\nvolatile_claim(as_of=soon; source=x)\nvolatile_claim(as_of=2027-01-01; source=x)\ncannot export volatile_claim\nvolatile_claim(as_of=2026-12-01\n");
    // Run the claims command - Purpose: Behaviour under test
    let (code, out, _) = run(&["claims", "--path", folder.to_str().unwrap(), "--maximum_age_days", "365", "--evaluation_date", "2026-12-24", "--output_format", "json"]);
    // Parse - Purpose: Check classes
    let value = report(&out);
    // Collect line and class - Purpose: Compare the whole list
    let got: Vec<(u64, &str)> = value["findings"].as_array().unwrap().iter().map(|finding| (finding["line"].as_u64().unwrap(), finding["classification"].as_str().unwrap())).collect();
    // Check the list - Purpose: Lines 1 and 2 are clean
    assert_eq!(got, vec![(3, "stale"), (4, "missing_as_of"), (5, "missing_source"), (6, "invalid_date"), (7, "future_date"), (8, "untagged"), (9, "unclosed_marker")]);
    // Check counts - Purpose: Nine marks were checked
    assert_eq!((code, value["claims_checked"].as_u64()), (1, Some(9)));
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the test of the inventory - Purpose: Services are counted once per place
fn inventory_counts_current_and_outdated_mentions() {
    // Make the folder - Purpose: Isolate
    let folder = scratch("inventory");
    // Write the table - Purpose: Needed
    let table = put(&folder, "names.json", TABLE.as_bytes());
    // Write mentions - Purpose: One old and one current
    put(&folder, "in/a.txt", b"Amazon SageMaker\nAmazon SageMaker AI\n");
    // Run - Purpose: Behaviour under test
    let (code, out, _) = run(&["inventory", "--table", &table, "--path", folder.join("in").to_str().unwrap(), "--output_format", "json"]);
    // Parse - Purpose: Check the group
    let value = report(&out);
    // Check the counts - Purpose: One each, exit 1 for the outdated one
    assert_eq!((code, value["services"][0]["service"].as_str(), value["services"][0]["current_mentions"].as_u64(), value["services"][0]["outdated_mentions"].as_u64()), (1, Some("Amazon SageMaker AI"), Some(1), Some(1)));
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the test of the output file and the text form - Purpose: Reports can be saved and read by people
fn text_output_and_out_file() {
    // Make the folder - Purpose: Isolate
    let folder = scratch("out");
    // Write the table - Purpose: Needed
    let table = put(&folder, "names.json", TABLE.as_bytes());
    // Write the input - Purpose: One finding
    let input = put(&folder, "a.txt", b"gsutil\n");
    // Name the output - Purpose: Saved report
    let saved = folder.join("report.txt");
    // Run - Purpose: A single file path is accepted
    let (code, out, _) = run(&["scan", "--table", &table, "--path", &input, "--out", saved.to_str().unwrap(), "--evaluation_date", "2026-12-24"]);
    // Check nothing on standard output - Purpose: The report went to the file
    assert_eq!((code, out.as_str()), (1, ""));
    // Check the text - Purpose: Place and advice are shown
    assert!(std::fs::read_to_string(saved).unwrap().contains("a.txt:1:1: retirement_announced: \"gsutil\" -> gcloud storage"));
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the test of the starter table and the schemas - Purpose: Shipped files agree with the code
fn starter_table_and_reports_match_their_schemas() {
    // Find the repository - Purpose: Read shipped files
    let root = env!("CARGO_MANIFEST_DIR");
    // Validate the starter table with the program - Purpose: It must load
    assert_eq!(run(&["validate", "--table", &format!("{root}/tables/starter_name_table.json")]).0, 0);
    // Make the folder - Purpose: Isolate
    let folder = scratch("schemas");
    // Write the table - Purpose: Needed
    let table = put(&folder, "names.json", TABLE.as_bytes());
    // Write input - Purpose: Findings of every kind
    let input = put(&folder, "in/a.txt", b"gsutil volatile_claim\nStudio name_drift_ignore(x)\n");
    // List commands and schema names - Purpose: One check each
    let checks: [(&str, Vec<&str>); 4] = [
        // Check the scan report - Purpose: Schema
        ("scan_report", vec!["scan", "--table", &table, "--path", &input]),
        // Check the inventory report - Purpose: Schema
        ("inventory_report", vec!["inventory", "--table", &table, "--path", &input]),
        // Check the claims report - Purpose: Schema
        ("claims_report", vec!["claims", "--path", &input]),
        // Check the validate report - Purpose: Schema
        ("validate_report", vec!["validate", "--table", &table]),
    ];
    // Define the schema reader - Purpose: Load one schema
    let schema = |name: &str| report(&std::fs::read_to_string(format!("{root}/schemas/{name}.schema.json")).unwrap());
    // Loop block: validate each report - Purpose: Outputs follow their published shape
    for (name, mut arguments) in checks {
        // Ask for JSON - Purpose: Schemas describe JSON
        arguments.extend(["--output_format", "json"]);
        // Run - Purpose: Get the report
        let (_, out, _) = run(&arguments);
        // Check against the schema - Purpose: Name the failing report
        assert!(jsonschema::is_valid(&schema(name), &report(&out)), "{name}: {out}");
    }
    // Check the test table against the table schema - Purpose: The input shape is published
    assert!(jsonschema::is_valid(&schema("name_table"), &report(TABLE)));
    // Check an error response - Purpose: Errors are structured
    let (_, _, error) = run(&["validate", "--table", "/nonexistent_table"]);
    // Validate the error - Purpose: It follows its schema
    assert!(jsonschema::is_valid(&schema("error_response"), &report(&error)), "{error}");
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the inventory consistency test - Purpose: Inventory agrees with scan about markers and ambiguity
fn inventory_honours_markers_and_keeps_ambiguous_names_together() {
    // Make the folder - Purpose: Isolate
    let folder = scratch("inventory_rules");
    // Write the table - Purpose: Needed
    let table = put(&folder, "names.json", TABLE.as_bytes());
    // Write an ignored old name and an ambiguous one - Purpose: The two cases
    let input = put(&folder, "in/a.txt", b"gsutil name_drift_ignore(history)\nStudio\n");
    // Run - Purpose: Behaviour under test
    let (_, out, _) = run(&["inventory", "--table", &table, "--path", &input, "--output_format", "json"]);
    // Parse - Purpose: Check the rows
    let value = report(&out);
    // Check one row named by the old name - Purpose: No ignored row and no split
    assert_eq!((value["services"].as_array().unwrap().len(), value["services"][0]["service"].as_str()), (1, Some("Studio")), "{out}");
}

// Define a function called found_texts with table entries and a line - Purpose: Scan one line with a purpose built table
fn found_texts(name: &str, entries: &[(&str, &str, &str, bool)], line: &str) -> Vec<String> {
    // Make the folder - Purpose: Isolate
    let folder = scratch(name);
    // Build the entries - Purpose: Label, old name, new name and ambiguity
    let items: Vec<serde_json::Value> = entries.iter().map(|(label, old, new, ambiguous)| serde_json::json!({"entry_identifier": label, "old_name": old, "new_name": new, "ambiguous": ambiguous, "change_kind": "renamed", "retirement_date": "2020-01-01", "source_link": "https://example.org"})).collect();
    // Write the table - Purpose: Needed by scan
    let table = put(&folder, "names.json", serde_json::json!({"schema_version": 1, "table_version": "t", "as_of_date": "2026-01-01", "entries": items}).to_string().as_bytes());
    // Write the line - Purpose: The input
    let input = put(&folder, "in/a.txt", line.as_bytes());
    // Run - Purpose: Behaviour under test
    let (_, out, _) = run(&["scan", "--table", &table, "--path", &input, "--output_format", "json"]);
    // Return the matched texts - Purpose: Compare the whole list
    report(&out)["findings"].as_array().unwrap().iter().map(|finding| finding["matched_text"].as_str().unwrap().to_string()).collect()
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the shared name guard test - Purpose: One sharer's current name protects all sharers
fn a_current_name_of_any_entry_protects_a_shorter_old_name() {
    // Two entries share an old name - Purpose: Only one has the longer current name
    assert!(found_texts("guard_shared", &[("a", "Studio", "Studio Classic", true), ("b", "Studio", "Notebooks", true)], "Studio Classic").is_empty());
    // A current name of another entry holds an old name - Purpose: It is correct wording
    assert!(found_texts("guard_other", &[("a", "SageMaker", "Model Maker", false), ("b", "Amazon ML", "Amazon SageMaker AI", false)], "Amazon SageMaker AI").is_empty());
    // A chain of renames still reports the middle name - Purpose: Equal length does not protect
    assert_eq!(found_texts("guard_chain", &[("a", "Alpha", "Beta", false), ("b", "Beta", "Gamma", false)], "Beta"), ["Beta"]);
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the partial overlap test - Purpose: A current name never hides an old name it only overlaps
fn a_current_name_does_not_hide_a_partly_overlapping_old_name() {
    // The current name ends where the old name has begun - Purpose: The old name must still be found
    assert_eq!(found_texts("overlap", &[("a", "Old Thing", "Amazon Data", false), ("b", "Data Pipeline", "Flows", false)], "Amazon Data Pipeline"), ["Data Pipeline"]);
}

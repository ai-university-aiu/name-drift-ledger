// Cloud tests: address parsing always, and the real program against local emulators when EMULATOR_TESTS is 1.
// Build only with the cloud feature - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Import the parser - Purpose: Test address forms
use name_drift_ledger::cloud_storage::cloud_location_parse;
// Import the process type - Purpose: Run the real program with emulator settings
use std::process::Command;

// Name the public development key of the Azure look-alike - Purpose: Published by Microsoft for local testing only, never a real secret
const AZURE_KEY: &str = "Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw==";

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the address test - Purpose: The three forms and the refusals
fn the_three_address_forms_are_understood() {
    // Parse a Google address - Purpose: Bucket and path
    let google = cloud_location_parse("gs://bucket/a/b.txt").unwrap().unwrap();
    // Check it - Purpose: Parts are split
    assert_eq!((google.container.as_str(), google.path.as_str()), ("bucket", "a/b.txt"));
    // Parse an Azure address with an account - Purpose: Container before the at sign
    let azure = cloud_location_parse("abfss://box@acct.dfs.core.windows.net/dir/").unwrap().unwrap();
    // Check it - Purpose: Trailing slash dropped
    assert_eq!((azure.container.as_str(), azure.account.as_str(), azure.path.as_str()), ("box", "acct", "dir"));
    // A local path is not a cloud address - Purpose: Local handling continues
    assert!(cloud_location_parse("folder/file").unwrap().is_none());
    // Loop block: refuse poor addresses - Purpose: No guessing
    for poor in ["s3:///x", "s3://b//x", "s3://b/../x", "ftp://b/x"] { assert!(cloud_location_parse(poor).is_err(), "{poor}"); }
}

// Define a function called curl with arguments and a body - Purpose: Talk to a local emulator and return the status code
fn curl(arguments: &[&str], body: &[u8]) -> String {
    // Import the writer trait - Purpose: Send the body on standard input
    use std::io::Write;
    // Start the program - Purpose: Only loopback addresses are passed in
    let mut child = Command::new("curl").args(["-s", "-m", "20", "-o", "/dev/null", "-w", "%{http_code}", "--data-binary", "@-"]).args(arguments).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    // Send the body - Purpose: Binary safe
    child.stdin.take().unwrap().write_all(body).unwrap();
    // Return the status - Purpose: The caller checks it
    String::from_utf8_lossy(&child.wait_with_output().unwrap().stdout).to_string()
}

// Define a function called program with settings and arguments - Purpose: Run the real program with a clean set of emulator variables
fn program(environment: &[(&str, &str)], arguments: &[&str]) -> (i32, String) {
    // Run it - Purpose: A cleared environment means no real credential can be picked up
    let output = Command::new(env!("CARGO_BIN_EXE_name_drift_ledger")).env_clear().envs(environment.iter().copied()).args(arguments).output().unwrap();
    // Return code and both outputs - Purpose: Tests assert
    (output.status.code().unwrap(), String::from_utf8_lossy(&output.stdout).to_string() + &String::from_utf8_lossy(&output.stderr))
}

// Define a function called enabled - Purpose: Keep cargo test offline unless asked
fn enabled() -> bool {
    // Read the switch - Purpose: Only 1 turns it on
    let on = std::env::var("EMULATOR_TESTS").as_deref() == Ok("1");
    // Say when skipped - Purpose: A silent pass would mislead
    if !on { println!("SKIPPED: set EMULATOR_TESTS=1 to use the local emulators"); }
    // Return it - Purpose: The test returns early
    on
}

// Define a function called round_trip with a base address and settings - Purpose: The same checks for every platform after the inputs are in place
fn round_trip(base: &str, environment: &[(&str, &str)], writable: bool) {
    // Build the addresses - Purpose: Table, folder and a missing object
    let (table, folder, missing) = (format!("{base}/names.json"), format!("{base}/project"), format!("{base}/absent"));
    // Scan with the table and the folder in the store - Purpose: Read and list through the adapter
    let (code, out) = program(environment, &["scan", "--table", &table, "--path", &folder, "--evaluation_date", "2026-12-24"]);
    // Check the finding and its address - Purpose: Same answer as local
    assert!(code == 1 && out.contains(&format!("{folder}/run.sh:1:1: retirement_announced")) && out.contains("files scanned: 1"), "{code} {out}");
    // A missing folder is unreadable - Purpose: Exit 3
    assert_eq!(program(environment, &["scan", "--table", &table, "--path", &missing]).0, 3);
    // A missing table is a configuration error - Purpose: Exit 2
    assert_eq!(program(environment, &["validate", "--table", &missing]).0, 2);
    // Write the report when the look-alike accepts it - Purpose: Output to the store
    let report = format!("{base}/report.txt");
    // Try the write - Purpose: One emulator cannot accept it
    let (code, out) = program(environment, &["scan", "--table", &table, "--path", &folder, "--out", &report]);
    // Check by platform - Purpose: Record the limit honestly
    if writable {
        // The write succeeded - Purpose: Findings code
        assert_eq!(code, 1, "{out}");
        // Read it back through the program - Purpose: The report is a claims input, so reading proves it exists
        assert_eq!(program(environment, &["claims", "--path", &report]).0, 0);
    }
    // The write was refused - Purpose: The known limit of the look-alike
    else { assert_eq!(code, 3, "{out}"); }
}

// Name the script stored in each emulator - Purpose: One old name
const SCRIPT: &[u8] = b"gsutil ls\n";

// Define a function called bucket_name - Purpose: Unique names on the shared emulators
fn bucket_name() -> String { format!("name-drift-ledger-{}", std::process::id()) }

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the Amazon emulator test - Purpose: moto on port 5001
fn amazon_emulator_round_trip() {
    // Skip unless asked - Purpose: Offline by default
    if !enabled() { return; }
    // Name the bucket - Purpose: Unique
    let (bucket, host) = (bucket_name(), "http://127.0.0.1:5001");
    // Create the bucket - Purpose: Needed before writing
    assert_eq!(curl(&["-X", "PUT", &format!("{host}/{bucket}")], b""), "200");
    // Loop block: store the inputs - Purpose: Seed outside the adapter
    for (name, bytes) in [("names.json", include_bytes!("common/names.json").as_slice()), ("project/run.sh", SCRIPT)] {
        // Put one object - Purpose: The look-alike accepts unsigned requests
        assert_eq!(curl(&["-X", "PUT", "-H", "content-type: application/octet-stream", "-H", "x-amz-acl: public-read-write", &format!("{host}/{bucket}/{name}")], bytes), "200");
    }
    // Run the checks - Purpose: Dummy keys only
    round_trip(&format!("s3://{bucket}"), &[("AWS_ENDPOINT", host), ("AWS_ALLOW_HTTP", "true"), ("AWS_REGION", "us-east-1"), ("AWS_ACCESS_KEY_ID", "dummy"), ("AWS_SECRET_ACCESS_KEY", "dummy")], true);
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the Google emulator test - Purpose: fake-gcs-server on port 4443
fn google_emulator_round_trip() {
    // Skip unless asked - Purpose: Offline by default
    if !enabled() { return; }
    // Name the bucket - Purpose: Unique
    let (bucket, host) = (bucket_name(), "http://127.0.0.1:4443");
    // Create the bucket - Purpose: Needed before writing
    assert_eq!(curl(&["-X", "POST", "-H", "content-type: application/json", &format!("{host}/storage/v1/b")], format!("{{\"name\":\"{bucket}\"}}").as_bytes()), "200");
    // Loop block: store the inputs - Purpose: Seed through the emulator's own interface
    for (name, bytes) in [("names.json", include_bytes!("common/names.json").as_slice()), ("project%2Frun.sh", SCRIPT)] {
        // Upload one object - Purpose: Media upload
        assert_eq!(curl(&["-X", "POST", "-H", "content-type: application/octet-stream", &format!("{host}/upload/storage/v1/b/{bucket}/o?uploadType=media&name={name}")], bytes), "200");
    }
    // Run the checks - Purpose: The emulator refuses the adapter's upload, a known limit
    round_trip(&format!("gs://{bucket}"), &[("STORAGE_EMULATOR_HOST", "127.0.0.1:4443")], false);
}

// Define a function called azure_call - Purpose: Sign one request to the Azure look-alike with its public development key
fn azure_call(method: &str, path: &str, resource_query: &str, extra: &[(&str, String)], body: &[u8]) -> String {
    // Import the hashing pieces - Purpose: The signature is a keyed hash
    use base64::Engine;
    // Import the keyed hash trait - Purpose: Sign the text
    use hmac::{Hmac, Mac};
    // Fix a date - Purpose: The look-alike does not check clock skew
    let date = "Thu, 24 Dec 2026 00:00:00 GMT";
    // Build the length text - Purpose: Zero is written as empty
    let length = if body.is_empty() { String::new() } else { body.len().to_string() };
    // Collect the special headers in order - Purpose: Part of the signature
    let mut headers: Vec<(&str, String)> = vec![("x-ms-date", date.to_string()), ("x-ms-version", "2021-08-06".to_string())];
    // Add the extra ones - Purpose: Blob type
    headers.extend(extra.iter().cloned());
    // Sort them - Purpose: Required order
    headers.sort();
    // Join them - Purpose: One per line
    let canonical: String = headers.iter().map(|(name, value)| format!("{name}:{value}\n")).collect();
    // Build the text to sign - Purpose: The documented shared key layout
    let text = format!("{method}\n\n\n{length}\n\napplication/octet-stream\n\n\n\n\n\n\n{canonical}/devstoreaccount1/devstoreaccount1/{path}{resource_query}");
    // Sign it - Purpose: Keyed hash with the public key
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(&base64::engine::general_purpose::STANDARD.decode(AZURE_KEY).unwrap()).unwrap();
    // Feed the text - Purpose: Complete the hash
    mac.update(text.as_bytes());
    // Encode the signature - Purpose: Header form
    let signature = base64::engine::general_purpose::STANDARD.encode(mac.finalize().into_bytes());
    // Build the address - Purpose: Loopback only
    let url = format!("http://127.0.0.1:10000/devstoreaccount1/{path}{}", resource_query.replace('\n', "?").replace(':', "="));
    // Gather the curl arguments - Purpose: All signed headers are sent
    let mut arguments = vec!["-X".to_string(), method.to_string(), "-H".to_string(), "content-type: application/octet-stream".to_string(), "-H".to_string(), format!("Authorization: SharedKey devstoreaccount1:{signature}")];
    // Loop block: add each header - Purpose: Match the signature
    for (name, value) in &headers { arguments.extend(["-H".to_string(), format!("{name}: {value}")]); }
    // Add the address - Purpose: Last
    arguments.push(url);
    // Send it - Purpose: Return the status
    curl(&arguments.iter().map(String::as_str).collect::<Vec<_>>(), body)
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the Azure emulator test - Purpose: Azurite on port 10000
fn azure_emulator_round_trip() {
    // Skip unless asked - Purpose: Offline by default
    if !enabled() { return; }
    // Name the container - Purpose: Unique
    let container = bucket_name();
    // Create the container - Purpose: Needed before writing
    assert_eq!(azure_call("PUT", &container, "\nrestype:container", &[], b""), "201");
    // Loop block: store the inputs - Purpose: Block blobs
    for (name, bytes) in [("names.json", include_bytes!("common/names.json").as_slice()), ("project/run.sh", SCRIPT)] {
        // Upload one blob - Purpose: Seed outside the adapter
        assert_eq!(azure_call("PUT", &format!("{container}/{name}"), "", &[("x-ms-blob-type", "BlockBlob".to_string())], bytes), "201");
    }
    // Run the checks - Purpose: The standard variable selects the look-alike
    round_trip(&format!("abfss://{container}"), &[("AZURE_STORAGE_USE_EMULATOR", "true")], true);
}

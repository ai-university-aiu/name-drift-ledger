//! Arguments, commands and exit codes.
// Import the argument reader - Purpose: Standard parsing
use clap::{Args, Parser, Subcommand, ValueEnum};
// Import the date type - Purpose: Evaluation date
use crate::calendar_date::CalendarDate;
// Import the claim checker - Purpose: The claims command
use crate::claims::claims_check_line;
// Import the walker - Purpose: Read the inputs
use crate::document_walker::document_walker_visit;
// Import the error type - Purpose: Exit codes
use crate::error_model::{Outcome, ToolError};
// Import the marker reader - Purpose: Suppressed claims
use crate::ignore_marker::ignore_marker_reason;
// Import the inventory - Purpose: The inventory command
use crate::inventory::{inventory_count_document, inventory_rows, Tally};
// Import the matcher - Purpose: Name finding
use crate::name_matcher::NameMatcher;
// Import the table pieces - Purpose: Load and verify
use crate::name_table::{name_table_parse, name_table_verify, NameTable, MAXIMUM_TABLE_BYTES};
// Import the report shapes - Purpose: Output
use crate::report_writer::{ClaimFinding, Ignored, Report, TableSummary};
// Import the scanner - Purpose: The scan command
use crate::scanner::scanner_scan_document;
// Import the storage door - Purpose: All input and output
use crate::storage_adapter::{ReadResult, StorageAdapter};

// Name the version - Purpose: Printed in reports
const TOOL_VERSION: &str = env!("CARGO_PKG_VERSION");
// Name the findings limit - Purpose: Bound the report
const MAXIMUM_FINDINGS: usize = 100_000;

// Derive the parser - Purpose: Read the command
#[derive(Parser)]
// Name the program - Purpose: Help text
#[command(name = "name_drift_ledger", version, about = "Find renamed and retired names, and claims without a date or source.")]
// Define the command wrapper - Purpose: One subcommand
struct Arguments {
    // The subcommand - Purpose: What to do
    #[command(subcommand)]
    // Store it - Purpose: Dispatch
    command: Command,
}

// Derive the choice type - Purpose: Text or JSON
#[derive(Clone, Copy, ValueEnum)]
// Define the output forms - Purpose: People and programs
enum OutputFormat {
    // For people - Purpose: Default
    Text,
    // For programs - Purpose: Published schema
    Json,
}

// Derive shared options - Purpose: Every command has them
#[derive(Args)]
// Define output options - Purpose: Form and place
struct Output {
    // The form - Purpose: text or json
    #[arg(long = "output_format", value_enum, default_value = "text")]
    // Store it - Purpose: Used when writing
    output_format: OutputFormat,
    // The place - Purpose: Standard output when absent
    #[arg(long = "out")]
    // Store it - Purpose: Used when writing
    out: Option<String>,
}

// Derive table options - Purpose: Three commands use them
#[derive(Args)]
// Define the table options - Purpose: Table and optional signature
struct TableOptions {
    // The table location - Purpose: Required
    #[arg(long = "table")]
    // Store it - Purpose: Read first
    table: String,
    // The trusted key - Purpose: Given by the user, never taken from the table
    #[arg(long = "public_key")]
    // Store it - Purpose: Pairs with the signature
    public_key: Option<String>,
    // The signature - Purpose: Over the exact table bytes
    #[arg(long)]
    // Store it - Purpose: Pairs with the key
    signature: Option<String>,
}

// Derive input options - Purpose: Three commands read files
#[derive(Args)]
// Define the input options - Purpose: Path, exclusions and date
struct InputOptions {
    // The folder or file - Purpose: Required
    #[arg(long)]
    // Store it - Purpose: Walked
    path: String,
    // Names to leave out - Purpose: May repeat
    #[arg(long = "exclude_name")]
    // Store them - Purpose: Given to the walker
    exclude_name: Vec<String>,
    // The day to judge against - Purpose: Defaults to today
    #[arg(long = "evaluation_date")]
    // Store it - Purpose: Checked later
    evaluation_date: Option<String>,
}

// Derive the commands - Purpose: Four jobs
#[derive(Subcommand)]
// Define the commands - Purpose: The published contract
enum Command {
    // Find old names - Purpose: Mode one
    Scan { #[command(flatten)] table: TableOptions, #[command(flatten)] input: InputOptions, #[command(flatten)] output: Output },
    // Check claim tags - Purpose: Mode two
    Claims { #[command(flatten)] input: InputOptions, #[arg(long = "maximum_age_days", default_value_t = 365)] maximum_age_days: u64, #[command(flatten)] output: Output },
    // List services - Purpose: Dependency inventory
    Inventory { #[command(flatten)] table: TableOptions, #[command(flatten)] input: InputOptions, #[command(flatten)] output: Output },
    // Check a table - Purpose: Before trusting it
    Validate { #[command(flatten)] table: TableOptions, #[command(flatten)] output: Output },
}

// Define a function called read_small - Purpose: Read a table, key or signature; any failure is a configuration error
fn read_small(storage: &dyn StorageAdapter, location: &str) -> Outcome<Vec<u8>> {
    // Read within the table limit - Purpose: Bounded
    match storage.storage_adapter_read(location, MAXIMUM_TABLE_BYTES) {
        // Good - Purpose: Use it
        Ok(ReadResult::Bytes(bytes)) => Ok(bytes),
        // Too large - Purpose: Refuse
        Ok(ReadResult::TooLarge) => Err(ToolError::tool_error_configuration(&format!("{location} is larger than 4 mebibytes"))),
        // Unreadable - Purpose: The contract says exit 2 for the table
        Err(problem) => Err(ToolError::tool_error_configuration(&problem.message)),
    }
}

// Define a function called load_table - Purpose: Read, verify and check the table
fn load_table(storage: &dyn StorageAdapter, options: &TableOptions) -> Outcome<(NameTable, TableSummary)> {
    // Read the table - Purpose: Exact bytes are signed
    let bytes = read_small(storage, &options.table)?;
    // Verify when asked - Purpose: Both parts or neither
    let status = match (&options.public_key, &options.signature) {
        // Both given - Purpose: Check before parsing
        (Some(key), Some(signature)) => { name_table_verify(&bytes, &read_small(storage, key)?, &read_small(storage, signature)?)?; "verified" }
        // Neither given - Purpose: Say so in the report
        (None, None) => "not_checked",
        // Half a pair - Purpose: It would check nothing
        _ => return Err(ToolError::tool_error_configuration("--public_key and --signature must be given together")),
    };
    // Check the content - Purpose: Schema rules
    let table = name_table_parse(&bytes)?;
    // Summarise - Purpose: For reports
    let summary = TableSummary { table_version: table.table_version.clone(), as_of_date: table.as_of_date.clone(), signature_status: status.to_string() };
    // Return both - Purpose: Done
    Ok((table, summary))
}

// Define a function called evaluation_date - Purpose: Parse the option or use today
fn evaluation_date(text: &Option<String>) -> Outcome<CalendarDate> {
    // Choose - Purpose: A bad date is a configuration error
    match text { Some(text) => CalendarDate::calendar_date_parse(text).ok_or_else(|| ToolError::tool_error_configuration("--evaluation_date must be a real date written year-month-day")), None => Ok(CalendarDate::calendar_date_today()) }
}

// Define a function called bounded - Purpose: Stop before the report grows without limit
fn bounded(count: usize) -> Outcome<()> {
    // Compare with the limit - Purpose: Exit 3
    if count > MAXIMUM_FINDINGS { Err(ToolError::tool_error_input("more than 100000 results; narrow the path")) } else { Ok(()) }
}

// Define a function called build_report - Purpose: Run one command
fn build_report(command: Command, storage: &dyn StorageAdapter) -> Outcome<(Report, Output)> {
    // Choose the command - Purpose: Four paths
    match command {
        // Scan - Purpose: Old names
        Command::Scan { table: options, input, output } => {
            // Fix the date - Purpose: Same for every file
            let evaluation = evaluation_date(&input.evaluation_date)?;
            // Load the table first - Purpose: No file is touched with a bad table
            let (table, summary) = load_table(storage, &options)?;
            // Build the matcher - Purpose: Once
            let matcher = NameMatcher::name_matcher_new(&table);
            // Collect results - Purpose: Across files
            let (mut findings, mut ignored) = (Vec::new(), Vec::new());
            // Walk the inputs - Purpose: Scan each file
            let walked = document_walker_visit(storage, &input.path, &input.exclude_name, Some(&options.table), &mut |location, text| {
                // Scan the file - Purpose: Add results
                scanner_scan_document(location, text, &table, &matcher, evaluation, &mut findings, &mut ignored);
                // Enforce the limit - Purpose: Bounded report
                bounded(findings.len() + ignored.len())
            // Finish the walk - Purpose: Stop on any read failure
            })?;
            // Return the report - Purpose: Done
            Ok((Report::ScanReport { tool_version: TOOL_VERSION.into(), evaluation_date: evaluation.calendar_date_text(), table: summary, files_scanned: walked.files_scanned, files_skipped: walked.files_skipped, findings, ignored }, output))
        }
        // Claims - Purpose: Tagged claims
        Command::Claims { input, maximum_age_days, output } => {
            // Fix the date - Purpose: Ages are measured from it
            let evaluation = evaluation_date(&input.evaluation_date)?;
            // Collect results - Purpose: Across files
            let (mut findings, mut ignored, mut checked) = (Vec::new(), Vec::new(), 0usize);
            // Walk the inputs - Purpose: Check each file
            let walked = document_walker_visit(storage, &input.path, &input.exclude_name, None, &mut |location, text| {
                // Remember the line above - Purpose: For the next line marker
                let mut previous = None;
                // Loop block: walk the lines - Purpose: Numbers start at one
                for (number, line) in text.lines().enumerate() {
                    // Check the marks - Purpose: Most lines have none
                    let claims = claims_check_line(line, evaluation, maximum_age_days);
                    // Read a marker only when needed - Purpose: Suppression
                    let reason = if claims.is_empty() { None } else { ignore_marker_reason(line, previous) };
                    // Loop block: record each claim - Purpose: Suppressed or checked
                    for claim in claims {
                        // Conditional block: suppressed - Purpose: Keep the reason
                        if let Some(reason) = &reason { ignored.push(Ignored { location: location.into(), line: number + 1, matched_text: "volatile_claim".into(), reason: reason.clone() }); continue; }
                        // Count it - Purpose: Shown in the report
                        checked += 1;
                        // Add one finding per problem - Purpose: Each is fixed separately
                        findings.extend(claim.problems.iter().map(|problem| ClaimFinding { location: location.into(), line: number + 1, column: claim.column, classification: problem.to_string(), as_of: claim.as_of.clone(), source: claim.source.clone(), age_days: claim.age_days }));
                    }
                    // Keep this line - Purpose: Line above the next
                    previous = Some(line);
                }
                // Enforce the limit - Purpose: Bounded report
                bounded(findings.len() + ignored.len())
            // Finish the walk - Purpose: Stop on any read failure
            })?;
            // Return the report - Purpose: Done
            Ok((Report::ClaimsReport { tool_version: TOOL_VERSION.into(), evaluation_date: evaluation.calendar_date_text(), maximum_age_days, files_scanned: walked.files_scanned, files_skipped: walked.files_skipped, claims_checked: checked, findings, ignored }, output))
        }
        // Inventory - Purpose: Services mentioned
        Command::Inventory { table: options, input, output } => {
            // Fix the date - Purpose: Printed
            let evaluation = evaluation_date(&input.evaluation_date)?;
            // Load the table - Purpose: Names to count
            let (table, summary) = load_table(storage, &options)?;
            // Build the matcher - Purpose: Once
            let matcher = NameMatcher::name_matcher_new(&table);
            // Start the tally - Purpose: Across files
            let mut tally = Tally::new();
            // Walk the inputs - Purpose: Count each file
            let walked = document_walker_visit(storage, &input.path, &input.exclude_name, Some(&options.table), &mut |location, text| {
                // Count the file - Purpose: Add to groups
                inventory_count_document(location, text, &table, &matcher, &mut tally);
                // Nothing to bound here - Purpose: Groups are bounded by the table and files by the walker
                Ok(())
            // Finish the walk - Purpose: Stop on any read failure
            })?;
            // Return the report - Purpose: Done
            Ok((Report::InventoryReport { tool_version: TOOL_VERSION.into(), evaluation_date: evaluation.calendar_date_text(), table: summary, files_scanned: walked.files_scanned, files_skipped: walked.files_skipped, services: inventory_rows(tally) }, output))
        }
        // Validate - Purpose: Table only
        Command::Validate { table: options, output } => {
            // Load the table - Purpose: All checks happen here
            let (table, summary) = load_table(storage, &options)?;
            // Return the report - Purpose: Accepted
            Ok((Report::ValidateReport { tool_version: TOOL_VERSION.into(), table: summary, entry_count: table.entries.len() }, output))
        }
    }
}

// Define a function called run - Purpose: Build and deliver the report
fn run(command: Command, storage: &dyn StorageAdapter, standard_out: &mut Vec<u8>) -> Outcome<i32> {
    // Build it - Purpose: Errors pass up
    let (report, output) = build_report(command, storage)?;
    // Render it - Purpose: Chosen form
    let rendered = match output.output_format {
        // Text - Purpose: People
        OutputFormat::Text => report.report_as_text(),
        // JSON - Purpose: Programs
        OutputFormat::Json => serde_json::to_string_pretty(&report).map_err(|_| ToolError::tool_error_internal("the report could not be written"))? + "\n",
    };
    // Deliver it - Purpose: File or standard output
    match &output.out { Some(location) => storage.storage_adapter_write(location, rendered.as_bytes())?, None => standard_out.extend_from_slice(rendered.as_bytes()) }
    // Choose the code - Purpose: 1 means findings
    Ok(i32::from(report.report_has_findings()))
}

// Define a function called command_line_execute - Purpose: The whole program as a function, giving the exit code
pub fn command_line_execute(arguments: &[String], storage: &dyn StorageAdapter, standard_out: &mut Vec<u8>, standard_error: &mut Vec<u8>) -> i32 {
    // Parse the arguments - Purpose: The program name is added back
    let parsed = Arguments::try_parse_from(std::iter::once("name_drift_ledger".to_string()).chain(arguments.iter().cloned()));
    // Run or report - Purpose: Every path gives a code
    let outcome = match parsed {
        // Good arguments - Purpose: Run
        Ok(parsed) => run(parsed.command, storage, standard_out),
        // Help or version - Purpose: Not an error
        Err(help) if !help.use_stderr() => { standard_out.extend_from_slice(help.to_string().as_bytes()); Ok(0) }
        // Bad arguments - Purpose: Configuration error
        Err(problem) => Err(ToolError::tool_error_configuration(&problem.to_string())),
    };
    // Give the code, writing a structured error when needed - Purpose: Programs can read failures
    outcome.unwrap_or_else(|problem| {
        // Build the error object - Purpose: Published schema
        let object = serde_json::json!({"report_type": "error_response", "error_kind": problem.tool_error_kind_name(), "message": problem.message, "exit_code": problem.tool_error_exit_code()});
        // Write it - Purpose: Standard error
        standard_error.extend_from_slice(format!("{object}\n").as_bytes());
        // Return the code - Purpose: Published contract
        problem.tool_error_exit_code()
    })
}

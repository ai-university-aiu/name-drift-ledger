//! Report shapes and their text form.
// Import the writing trait - Purpose: Reports become JSON
use serde::Serialize;

// Derive helpers - Purpose: Write as JSON
#[derive(Serialize)]
// Define the table summary - Purpose: A reader can judge the table
pub struct TableSummary {
    // The version label - Purpose: From the table
    pub table_version: String,
    // The table date - Purpose: From the table
    pub as_of_date: String,
    // verified or not_checked - Purpose: Say what was checked
    pub signature_status: String,
}

// Derive helpers - Purpose: Write as JSON
#[derive(Serialize)]
// Define a skipped file - Purpose: Nothing is skipped silently
pub struct Skipped {
    // Where - Purpose: Name the file
    pub location: String,
    // Why - Purpose: Name the reason
    pub reason: String,
}

// Derive helpers - Purpose: Write as JSON
#[derive(Serialize)]
// Define a name finding - Purpose: One stale name in one place
pub struct NameFinding {
    // The file - Purpose: Place
    pub location: String,
    // The line - Purpose: Place
    pub line: usize,
    // The column - Purpose: Place
    pub column: usize,
    // The text as written - Purpose: Recognise it
    pub matched_text: String,
    // What kind of problem - Purpose: Decide what to do
    pub classification: String,
    // Table entries - Purpose: Trace to the table
    pub entry_identifiers: Vec<String>,
    // Candidate replacements - Purpose: Advice
    pub replacements: Vec<String>,
    // Change dates - Purpose: How urgent
    pub retirement_dates: Vec<String>,
    // Sources - Purpose: Proof
    pub source_links: Vec<String>,
}

// Derive helpers - Purpose: Write as JSON
#[derive(Serialize)]
// Define an ignored place - Purpose: Suppressions stay visible
pub struct Ignored {
    // The file - Purpose: Place
    pub location: String,
    // The line - Purpose: Place
    pub line: usize,
    // The text - Purpose: What was suppressed
    pub matched_text: String,
    // The reason given - Purpose: Why
    pub reason: String,
}

// Derive helpers - Purpose: Write as JSON
#[derive(Serialize)]
// Define a claim finding - Purpose: One claim problem in one place
pub struct ClaimFinding {
    // The file - Purpose: Place
    pub location: String,
    // The line - Purpose: Place
    pub line: usize,
    // The column - Purpose: Place
    pub column: usize,
    // What kind of problem - Purpose: Decide what to do
    pub classification: String,
    // The stated date - Purpose: Context
    pub as_of: Option<String>,
    // The stated source - Purpose: Context
    pub source: Option<String>,
    // The age - Purpose: How stale
    pub age_days: Option<i64>,
}

// Derive helpers - Purpose: Write as JSON
#[derive(Serialize)]
// Define a service count - Purpose: One inventory row
pub struct Service {
    // The service name - Purpose: Grouping key
    pub service: String,
    // outdated or current - Purpose: Quick reading
    pub status: String,
    // Uses of the current name - Purpose: Count
    pub current_mentions: usize,
    // Uses of old names - Purpose: Count
    pub outdated_mentions: usize,
    // Files - Purpose: Where to look
    pub files: Vec<String>,
}

// Derive helpers - Purpose: Write as JSON
#[derive(Serialize)]
// Define the report - Purpose: One shape per command
#[serde(tag = "report_type", rename_all = "snake_case")]
// List the report kinds - Purpose: Each names its type
pub enum Report {
    // Result of scan - Purpose: Name findings
    ScanReport { tool_version: String, evaluation_date: String, table: TableSummary, files_scanned: usize, files_skipped: Vec<Skipped>, findings: Vec<NameFinding>, ignored: Vec<Ignored> },
    // Result of claims - Purpose: Claim findings
    ClaimsReport { tool_version: String, evaluation_date: String, maximum_age_days: u64, files_scanned: usize, files_skipped: Vec<Skipped>, claims_checked: usize, findings: Vec<ClaimFinding>, ignored: Vec<Ignored> },
    // Result of inventory - Purpose: Service list
    InventoryReport { tool_version: String, evaluation_date: String, table: TableSummary, files_scanned: usize, files_skipped: Vec<Skipped>, services: Vec<Service> },
    // Result of validate - Purpose: Table accepted
    ValidateReport { tool_version: String, table: TableSummary, entry_count: usize },
}

// Define a function called visible - Purpose: Keep control characters from scanned files off the terminal
fn visible(text: &str) -> String {
    // Replace control characters - Purpose: A file name or line could carry terminal codes
    text.chars().map(|character| if character.is_control() { '?' } else { character }).collect()
}

// Implement the report - Purpose: Exit code and text form
impl Report {
    // Say whether anything was found - Purpose: Chooses exit 0 or 1
    pub fn report_has_findings(&self) -> bool {
        // Choose by kind - Purpose: Each kind has its own list
        match self {
            // Scan - Purpose: Any finding
            Report::ScanReport { findings, .. } => !findings.is_empty(),
            // Claims - Purpose: Any finding
            Report::ClaimsReport { findings, .. } => !findings.is_empty(),
            // Inventory - Purpose: Any outdated mention
            Report::InventoryReport { services, .. } => services.iter().any(|service| service.outdated_mentions > 0),
            // Validate - Purpose: Never a finding
            Report::ValidateReport { .. } => false,
        }
    }
    // Write the form for people - Purpose: One line per item
    pub fn report_as_text(&self) -> String {
        // Collect lines - Purpose: Join at the end
        let mut lines: Vec<String> = Vec::new();
        // Make the table line writer - Purpose: Shared by three reports
        let table_line = |table: &TableSummary, date: &str| format!("table {} dated {} (signature {}), evaluated on {date}", visible(&table.table_version), table.as_of_date, table.signature_status);
        // Make the skip line writer - Purpose: Shared by three reports
        let skip_lines = |scanned: usize, skipped: &[Skipped]| std::iter::once(format!("files scanned: {scanned}, files skipped: {}", skipped.len())).chain(skipped.iter().map(|item| format!("skipped {}: {}", visible(&item.location), item.reason))).collect::<Vec<_>>();
        // Choose by kind - Purpose: Each report has its own lines
        match self {
            // Scan lines - Purpose: Place, class, name and advice
            Report::ScanReport { evaluation_date, table, files_scanned, files_skipped, findings, ignored, .. } => {
                // Add the findings - Purpose: Main content
                lines.extend(findings.iter().map(|found| format!("{}:{}:{}: {}: \"{}\" -> {} (changed {}, {})", visible(&found.location), found.line, found.column, found.classification, visible(&found.matched_text), visible(&found.replacements.join(" or ")), found.retirement_dates.join(", "), visible(&found.source_links.join(", ")))));
                // Add the suppressions - Purpose: Stay visible
                lines.extend(ignored.iter().map(|item| format!("{}:{}: ignored \"{}\": {}", visible(&item.location), item.line, visible(&item.matched_text), visible(&item.reason))));
                // Add the summary - Purpose: Counts and table
                lines.extend(skip_lines(*files_scanned, files_skipped));
                // Add the table line - Purpose: Version and date
                lines.push(format!("findings: {}, {}", findings.len(), table_line(table, evaluation_date)));
            }
            // Claim lines - Purpose: Place and class
            Report::ClaimsReport { evaluation_date, maximum_age_days, files_scanned, files_skipped, claims_checked, findings, ignored, .. } => {
                // Add the findings - Purpose: Main content
                lines.extend(findings.iter().map(|found| format!("{}:{}:{}: {}{}", visible(&found.location), found.line, found.column, found.classification, found.age_days.map(|age| format!(" ({age} days old)")).unwrap_or_default())));
                // Add the suppressions - Purpose: Stay visible
                lines.extend(ignored.iter().map(|item| format!("{}:{}: ignored claim: {}", visible(&item.location), item.line, visible(&item.reason))));
                // Add the skip summary - Purpose: Counts
                lines.extend(skip_lines(*files_scanned, files_skipped));
                // Add the totals - Purpose: Limit and date
                lines.push(format!("claims checked: {claims_checked}, findings: {}, limit {maximum_age_days} days, evaluated on {evaluation_date}", findings.len()));
            }
            // Inventory lines - Purpose: One row per service
            Report::InventoryReport { evaluation_date, table, files_scanned, files_skipped, services, .. } => {
                // Add the rows - Purpose: Main content
                lines.extend(services.iter().map(|row| format!("{}: {} (current {}, outdated {}) in {}", visible(&row.service), row.status, row.current_mentions, row.outdated_mentions, visible(&row.files.join(", ")))));
                // Add the skip summary - Purpose: Counts
                lines.extend(skip_lines(*files_scanned, files_skipped));
                // Add the table line - Purpose: Version and date
                lines.push(table_line(table, evaluation_date));
            }
            // Validate line - Purpose: Say it was accepted
            Report::ValidateReport { table, entry_count, .. } => lines.push(format!("table accepted: {entry_count} entries, version {}, dated {}, signature {}", visible(&table.table_version), table.as_of_date, table.signature_status)),
        }
        // Join with line ends - Purpose: Final text
        lines.join("\n") + "\n"
    }
}

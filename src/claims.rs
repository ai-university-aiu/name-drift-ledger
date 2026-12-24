//! Checking the tags of author marked claims.
// Import the date type - Purpose: Age of a claim
use crate::calendar_date::CalendarDate;
// Import the bracket and word helpers - Purpose: Same rules as ignore markers
use crate::ignore_marker::{bracket_body, word_positions};

// Define the mark word - Purpose: The author writes it
pub const CLAIM_MARK: &str = "volatile_claim";

// Derive helpers - Purpose: Compare results in tests
#[derive(Debug, PartialEq)]
// Define one checked claim - Purpose: Problems are empty for a good claim
pub struct Claim {
    // Character column - Purpose: Place
    pub column: usize,
    // The problems - Purpose: A claim can lack both date and source
    pub problems: Vec<&'static str>,
    // The stated date - Purpose: Shown
    pub as_of: Option<String>,
    // The stated source - Purpose: Shown
    pub source: Option<String>,
    // The age in days - Purpose: Shown
    pub age_days: Option<i64>,
}

// Define a function called claims_check_line - Purpose: Check every mark in one line
pub fn claims_check_line(line: &str, evaluation: CalendarDate, maximum_age_days: u64) -> Vec<Claim> {
    // Visit every whole word mark - Purpose: One result each
    word_positions(line, CLAIM_MARK).map(|position| {
        // Start a clean claim - Purpose: Add problems below
        let mut claim = Claim { column: line[..position].chars().count() + 1, problems: Vec::new(), as_of: None, source: None, age_days: None };
        // Take what follows - Purpose: The bracket must come at once
        let rest = &line[position + CLAIM_MARK.len()..];
        // Conditional block: no bracket - Purpose: Marked but untagged
        if !rest.starts_with('(') { claim.problems.push("untagged"); return claim; }
        // Conditional block: no closing bracket - Purpose: Tags must be on one line
        let Some(body) = bracket_body(rest) else { claim.problems.push("unclosed_marker"); return claim; };
        // Loop block: read name and value pairs - Purpose: Semicolons separate them
        for part in body.split(';') {
            // Split at the first equals sign - Purpose: Addresses may hold more
            let Some((name, value)) = part.split_once('=') else { continue };
            // Keep non empty values - Purpose: An empty tag is a missing tag
            let value = Some(value.trim().to_string()).filter(|value| !value.is_empty());
            // Store by name - Purpose: Other names are ignored
            match name.trim() { "as_of" => claim.as_of = value, "source" => claim.source = value, _ => {} }
        }
        // Check the date - Purpose: Present, real, not future, not old
        match claim.as_of.as_deref().map(CalendarDate::calendar_date_parse) {
            // No date - Purpose: Report it
            None => claim.problems.push("missing_as_of"),
            // Unreadable date - Purpose: Report it
            Some(None) => claim.problems.push("invalid_date"),
            // Real date - Purpose: Compare with the evaluation date
            Some(Some(date)) => {
                // Count the age - Purpose: Negative means the future
                let age = evaluation.calendar_date_days_since(date);
                // Store the age - Purpose: Shown in reports
                claim.age_days = Some(age);
                // Report a future date - Purpose: It cannot have been checked yet
                if age < 0 { claim.problems.push("future_date"); } else if age as u64 > maximum_age_days { claim.problems.push("stale"); }
            }
        }
        // Require a source - Purpose: A date alone proves nothing
        if claim.source.is_none() { claim.problems.push("missing_source"); }
        // Return the claim - Purpose: Done
        claim
    // Gather the claims - Purpose: Close the loop over marks
    }).collect()
}

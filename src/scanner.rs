//! Name findings for one document.
// Import the date type - Purpose: Past or announced
use crate::calendar_date::CalendarDate;
// Import the marker reader - Purpose: Suppressions
use crate::ignore_marker::ignore_marker_reason;
// Import the matcher - Purpose: Find names
use crate::name_matcher::NameMatcher;
// Import the table types - Purpose: Entry details
use crate::name_table::{ChangeKind, NameEntry, NameTable};
// Import the report pieces - Purpose: Build findings
use crate::report_writer::{Ignored, NameFinding};

// Define a function called classify - Purpose: Choose one class for a match
fn classify(entries: &[&NameEntry], evaluation: CalendarDate) -> &'static str {
    // Several meanings come first - Purpose: Never choose for the reader
    if entries.len() > 1 || entries[0].ambiguous { return "ambiguous"; }
    // A later date is only announced - Purpose: The old name still works today
    if CalendarDate::calendar_date_parse(&entries[0].retirement_date).is_some_and(|date| date > evaluation) { return "retirement_announced"; }
    // Otherwise name the kind - Purpose: From the table
    match entries[0].change_kind { ChangeKind::Renamed => "renamed", ChangeKind::Retired => "retired", ChangeKind::CommandReplaced => "command_replaced" }
}

// Define a function called scanner_scan_document - Purpose: Add the findings and suppressions of one file
pub fn scanner_scan_document(location: &str, text: &str, table: &NameTable, matcher: &NameMatcher, evaluation: CalendarDate, findings: &mut Vec<NameFinding>, ignored: &mut Vec<Ignored>) {
    // Remember the line above - Purpose: For the next line marker
    let mut previous = None;
    // Loop block: walk the lines - Purpose: Numbers start at one
    for (number, line) in text.lines().enumerate() {
        // Keep only old name matches - Purpose: Current names are fine
        let found: Vec<_> = matcher.name_matcher_find(line).into_iter().filter(|found| !found.is_current).collect();
        // Read a marker only when needed - Purpose: Most lines have no match
        let reason = if found.is_empty() { None } else { ignore_marker_reason(line, previous) };
        // Loop block: record each match - Purpose: Suppressed or found
        for one in found {
            // Conditional block: suppressed - Purpose: Keep the reason visible
            if let Some(reason) = &reason {
                // Record it - Purpose: Not a finding
                ignored.push(Ignored { location: location.to_string(), line: number + 1, matched_text: one.matched_text, reason: reason.clone() });
                // Go to the next match - Purpose: Done with this one
                continue;
            }
            // Gather the entries - Purpose: Details for the report
            let entries: Vec<&NameEntry> = one.entries.iter().map(|index| &table.entries[*index]).collect();
            // Add the finding - Purpose: Everything the reader needs
            findings.push(NameFinding {
                // Set the file - Purpose: Where it is
                location: location.to_string(),
                // Set the line - Purpose: Counted from one
                line: number + 1,
                // Set the column - Purpose: Counted from one
                column: one.column,
                // Set the text - Purpose: As written
                matched_text: one.matched_text,
                // Set the class - Purpose: What kind of problem
                classification: classify(&entries, evaluation).to_string(),
                // List the entries - Purpose: Trace to the table
                entry_identifiers: entries.iter().map(|entry| entry.entry_identifier.clone()).collect(),
                // List the advice - Purpose: Replacement, else new name
                replacements: entries.iter().map(|entry| entry.replacement.clone().or_else(|| entry.new_name.clone()).unwrap_or_else(|| "no replacement listed".to_string())).collect(),
                // List the dates - Purpose: One per entry
                retirement_dates: entries.iter().map(|entry| entry.retirement_date.clone()).collect(),
                // List the sources - Purpose: One per entry
                source_links: entries.iter().map(|entry| entry.source_link.clone()).collect(),
            });
        }
        // Keep this line - Purpose: It is the line above the next
        previous = Some(line);
    }
}

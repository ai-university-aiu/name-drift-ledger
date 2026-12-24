//! The list of services the files mention.
// Import the ordered map and set - Purpose: Stable output
use std::collections::{BTreeMap, BTreeSet};
// Import the marker reader - Purpose: Same suppressions as the scan
use crate::ignore_marker::ignore_marker_reason;
// Import the matcher - Purpose: Find names
use crate::name_matcher::NameMatcher;
// Import the table - Purpose: Grouping names
use crate::name_table::NameTable;
// Import the report row - Purpose: Output shape
use crate::report_writer::Service;

// Define the tally - Purpose: Current count, outdated count and files per service
pub type Tally = BTreeMap<String, (usize, usize, BTreeSet<String>)>;

// Define a function called inventory_count_document - Purpose: Add one file to the tally
pub fn inventory_count_document(location: &str, text: &str, table: &NameTable, matcher: &NameMatcher, tally: &mut Tally) {
    // Keep the lines - Purpose: Markers look at the line above
    let lines: Vec<&str> = text.lines().collect();
    // Loop block: walk every match of every line - Purpose: Old and current names
    for (number, found) in text.lines().enumerate().flat_map(|(number, line)| matcher.name_matcher_find(line).into_iter().map(move |found| (number, found))) {
        // Leave out a suppressed old name - Purpose: Agree with the scan command
        if !found.is_current && ignore_marker_reason(lines[number], number.checked_sub(1).map(|above| lines[above])).is_some() { continue; }
        // Decide ambiguity - Purpose: An ambiguous name stays under its own name
        let ambiguous = !found.is_current && (found.entries.len() > 1 || table.entries[found.entries[0]].ambiguous);
        // Group by the new name, else the old one, once per match - Purpose: Shared new names count once
        let services: BTreeSet<&String> = found.entries.iter().map(|index| &table.entries[*index]).map(|entry| if ambiguous { &entry.old_name } else { entry.new_name.as_ref().unwrap_or(&entry.old_name) }).collect();
        // Loop block: add to each group - Purpose: Ambiguous matches touch several
        for service in services {
            // Find the row - Purpose: Make it when new
            let row = tally.entry(service.clone()).or_default();
            // Count by kind - Purpose: Current or outdated
            if found.is_current { row.0 += 1; } else { row.1 += 1; }
            // Note the file - Purpose: Where to look
            row.2.insert(location.to_string());
        }
    }
}

// Define a function called inventory_rows - Purpose: Turn the tally into report rows
pub fn inventory_rows(tally: Tally) -> Vec<Service> {
    // Map each group - Purpose: Already sorted by name
    tally.into_iter().map(|(service, (current, outdated, files))| Service { service, status: if outdated > 0 { "outdated" } else { "current" }.to_string(), current_mentions: current, outdated_mentions: outdated, files: files.into_iter().collect() }).collect()
}

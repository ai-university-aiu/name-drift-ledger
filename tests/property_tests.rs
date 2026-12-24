// Property tests: statements that must hold for any text.
// Bring in the shared helpers - Purpose: One table
mod common;
// Import the matcher, table and claim checker - Purpose: The parts under test
use name_drift_ledger::{calendar_date::CalendarDate, claims::claims_check_line, name_matcher::NameMatcher, name_table::name_table_parse};
// Import proptest - Purpose: Generate random inputs
use proptest::prelude::*;

// Build the properties - Purpose: Each runs many random cases
proptest! {
    // Mark as a test - Purpose: Run by cargo test
    #[test]
    // Define the no crash property - Purpose: Any line is handled and columns stay inside the line
    fn any_line_is_handled(line in "[ \ta-zA-ZäÖ0-9_();=.-]{0,60}(gsutil|Azure AD|volatile_claim\\(|as_of=)?.{0,30}") {
        // Load the table - Purpose: Real entries
        let table = name_table_parse(common::TABLE.as_bytes()).unwrap();
        // Loop block: check every match - Purpose: Column must point into the line
        for found in NameMatcher::name_matcher_new(&table).name_matcher_find(&line) {
            // Check the column - Purpose: One based and within range
            prop_assert!(found.column >= 1 && found.column <= line.chars().count());
        }
        // Check claims twice - Purpose: Deterministic and no crash
        let day = CalendarDate::calendar_date_parse("2026-12-24").unwrap();
        // Compare the two runs - Purpose: Same input same answer
        prop_assert_eq!(claims_check_line(&line, day, 365), claims_check_line(&line, day, 365));
    }

    // Mark as a test - Purpose: Run by cargo test
    #[test]
    // Define the current name property - Purpose: A current name is never outdated
    fn current_name_is_never_outdated(before in "[a-z ,.]{0,20}", after in "[ ,.][a-z ,.]{0,20}") {
        // Load the table - Purpose: Real entries
        let table = name_table_parse(common::TABLE.as_bytes()).unwrap();
        // Build the line - Purpose: A current name between random words
        let line = format!("{before} Amazon SageMaker AI{after}");
        // Check nothing outdated - Purpose: The guard holds
        prop_assert!(NameMatcher::name_matcher_new(&table).name_matcher_find(&line).iter().all(|found| found.is_current));
    }

    // Mark as a test - Purpose: Run by cargo test
    #[test]
    // Define the date property - Purpose: Day counting goes forward
    fn later_days_count_higher(year in 1970u32..2200, month in 1u32..=12, day in 1u32..=27) {
        // Parse a day and the next - Purpose: Neighbouring days
        let first = CalendarDate::calendar_date_parse(&format!("{year:04}-{month:02}-{day:02}")).unwrap();
        // Parse the next day - Purpose: Same month always
        let second = CalendarDate::calendar_date_parse(&format!("{year:04}-{month:02}-{:02}", day + 1)).unwrap();
        // Check the difference - Purpose: Exactly one day
        prop_assert_eq!(second.calendar_date_days_since(first), 1);
    }
}

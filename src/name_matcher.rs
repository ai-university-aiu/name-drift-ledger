//! Finding names in one line of text.
// Import the table types - Purpose: Names and switches come from it
use crate::name_table::{normalize_name, NameTable};
// Import the many string searcher - Purpose: One pass finds all names
use aho_corasick::{AhoCorasick, AhoCorasickBuilder};

// Derive helpers - Purpose: Copy pattern descriptions
#[derive(Clone, Copy, PartialEq)]
// Define the pattern roles - Purpose: What a matched string means
enum Role {
    // An old name - Purpose: Reported
    Old,
    // A new name - Purpose: Guard and inventory
    Current,
    // An allowed phrase - Purpose: Guard only
    Allowed,
}

// Define a kept span - Purpose: Start, end, claiming entries and whether it is current
type Span = (usize, usize, Vec<usize>, bool);

// Define one finding place - Purpose: What the scanner and inventory read
pub struct Found {
    // One based character column - Purpose: Point the reader to it
    pub column: usize,
    // The text as written - Purpose: Shown in the report
    pub matched_text: String,
    // The entries that claim it - Purpose: Several when ambiguous
    pub entries: Vec<usize>,
    // Whether it is a current name - Purpose: Inventory counts both
    pub is_current: bool,
}

// Define the matcher - Purpose: Built once, used for every line
pub struct NameMatcher {
    // Searchers for exact case and any case - Purpose: Entries choose one
    searchers: Vec<(AhoCorasick, Vec<(usize, Role)>)>,
}

// Define a function called is_word_character - Purpose: Letters, digits and underscore continue a word
pub fn is_word_character(character: char) -> bool { character.is_alphanumeric() || character == '_' }

// Define a function called stands_alone - Purpose: Check the characters on both sides
pub fn stands_alone(text: &str, start: usize, end: usize) -> bool {
    // Look left and right - Purpose: Neither may continue the word
    !text[..start].chars().next_back().is_some_and(is_word_character) && !text[end..].chars().next().is_some_and(is_word_character)
}

// Implement the matcher - Purpose: Build and search
impl NameMatcher {
    // Build the searchers from a table - Purpose: Patterns are space normalized
    pub fn name_matcher_new(table: &NameTable) -> NameMatcher {
        // Start an empty list - Purpose: Up to two searchers
        let mut searchers = Vec::new();
        // Loop block: one searcher per case rule - Purpose: Exact then any case
        for any_case in [false, true] {
            // Hold strings and their meanings - Purpose: Same order
            let (mut patterns, mut meanings) = (Vec::new(), Vec::new());
            // Loop block: add every name of matching entries - Purpose: Old, new and allowed
            for (index, entry) in table.entries.iter().enumerate().filter(|(_, entry)| entry.ignore_letter_case == any_case) {
                // Add the old name - Purpose: The thing to report
                patterns.push(normalize_name(&entry.old_name));
                // Record its meaning - Purpose: Same position
                meanings.push((index, Role::Old));
                // Loop block: add current and allowed phrases - Purpose: Guards
                for (name, role) in entry.new_name.iter().map(|name| (name, Role::Current)).chain(entry.allowed_phrases.iter().map(|name| (name, Role::Allowed))) {
                    // Add the phrase - Purpose: Search for it too
                    patterns.push(normalize_name(name));
                    // Record its meaning - Purpose: Same position
                    meanings.push((index, role));
                }
            }
            // Build when there is anything - Purpose: Skip an empty searcher
            if !patterns.is_empty() {
                // Build the searcher - Purpose: Table size is bounded so building succeeds
                let searcher = AhoCorasickBuilder::new().ascii_case_insensitive(any_case).build(&patterns).expect("bounded table builds");
                // Keep it - Purpose: Used per line
                searchers.push((searcher, meanings));
            }
        }
        // Return the matcher - Purpose: Ready
        NameMatcher { searchers }
    }

    // Find the names in one line - Purpose: Guarded, longest first, with original columns
    pub fn name_matcher_find(&self, line: &str) -> Vec<Found> {
        // Hold the collapsed text and the original position of each byte - Purpose: Runs of blanks become one space
        let (mut collapsed, mut origin) = (String::with_capacity(line.len()), Vec::with_capacity(line.len()));
        // Loop block: copy characters - Purpose: Track positions
        for (position, character) in line.char_indices() {
            // Treat any white space as a space - Purpose: Tabs count
            let character = if character.is_whitespace() { ' ' } else { character };
            // Drop a repeated space - Purpose: One space only
            if character == ' ' && collapsed.ends_with(' ') { continue; }
            // Record where each byte came from - Purpose: Map matches back
            origin.extend((0..character.len_utf8()).map(|offset| position + offset));
            // Append the character - Purpose: Build the text
            collapsed.push(character);
        }
        // Collect every bounded hit - Purpose: Overlaps included
        let mut hits: Vec<(usize, usize, usize, Role)> = Vec::new();
        // Loop block: run each searcher - Purpose: Both case rules
        for (searcher, meanings) in &self.searchers {
            // Loop block: keep hits that stand alone - Purpose: Whole words only
            for found in searcher.find_overlapping_iter(&collapsed) {
                // Check the sides - Purpose: Word boundary rule
                if stands_alone(&collapsed, found.start(), found.end()) {
                    // Take the meaning - Purpose: Entry and role
                    let (entry, role) = meanings[found.pattern().as_usize()];
                    // Keep the hit - Purpose: Sort later
                    hits.push((found.start(), found.end(), entry, role));
                }
            }
        }
        // Remember the guard spans - Purpose: Current and allowed phrases
        let guards: Vec<(usize, usize, usize)> = hits.iter().filter(|hit| hit.3 != Role::Old).map(|hit| (hit.0, hit.1, hit.2)).collect();
        // Remove old names inside a current name - Purpose: Own entry, or any strictly longer phrase, is correct wording
        hits.retain(|hit| hit.3 != Role::Old || !guards.iter().any(|guard| guard.0 <= hit.0 && hit.1 <= guard.1 && (guard.2 == hit.2 || guard.1 - guard.0 > hit.1 - hit.0)));
        // Drop allowed phrases - Purpose: They are never results
        hits.retain(|hit| hit.3 != Role::Allowed);
        // Order by start, longest first, then entry - Purpose: Stable and predictable
        hits.sort_by_key(|hit| (hit.0, std::cmp::Reverse(hit.1), hit.2));
        // Hold the kept spans of old names and of current names apart - Purpose: Neither hides the other
        let mut kept: [Vec<Span>; 2] = [Vec::new(), Vec::new()];
        // Loop block: choose the hits - Purpose: Longest match wins within a role
        for (start, end, entry, role) in hits {
            // Pick the list of this role - Purpose: Zero is old and one is current
            let list = &mut kept[usize::from(role == Role::Current)];
            // Look at the last kept span - Purpose: Detect overlap
            if let Some(last) = list.last_mut() && start < last.1 {
                // Join an identical span - Purpose: Ambiguity and shared new names
                if start == last.0 && end == last.1 && !last.2.contains(&entry) { last.2.push(entry); }
                // Skip the overlapped hit - Purpose: Already covered
                continue;
            }
            // Keep the span - Purpose: A result
            list.push((start, end, vec![entry], role == Role::Current));
        }
        // Split the two lists - Purpose: Merge them next
        let [mut old, mut current] = kept;
        // Drop a current span that is also an old span - Purpose: In a chain of renames the old meaning wins
        current.retain(|span| !old.iter().any(|other| other.0 == span.0 && other.1 == span.1));
        // Merge the lists - Purpose: One result list
        old.append(&mut current);
        // Order by position - Purpose: Reports read left to right
        old.sort_by_key(|span| (span.0, span.1));
        // Turn spans into results - Purpose: Original text and character column
        old.into_iter().map(|(start, end, entries, is_current)| {
            // Map back to the original bytes - Purpose: Show what was written
            let (from, to) = (origin[start], origin[end - 1] + 1);
            // Build the result - Purpose: One based column
            Found { column: line[..from].chars().count() + 1, matched_text: line[from..to].to_string(), entries, is_current }
        // Gather the results - Purpose: Close the mapping of spans
        }).collect()
    }
}

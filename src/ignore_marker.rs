//! Bracketed tags and the two ignore markers.
// Import the boundary rule - Purpose: Markers are whole words
use crate::name_matcher::stands_alone;

// Define a function called bracket_body - Purpose: Give the text inside round brackets that open the input, counting nesting
pub fn bracket_body(text: &str) -> Option<&str> {
    // Count the depth - Purpose: Addresses may hold brackets
    let mut depth = 0usize;
    // Loop block: walk the characters - Purpose: Find the closing bracket
    for (position, character) in text.char_indices() {
        // Go deeper on an opening bracket - Purpose: Nesting
        if character == '(' { depth += 1; }
        // Come back on a closing bracket - Purpose: Zero means done
        if character == ')' { depth = depth.checked_sub(1)?; if depth == 0 { return Some(&text[1..position]); } }
    }
    // Report an unclosed bracket - Purpose: The caller decides
    None
}

// Define a function called word_positions - Purpose: Every place a whole word stands in a line
pub fn word_positions<'a>(line: &'a str, word: &'a str) -> impl Iterator<Item = usize> + 'a {
    // Filter the plain hits - Purpose: Keep whole words
    line.match_indices(word).map(|(position, _)| position).filter(move |position| stands_alone(line, *position, position + word.len()))
}

// Define a function called marker_reason - Purpose: Read a non empty reason of one marker
fn marker_reason(line: &str, marker: &str) -> Option<String> {
    // Find the first marker with a reason - Purpose: Empty reasons suppress nothing
    word_positions(line, marker).find_map(|position| {
        // Take what follows - Purpose: The bracket must come at once
        let rest = &line[position + marker.len()..];
        // Read the bracket body - Purpose: The reason
        rest.starts_with('(').then(|| bracket_body(rest)).flatten().map(str::trim).filter(|reason| !reason.is_empty()).map(str::to_string)
    })
}

// Define a function called ignore_marker_reason - Purpose: Say why a line is ignored, if it is
pub fn ignore_marker_reason(line: &str, previous: Option<&str>) -> Option<String> {
    // Check this line, then the line above - Purpose: Two marker forms
    marker_reason(line, "name_drift_ignore").or_else(|| previous.and_then(|above| marker_reason(above, "name_drift_ignore_next_line")))
}

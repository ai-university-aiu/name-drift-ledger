//! Calendar dates written as year, month and day.
// Derive helpers - Purpose: Copy and compare dates
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
// Define the date type - Purpose: Days counted from the first day of 1970
pub struct CalendarDate {
    // The day number - Purpose: Subtraction gives ages
    days: i64,
}

// Define a function called days_from_civil - Purpose: Convert year, month and day to a day number (Howard Hinnant's published method)
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    // Shift the year so it starts in March - Purpose: Leap day falls at the end
    let shifted = if month <= 2 { year - 1 } else { year };
    // Find the four hundred year block - Purpose: The calendar repeats
    let era = shifted.div_euclid(400);
    // Find the year inside the block - Purpose: Zero to 399
    let year_of_era = shifted - era * 400;
    // Find the day inside the year - Purpose: Counted from March
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    // Find the day inside the block - Purpose: Add leap days
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    // Return the day number - Purpose: Zero is the first day of 1970
    era * 146_097 + day_of_era - 719_468
}

// Implement the date - Purpose: Parse, count and print
impl CalendarDate {
    // Parse text of the exact form year-month-day - Purpose: Refuse days that do not exist
    pub fn calendar_date_parse(text: &str) -> Option<CalendarDate> {
        // Take the bytes - Purpose: Check the shape
        let bytes = text.as_bytes();
        // Refuse a wrong shape - Purpose: Four digits, two, two
        if bytes.len() != 10 || bytes.iter().enumerate().any(|(index, byte)| if index == 4 || index == 7 { *byte != b'-' } else { !byte.is_ascii_digit() }) { return None; }
        // Read the three numbers - Purpose: Digits were checked
        let (year, month, day): (i64, i64, i64) = (text[0..4].parse().ok()?, text[5..7].parse().ok()?, text[8..10].parse().ok()?);
        // Decide leap years - Purpose: February length
        let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
        // Find the month length - Purpose: Refuse the thirtieth of February
        let length = match month { 1 | 3 | 5 | 7 | 8 | 10 | 12 => 31, 4 | 6 | 9 | 11 => 30, 2 if leap => 29, 2 => 28, _ => return None };
        // Return the date when the day exists - Purpose: Strict parsing
        (day >= 1 && day <= length).then(|| CalendarDate { days: days_from_civil(year, month, day) })
    }
    // Read today in Coordinated Universal Time - Purpose: The default evaluation date
    pub fn calendar_date_today() -> CalendarDate {
        // Read the clock - Purpose: Seconds since 1970
        let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|span| span.as_secs()).unwrap_or(0);
        // Turn seconds into days - Purpose: 86400 seconds in a day
        CalendarDate { days: (seconds / 86_400) as i64 }
    }
    // Count the days since an earlier date - Purpose: Age of a claim
    pub fn calendar_date_days_since(self, earlier: CalendarDate) -> i64 { self.days - earlier.days }
    // Print as year-month-day - Purpose: Reports show the evaluation date
    pub fn calendar_date_text(self) -> String {
        // Shift to the March based count - Purpose: Reverse of the conversion
        let shifted = self.days + 719_468;
        // Find the block - Purpose: Four hundred years
        let era = shifted.div_euclid(146_097);
        // Find the day in the block - Purpose: Zero based
        let day_of_era = shifted - era * 146_097;
        // Find the year in the block - Purpose: Remove leap days
        let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        // Find the day in the year - Purpose: Counted from March
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        // Find the month index - Purpose: Zero is March
        let index = (5 * day_of_year + 2) / 153;
        // Find the day - Purpose: One based
        let day = day_of_year - (153 * index + 2) / 5 + 1;
        // Find the month - Purpose: Back to January first
        let month = if index < 10 { index + 3 } else { index - 9 };
        // Find the year - Purpose: January and February belong to the next year
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        // Format the text - Purpose: Padded fields
        format!("{year:04}-{month:02}-{day:02}")
    }
}

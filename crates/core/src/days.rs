use jiff::ToSpan;
use jiff::civil::Date;

pub fn shift(date: Date, days: i32) -> Date {
    date.checked_add(days.days()).unwrap_or(date)
}

pub fn away(from: Date, to: Date) -> i32 {
    from.until(to).map_or(0, |span| span.get_days())
}

pub fn weekday(date: Date) -> u8 {
    date.weekday().to_monday_zero_offset() as u8
}

pub fn monday(date: Date) -> Date {
    shift(date, -i32::from(weekday(date)))
}

pub fn next_day(from: Date, day: u8) -> Date {
    let ahead = (i32::from(day) - i32::from(weekday(from)) + 7) % 7;
    shift(from, if ahead == 0 { 7 } else { ahead })
}

pub fn month(first: Date, by: i32) -> Date {
    first.checked_add(by.months()).unwrap_or(first).first_of_month()
}

pub fn sheet(first: Date) -> impl Iterator<Item = Date> {
    let start = monday(first.first_of_month());
    (0..42).map(move |step| shift(start, step))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn walks_over_the_new_year() {
        let wednesday = date(2026, 12, 30);
        assert_eq!(monday(wednesday), date(2026, 12, 28));
        assert_eq!(next_day(wednesday, 4), date(2027, 1, 1));
        assert_eq!(next_day(wednesday, 2), date(2027, 1, 6));
        assert_eq!(away(wednesday, date(2027, 1, 6)), 7);
        assert_eq!(month(date(2026, 12, 1), 1), date(2027, 1, 1));
        assert_eq!(sheet(date(2027, 1, 1)).next(), Some(date(2026, 12, 28)));
        assert_eq!(sheet(date(2027, 1, 1)).count(), 42);
    }
}

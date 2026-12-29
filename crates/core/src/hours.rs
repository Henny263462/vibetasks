use serde::{Deserialize, Serialize};

const DAY: u16 = 24 * 60;
const LONG: u16 = 45;
pub const MOST: usize = 14;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hour {
    pub start: u16,
    pub end: u16,
}

pub fn usual() -> Vec<Hour> {
    let starts = [480, 530, 595, 645, 710, 760, 810, 860];
    starts.map(|start| Hour { start, end: start + LONG }).into()
}

pub fn clock(minutes: u16) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

pub fn read(text: &str) -> Option<u16> {
    let text = text.trim();
    let digits = text.chars().all(|letter| letter.is_ascii_digit());
    let (hour, minute) = match text.split_once([':', '.', ',', ' ']) {
        Some((hour, minute)) => (hour, minute.trim()),
        None if digits && (3..=4).contains(&text.len()) => text.split_at(text.len() - 2),
        None => (text, "0"),
    };
    let (hour, minute): (u16, u16) = (hour.parse().ok()?, minute.parse().ok()?);
    (hour < 24 && minute < 60).then_some(hour * 60 + minute)
}

pub fn next(hours: &[Hour]) -> Hour {
    let start = hours.last().map_or(480, |hour| hour.end + 5).min(DAY - LONG - 1);
    Hour { start, end: start + LONG }
}

pub fn sound(hours: &[Hour]) -> bool {
    hours.iter().all(|hour| hour.start < hour.end && hour.end < DAY) && hours.windows(2).all(|pair| pair[0].end <= pair[1].start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_times_the_way_people_type_them() {
        for text in ["7:50", "07:50", "7.50", "750", "0750", " 7:50 "] {
            assert_eq!(read(text), Some(470), "{text}");
        }
        assert_eq!(read("8"), Some(480));
        assert!(["", "25:00", "8:60", "acht", "8:"].iter().all(|text| read(text).is_none()));
        assert_eq!(clock(470), "07:50");
    }

    #[test]
    fn usual_day_is_sound() {
        let mut hours = usual();
        assert!(sound(&hours));
        for _ in 0..MOST {
            hours.push(next(&hours));
        }
        assert!(hours.iter().all(|hour| hour.end < DAY));
        assert!(!sound(&[Hour { start: 600, end: 500 }]));
    }
}

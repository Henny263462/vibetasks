use crate::days::{next_day, shift};
use jiff::civil::Date;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum When {
    Day(Date),
    Week,
    Lesson,
    Never,
}

const BEFORE: &[&str] = &["bis", "am", "zum", "zur", "für", "fuer", "auf", "by", "on", "until", "till", "for", "due"];
const LINKS: &[&str] =
    &["den", "dem", "der", "die", "the", "nächsten", "nächster", "nächste", "naechsten", "naechste", "kommenden", "diesen", "next", "this"];
const DAYS: [[&str; 4]; 7] = [
    ["montag", "monday", "mo", "mon"],
    ["dienstag", "tuesday", "di", "tue"],
    ["mittwoch", "wednesday", "mi", "wed"],
    ["donnerstag", "thursday", "do", "thu"],
    ["freitag", "friday", "fr", "fri"],
    ["samstag", "saturday", "sa", "sat"],
    ["sonntag", "sunday", "so", "sun"],
];
const MONTHS: [&[&str]; 12] = [
    &["januar", "january", "jan"],
    &["februar", "february", "feb"],
    &["märz", "march", "mär", "mar"],
    &["april", "apr"],
    &["mai", "may"],
    &["juni", "june", "jun"],
    &["juli", "july", "jul"],
    &["august", "aug"],
    &["september", "sep", "sept"],
    &["oktober", "october", "okt", "oct"],
    &["november", "nov"],
    &["dezember", "december", "dez", "dec"],
];

pub struct Hit {
    pub from: usize,
    pub to: usize,
    pub when: When,
}

pub fn plain(word: &str) -> String {
    word.trim_matches([',', ';', ':', '!', '?', '(', ')', '"']).to_lowercase()
}

fn count(word: &str) -> Option<i32> {
    match word {
        "einem" | "einer" | "ein" | "one" | "a" => Some(1),
        "zwei" | "two" => Some(2),
        "drei" | "three" => Some(3),
        "vier" | "four" => Some(4),
        _ => word.parse().ok().filter(|number| (1..=366).contains(number)),
    }
}

fn ahead(today: Date, year: Option<i16>, month: i8, day: i8) -> Option<Date> {
    match year {
        Some(year) => Date::new(if year < 100 { year + 2000 } else { year }, month, day).ok(),
        None => (0..5).filter_map(|by| Date::new(today.year() + by, month, day).ok()).find(|date| *date >= today),
    }
}

fn month(word: &str) -> Option<i8> {
    let word = word.trim_end_matches('.');
    MONTHS.iter().position(|names| names.contains(&word)).map(|index| index as i8 + 1)
}

fn dotted(word: &str, led: bool, today: Date) -> Option<Date> {
    if let Ok(date) = word.parse::<Date>() {
        return Some(date);
    }
    let parts: Vec<&str> = word.split('.').collect();
    let (day, month) = (parts.first()?.parse().ok()?, parts.get(1)?.parse().ok()?);
    match parts[2..] {
        [] if led => ahead(today, None, month, day),
        [""] => ahead(today, None, month, day),
        [year] | [year, ""] if year.len() == 2 || year.len() == 4 => ahead(today, Some(year.parse().ok()?), month, day),
        _ => None,
    }
}

fn named(words: &[String], today: Date) -> Option<(usize, Date)> {
    let number = |word: &String| word.trim_end_matches(['.', 't', 'h', 's', 'n', 'd', 'r']).parse::<i8>().ok();
    let (one, two) = (words.first()?, words.get(1)?);
    let (day, month) = number(one).zip(month(two)).or_else(|| number(two).zip(month(one)))?;
    let year = words.get(2).filter(|word| word.len() == 4).and_then(|word| word.parse().ok());
    Some((2 + usize::from(year.is_some()), ahead(today, year, month, day)?))
}

fn phrase(words: &[String], led: bool, today: Date) -> Option<(usize, When)> {
    let first = words.first()?.as_str();
    let second = words.get(1).map_or("", |word| word.trim_end_matches('.'));
    let bare = first.trim_end_matches('.');
    let day = |by| Some((1, When::Day(shift(today, by))));
    match (bare, second) {
        ("heute" | "today", _) => return day(0),
        ("morgen" | "tomorrow", _) => return day(1),
        ("übermorgen" | "uebermorgen", _) => return day(2),
        ("nächste" | "naechste" | "nächster" | "kommende" | "next", "woche" | "week") => return Some((2, When::Week)),
        ("nächste" | "naechste" | "nächsten" | "nächster" | "next", "stunde" | "lesson" | "class") => return Some((2, When::Lesson)),
        ("nächstes" | "nächsten" | "next", "mal" | "time") => return Some((2, When::Lesson)),
        ("ohne" | "no", "datum" | "date") => return Some((2, When::Never)),
        ("in", _) => {
            let (number, unit) = (count(second)?, words.get(2)?.trim_end_matches('.'));
            let days = match unit {
                "tag" | "tagen" | "day" | "days" => number,
                "woche" | "wochen" | "week" | "weeks" => number * 7,
                _ => return None,
            };
            return Some((3, When::Day(shift(today, days))));
        }
        _ => {}
    }
    if let Some(at) = DAYS.iter().position(|names| names[..if led { 4 } else { 2 }].contains(&bare)) {
        return Some((1, When::Day(next_day(today, at as u8))));
    }
    let date = dotted(first, led, today).map(|date| (1, date)).or_else(|| named(words, today));
    date.map(|(long, date)| (long, When::Day(date)))
}

pub fn find(words: &[String], today: Date) -> Option<Hit> {
    let mut best: Option<(bool, Hit)> = None;
    for from in 0..words.len() {
        let mut at = from;
        while words.get(at).is_some_and(|word| BEFORE.contains(&word.as_str())) {
            at += 1;
        }
        let led = at > from;
        let direct = words.get(at..).and_then(|rest| phrase(rest, led, today)).map(|(long, when)| (at + long, when));
        let linked = words.get(at).filter(|word| LINKS.contains(&word.as_str())).and_then(|_| {
            let (long, when) = phrase(&words[at + 1..], true, today)?;
            Some((at + 1 + long, when))
        });
        if let Some((to, when)) = direct.or(linked)
            && best.as_ref().is_none_or(|(was, hit)| (led && !was) || (led == *was && from >= hit.to))
        {
            best = Some((led, Hit { from, to, when }));
        }
    }
    best.map(|(_, hit)| hit)
}

use jiff::civil::{Date, DateTime};
use vibetasks_core::days::{away as between, weekday};
use vibetasks_lang::{code, t};

pub const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
pub const SHORT: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
pub const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

pub fn now() -> DateTime {
    #[cfg(feature = "drive")]
    if let Some(now) = std::env::var("VIBETASKS_NOW").ok().and_then(|now| now.parse().ok()) {
        return now;
    }
    jiff::ZonedDateTime::now().datetime()
}

pub fn today() -> Date {
    now().date()
}

pub fn month(date: Date) -> &'static str {
    t(MONTHS[date.month() as usize - 1])
}

pub fn day_name(date: Date) -> &'static str {
    t(DAYS[weekday(date) as usize])
}

pub fn long(date: Date) -> String {
    match code() {
        "de" => format!("{}, {}. {}", day_name(date), date.day(), month(date)),
        _ => format!("{}, {} {}", day_name(date), month(date), date.day()),
    }
}

pub fn brief(date: Date) -> String {
    let short: String = month(date).chars().take(3).collect();
    let base = if code() == "de" { format!("{}. {short}", date.day()) } else { format!("{short} {}", date.day()) };
    if date.year() == today().year() { base } else { format!("{base} {}", date.year()) }
}

pub fn near(date: Date) -> String {
    match between(today(), date) {
        0 => t("Today").into(),
        1 => t("Tomorrow").into(),
        -1 => t("Yesterday").into(),
        2..=6 => day_name(date).into(),
        _ => brief(date),
    }
}

pub fn told(date: Date) -> String {
    match between(today(), date) {
        -1..=1 => format!("{} · {}", near(date), exact(date)),
        _ if date.year() == today().year() => long(date),
        _ => format!("{} {}", long(date), date.year()),
    }
}

pub fn exact(date: Date) -> String {
    format!("{}, {}", t(SHORT[weekday(date) as usize]), brief(date))
}

#[cfg(test)]
mod tests {
    #[test]
    fn day_names_are_translated() {
        assert!(super::DAYS.iter().chain(&super::SHORT).chain(&super::MONTHS).all(|name| vibetasks_lang::known(name)));
    }
}

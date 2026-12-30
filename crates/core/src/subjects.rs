#[derive(PartialEq)]
pub struct Known {
    pub name: &'static str,
    pub color: &'static str,
    also: &'static [&'static str],
}

const fn known(name: &'static str, color: &'static str, also: &'static [&'static str]) -> Known {
    Known { name, color, also }
}

pub const COLORS: &[&str] =
    &["#c8372d", "#d9601c", "#e0a01a", "#2b8a57", "#0f8fa3", "#2f7de1", "#5161e8", "#8b5cf6", "#c9408f", "#8a5a3c", "#5d6a76"];

pub const SUBJECTS: &[Known] = &[
    known("Math", "#2f7de1", &["mathematik", "mathematics", "maths"]),
    known("German", "#c8372d", &["deu"]),
    known("English", "#e0a01a", &["eng"]),
    known("Biology", "#2b8a57", &["bio"]),
    known("Chemistry", "#d9601c", &["chem"]),
    known("Physics", "#5161e8", &["phy"]),
    known("Geography", "#0f8fa3", &["geo", "geografie", "geographie", "erd"]),
    known("History", "#8a5a3c", &["gesch"]),
    known("Politics", "#5d6a76", &["powi", "sowi", "gemeinschaftskunde", "sozialkunde"]),
    known("French", "#c9408f", &["franz", "franze"]),
    known("Latin", "#8b5cf6", &["lat"]),
    known("Spanish", "#d9601c", &["span"]),
    known("Religion", "#8b5cf6", &["reli"]),
    known("Ethics", "#5d6a76", &["philosophie", "philosophy"]),
    known("Music", "#c9408f", &["mus"]),
    known("Art", "#d9601c", &["bk"]),
    known("Sports", "#2b8a57", &["pe"]),
    known("Computer science", "#0f8fa3", &["info", "inf"]),
    known("Economics", "#5d6a76", &["wirtschaftslehre", "wl", "bwl", "vwl"]),
];

impl Known {
    fn is(&self, word: &str) -> bool {
        self.also.contains(&word) || vibetasks_lang::every(self.name).any(|name| name.to_lowercase() == word)
    }
}

pub fn of(text: &str) -> Option<&'static Known> {
    let text = text.trim().to_lowercase();
    let first = text.split_whitespace().next()?;
    SUBJECTS.iter().find(|known| known.is(&text)).or_else(|| SUBJECTS.iter().find(|known| known.is(first)))
}

pub fn color(name: &str, used: usize) -> &'static str {
    of(name).map_or(COLORS[used % COLORS.len()], |known| known.color)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_subjects_in_both_languages() {
        assert!(SUBJECTS.iter().all(|known| vibetasks_lang::known(known.name) && COLORS.contains(&known.color)));
        for known in SUBJECTS {
            assert!(vibetasks_lang::every(known.name).all(|name| of(name).is_some_and(|found| found.name == known.name)), "{}", known.name);
        }
        assert_eq!(of("Mathe 9b").map(|known| known.name), Some("Math"));
        assert!(of("Astronomie").is_none() && of("Material").is_none() && of("").is_none());
    }
}

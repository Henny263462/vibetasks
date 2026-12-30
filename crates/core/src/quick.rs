use crate::days::{monday, shift};
use crate::id::Id;
use crate::model::{Kind, Lesson, Subject};
use crate::plan::Frame;
use crate::subjects::{Known, SUBJECTS, of};
use crate::words::{When, find, plain};
use jiff::civil::Date;
use vibetasks_lang::t;

const EXAMS: &[&str] = &["arbeit", "klausur", "test", "prüfung", "lernkontrolle", "schulaufgabe", "exam", "quiz"];
const WORKS: &[&str] = &["hausarbeit", "facharbeit", "gruppenarbeit", "partnerarbeit", "projektarbeit"];
const JOINS: &[&str] = &["in", "für", "for"];

#[derive(Clone, Copy, PartialEq)]
pub enum Pick {
    Own(Id),
    New(&'static Known),
}

#[derive(Clone)]
pub struct Found {
    pub title: String,
    pub subject: Option<Pick>,
    pub kind: Kind,
    pub due: Option<Date>,
    pub guessed: bool,
}

#[derive(Clone, Copy, Default)]
pub struct Wish {
    pub subject: Option<Option<Pick>>,
    pub kind: Option<Kind>,
    pub when: Option<When>,
}

pub struct Around<'a> {
    pub subjects: &'a [Subject],
    pub lessons: &'a [Lesson],
    pub frame: &'a Frame,
    pub today: Date,
}

fn is_exam(word: &str) -> bool {
    word == "ka" || (!WORKS.contains(&word) && EXAMS.iter().any(|exam| word.ends_with(exam)))
}

fn same(subject: &Subject, known: &Known) -> bool {
    of(&subject.name).is_some_and(|own| own.name == known.name)
}

fn pick(word: &str, first: bool, subjects: &[Subject]) -> Option<Pick> {
    let own = |subject: &&Subject| {
        let name = subject.name.to_lowercase();
        name == word || (word.chars().count() >= 3 && name.split_whitespace().next().is_some_and(|start| start.starts_with(word)))
    };
    if let Some(subject) = subjects.iter().find(|subject| subject.name.to_lowercase() == word).or_else(|| subjects.iter().find(own)) {
        return Some(Pick::Own(subject.id));
    }
    let known = of(word).filter(|_| first || word.chars().count() >= 4)?;
    Some(subjects.iter().find(|subject| same(subject, known)).map_or(Pick::New(known), |subject| Pick::Own(subject.id)))
}

fn whole(words: &[String], subjects: &[Subject]) -> Option<(usize, usize, Pick)> {
    let names = subjects.iter().map(|subject| (subject.name.to_lowercase(), Pick::Own(subject.id)));
    let known = SUBJECTS.iter().flat_map(|known| vibetasks_lang::every(known.name).map(move |name| (name.to_lowercase(), Pick::New(known))));
    let long = names.chain(known).filter(|(name, _)| name.contains(' '));
    long.filter_map(|(name, pick)| {
        let parts: Vec<&str> = name.split_whitespace().collect();
        let at = words.windows(parts.len()).position(|part| part.iter().zip(&parts).all(|(word, part)| word == part))?;
        Some((at, at + parts.len(), pick))
    })
    .next()
}

fn subject(words: &[String], subjects: &[Subject]) -> Option<(usize, usize, Pick, bool)> {
    if let Some((from, to, pick)) = whole(words, subjects) {
        return Some((from, to, pick, true));
    }
    words.iter().enumerate().find_map(|(at, word)| {
        let word = word.trim_end_matches('.');
        if let Some(found) = pick(word, at == 0, subjects) {
            return Some((at, at + 1, found, true));
        }
        let stem = EXAMS.iter().find_map(|exam| word.strip_suffix(exam))?.trim_end_matches('-');
        let found = pick(stem, false, subjects).filter(|_| stem.chars().count() >= 3)?;
        Some((at, at + 1, found, false))
    })
}

fn due(when: Option<When>, subject: Option<Pick>, kind: Kind, around: &Around) -> (Option<Date>, bool) {
    let next = |from: Date| match subject {
        Some(Pick::Own(id)) => around.frame.next_of(around.lessons, id, from),
        _ => None,
    };
    match when {
        Some(When::Day(date)) => (Some(date), false),
        Some(When::Never) => (None, false),
        Some(When::Lesson) => (next(around.today), false),
        Some(When::Week) => {
            let start = shift(monday(around.today), 7);
            let lesson = next(shift(start, -1)).filter(|date| *date < shift(start, 7));
            (Some(lesson.unwrap_or(start)), false)
        }
        None if kind == Kind::Task => {
            let next = next(around.today);
            (next, next.is_some())
        }
        None => (None, false),
    }
}

pub fn read(text: &str, wish: Wish, around: &Around) -> Found {
    let mut shown: Vec<&str> = text.split_whitespace().collect();
    let mut words: Vec<String> = shown.iter().map(|word| plain(word)).collect();
    let when = find(&words, around.today).map(|hit| {
        shown.drain(hit.from..hit.to);
        words.drain(hit.from..hit.to);
        hit.when
    });
    let kind = wish.kind.unwrap_or(if words.iter().any(|word| is_exam(word)) { Kind::Exam } else { Kind::Task });
    let found = subject(&words, around.subjects);
    let seen = found.map(|(_, _, pick, _)| pick);
    let subject = wish.subject.unwrap_or(seen);
    if let Some((from, to, _, true)) = found.filter(|_| subject == seen) {
        if from == 0 {
            shown.drain(..to);
        } else if to == words.len() {
            let joined = JOINS.contains(&words[from - 1].as_str());
            shown.truncate(from - usize::from(joined));
        }
    }
    let mut title = shown.join(" ").trim_matches([' ', ',', ':', '-', '–']).to_string();
    if title.is_empty() && (subject.is_some() || when.is_some()) {
        title = t("Homework").into();
    }
    let (due, guessed) = due(wish.when.or(when), subject, kind, around);
    Found { title, subject, kind, due, guessed }
}

#[cfg(test)]
mod tests;

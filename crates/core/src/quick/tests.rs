use super::*;
use crate::model::Week;
use jiff::civil::date;

fn seen(text: &str) -> (String, Option<String>, Kind, Option<Date>, bool) {
    let subject = |id, name: &str| Subject { id, name: name.into(), ..Subject::default() };
    let subjects = [subject(1, "Mathe"), subject(2, "Bildende Kunst"), subject(3, "Informatik")];
    let lesson = |subject, day| Lesson { subject, day, week: Week::Every, long: 1, ..Lesson::default() };
    let lessons = [lesson(1, 0), lesson(1, 3)];
    let around = Around { subjects: &subjects, lessons: &lessons, frame: &Frame::default(), today: date(2026, 12, 30) };
    let found = read(text, &around);
    let subject = found.subject.map(|pick| match pick {
        Pick::Own(id) => subjects[id as usize - 1].name.clone(),
        Pick::New(known) => format!("+{}", known.name),
    });
    (found.title, subject, found.kind, found.due, found.guessed)
}

fn case(text: &str, title: &str, subject: &str, due: Option<Date>) {
    let (found, own, kind, day, _) = seen(text);
    assert_eq!((found.as_str(), own.as_deref().unwrap_or(""), day), (title, subject, due), "{text}");
    assert_eq!(kind, Kind::Task, "{text}");
}

#[test]
fn reads_homework() {
    case("Mathe S. 42 bis Freitag", "S. 42", "Mathe", Some(date(2027, 1, 1)));
    case("mathematik: Nr. 3 und 4 morgen", "Nr. 3 und 4", "Mathe", Some(date(2026, 12, 31)));
    case("Vokabeln in Latein für übermorgen", "Vokabeln", "+Latin", Some(date(2027, 1, 1)));
    case("Deutsch Geschichte schreiben bis zum 12.1.", "Geschichte schreiben", "+German", Some(date(2027, 1, 12)));
    case("inf Aufgabe 2.1 am 3. Februar", "Aufgabe 2.1", "Informatik", Some(date(2027, 2, 3)));
    case("Bildende Kunst Farbkreis malen nächste Woche", "Farbkreis malen", "Bildende Kunst", Some(date(2027, 1, 4)));
    case("Mathe Übungen in 2 Wochen", "Übungen", "Mathe", Some(date(2027, 1, 13)));
    case("Read chapter 4 by next Friday", "Read chapter 4", "", Some(date(2027, 1, 1)));
    case("English essay on January 12th", "essay", "+English", Some(date(2027, 1, 12)));
    case("Zettel unterschreiben lassen", "Zettel unterschreiben lassen", "", None);
    case("Bücher abgeben bis den 5.1.27", "Bücher abgeben", "", Some(date(2027, 1, 5)));
}

#[test]
fn guesses_the_next_lesson() {
    let (title, _, _, due, guessed) = seen("Mathe S. 42");
    assert_eq!((title.as_str(), due, guessed), ("S. 42", Some(date(2026, 12, 31)), true));
    assert_eq!(seen("Mathe S. 42 ohne Datum").3, None);
    let (_, _, _, due, guessed) = seen("Mathe S. 42 nächste Stunde");
    assert_eq!((due, guessed), (Some(date(2026, 12, 31)), false));
    assert_eq!(seen("Mathe S. 42 nächste Woche").3, Some(date(2027, 1, 4)));
}

#[test]
fn notices_exams() {
    let (title, subject, kind, due, _) = seen("Mathearbeit am 14.01.");
    assert_eq!((title.as_str(), subject.as_deref(), kind, due), ("Mathearbeit", Some("Mathe"), Kind::Exam, Some(date(2027, 1, 14))));
    let (title, subject, kind, due, _) = seen("Mathe Klassenarbeit");
    assert_eq!((title.as_str(), subject.as_deref(), kind, due), ("Klassenarbeit", Some("Mathe"), Kind::Exam, None));
    assert_eq!(seen("Arbeitsblatt fertig machen").2, Kind::Task);
    assert_eq!(seen("Facharbeit weiter schreiben").2, Kind::Task);
}

#[test]
fn leaves_ordinary_words_alone() {
    case("Eine Art Plakat machen", "Eine Art Plakat machen", "", None);
    case("So viel wie möglich", "So viel wie möglich", "", None);
    case("Material mitbringen am Mi", "Material mitbringen", "", Some(date(2027, 1, 6)));
    case("Version 31.2. lesen", "Version 31.2. lesen", "", None);
    case("", "", "", None);
    case("morgen", "Homework", "", Some(date(2026, 12, 31)));
}

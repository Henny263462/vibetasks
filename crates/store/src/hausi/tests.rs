use super::*;
use jiff::civil::date;

const CACHE: &str = r#"{
  "user": {"activeTimetableId": "t1"},
  "timetables": [{"id": "t1", "name": "Plan", "periods": [
    {"label": "1", "startMin": 470, "endMin": 515}, {"label": "2", "startMin": 520, "endMin": 565}, {"label": "3", "startMin": 585, "endMin": 630}]}],
  "lessons": [
    {"id": "a", "timetableId": "t1", "subject": "Mathe", "weekday": 0, "startMin": 470, "endMin": 565, "room": "A 204", "teacher": ""},
    {"id": "b", "timetableId": "t0", "subject": "Alt", "weekday": 0, "startMin": 470, "endMin": 515, "room": null},
    {"id": "c", "timetableId": "t1", "subject": "Latein", "weekday": 4, "startMin": 585, "endMin": 630}],
  "tasks": [
    {"title": "S. 42", "details": "", "subject": "mathe", "dueAt": "2026-10-05T10:00:00+02:00", "createdAt": "2026-10-01T10:00:00+02:00", "done": true, "doneAt": null},
    {"title": "Zettel", "details": null, "subject": "", "dueAt": null, "done": false}],
  "events": [{"title": "Vokabeltest", "subject": "Latein", "kind": "test", "startsAt": "2026-10-09T10:00:00Z"}]
}"#;

#[test]
fn reads_the_old_hausi() {
    let folder = tempfile::tempdir().unwrap();
    assert!(old_place(folder.path()).is_none());
    std::fs::create_dir(folder.path().join("Hausi")).unwrap();
    std::fs::write(folder.path().join("Hausi/cache.json"), format!("\u{feff}{CACHE}")).unwrap();
    let book = old(&old_place(folder.path()).unwrap()).unwrap();
    assert_eq!(book.subjects.iter().map(|subject| subject.name.as_str()).collect::<Vec<_>>(), ["Mathe", "Latein"]);
    assert_eq!(book.lessons.iter().map(|lesson| (lesson.day, lesson.hour, lesson.long)).collect::<Vec<_>>(), [(0, 0, 2), (4, 2, 1)]);
    assert_eq!((book.frame.hours.len(), book.lessons[0].room.as_str()), (3, "A 204"));
    let [done, open, test] = &book.tasks[..] else { panic!("tasks") };
    assert!(done.done.is_some() && done.subject == Some(Id(1)) && done.due == Some(date(2026, 10, 5)));
    assert!(open.done.is_none() && open.subject.is_none() && open.due.is_none());
    assert_eq!((test.kind, test.due), (Kind::Exam, Some(date(2026, 10, 9))));
}

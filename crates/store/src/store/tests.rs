use super::*;
use vibetasks_core::model::{Lesson, List, Subject, Task};
use vibetasks_core::plan::Frame;

fn sample() -> Vec<Change> {
    let (subject, list) = (Id::fresh(), Id::fresh());
    vec![
        Change::Subject(Subject { id: subject, name: "Mathe".into(), color: "#2f7de1".into(), guest: false }),
        Change::Task(Task { id: Id::fresh(), title: "S. 42".into(), subject: Some(subject), ..Task::default() }),
        Change::Task(Task { id: Id::fresh(), title: "S. 43".into(), list: Some(list), label: "Kunst".into(), ..Task::default() }),
        Change::Lesson(Lesson { id: Id::fresh(), subject, long: 2, ..Lesson::default() }),
        Change::List(List { id: list, name: "9b".into(), ..List::default() }),
        Change::Frame(Frame { weekend: true, ..Frame::default() }),
    ]
}

#[test]
fn keeps_everything() {
    let folder = tempfile::tempdir().unwrap();
    let Opened { store, mut book, .. } = open(folder.path()).unwrap();
    assert!(book.is_empty());
    let changes = sample();
    store.write(&changes).unwrap();
    book.make(changes);
    let (space, fields) = (Id::fresh(), Fields::from_iter([("title".to_owned(), Value::from("a"))]));
    let rows = Rows::from([("tasks/1".to_owned(), fields.clone()), ("tasks/2".to_owned(), fields)]);
    store.agree(&[], space, &Rows::new(), &rows).unwrap();
    let less = Rows::from_iter(rows.clone().into_iter().take(1));
    store.agree(&[], space, &rows, &less).unwrap();
    let bond = Bond { person: "me".into(), book: Some(space) };
    store.bind(&bond).unwrap();
    drop(store);
    let opened = open(folder.path()).unwrap();
    assert_eq!((opened.broken, opened.unread), (None, 0));
    assert_eq!((&opened.book, opened.bond, opened.base), (&book, bond, Base::from([(space, less)])));
    assert!(book.subjects.iter().any(|subject| subject.guest && subject.name == "Kunst"));
    let gone = book.drop_subject(book.named("Mathe").unwrap().id);
    opened.store.write(&gone).unwrap();
    book.make(gone);
    drop(opened.store);
    let again = open(folder.path()).unwrap().book;
    assert_eq!(again, book);
    assert!(again.lessons.is_empty() && again.subjects.len() == 1);
}

#[test]
fn only_one_program_may_write() {
    let folder = tempfile::tempdir().unwrap();
    let _held = open(folder.path()).unwrap();
    assert!(open(folder.path()).is_err());
    assert!(folder.path().join(FILE).exists());
}

#[test]
fn puts_a_broken_file_aside() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join(FILE), vec![7; 9000]).unwrap();
    let opened = open(folder.path()).unwrap();
    assert_eq!(std::fs::read(opened.broken.unwrap()).unwrap(), vec![7; 9000]);
    assert!(opened.book.is_empty());
}

#[test]
fn old_numbers_become_ids_once_and_with_a_backup() {
    let folder = tempfile::tempdir().unwrap();
    let data = Database::create(folder.path().join(FILE)).unwrap();
    let write = data.begin_write().unwrap();
    let rows = [
        (moving::SUBJECTS, 1, r##"{"id":1,"name":"Mathe","color":"#2f7de1"}"##),
        (moving::SUBJECTS, 2, r##"{"id":2,"name":"Kunst","color":"#d9601c"}"##),
        (
            moving::TASKS,
            3,
            r#"{"id":3,"title":"S. 42","note":"","subject":1,"kind":"task","due":"2027-01-04","made":"2026-12-30T10:00:00","done":null}"#,
        ),
        (moving::TASKS, 4, r#"{"id":4,"title":"Bild","subject":2,"kind":"exam","made":"2026-12-30T11:00:00"}"#),
        (moving::TASKS, 5, r#"{"id":5,"title":"Verwaist","subject":99,"made":"2026-12-30T12:00:00"}"#),
        (moving::TASKS, 9, "{"),
        (moving::LESSONS, 6, r#"{"id":6,"subject":1,"day":2,"hour":1,"long":2,"room":"204","teacher":"","week":"a"}"#),
        (moving::SINGLE, 1, r#"{"hours":[{"start":470,"end":515}],"weekend":true,"first_a":"2026-12-28"}"#),
    ];
    for (table, id, text) in rows {
        write.open_table(table).unwrap().insert(id, text.as_bytes()).unwrap();
    }
    write.commit().unwrap();
    drop(data);
    let Opened { store, book, unread, .. } = open(folder.path()).unwrap();
    assert_eq!(unread, 1);
    let [math, art, lost] = &book.tasks[..] else { panic!("tasks") };
    let name = |task: &Task| book.subject(task.subject.unwrap()).map(|subject| subject.name.as_str());
    assert_eq!((name(math), name(art), name(lost)), (Some("Mathe"), Some("Kunst"), None));
    assert!(!math.id.is_old() && !lost.subject.unwrap().is_old() && !book.lessons[0].id.is_old());
    assert_eq!(book.lessons[0].subject, math.subject.unwrap());
    assert!(book.frame.weekend && book.frame.hours.len() == 1);
    drop(store);
    let again = open(folder.path()).unwrap();
    assert_eq!((again.book, again.unread), (book, 1));
    let copies: Vec<_> = std::fs::read_dir(folder.path().join("backup")).unwrap().flatten().map(|entry| entry.path()).collect();
    assert_eq!(copies.len(), 1);
    assert_eq!(backup::load(&copies[0]).unwrap().tasks[0].id, Id(3));
}

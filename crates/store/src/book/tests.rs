use super::*;
use vibetasks_core::model::Role;

fn sample() -> Book {
    Book {
        subjects: vec![Subject { id: Id(1), name: "Mathe".into(), ..Subject::default() }],
        tasks: vec![Task { id: Id(2), subject: Some(Id(1)), ..Task::default() }],
        lessons: vec![Lesson { id: Id(3), subject: Id(1), long: 1, ..Lesson::default() }],
        lists: vec![List { id: Id(4), name: "9b".into(), role: Role::Editor, ..List::default() }],
        ..Book::default()
    }
}

fn shared(id: u128, label: &str) -> Task {
    Task { id: Id(id), list: Some(Id(4)), label: label.into(), ..Task::default() }
}

fn run(book: &mut Book, changes: Vec<Change>) -> crate::Undo {
    let changes = book.ready(changes);
    let undo = book.undo(&changes);
    book.make(changes);
    undo
}

#[test]
fn every_change_can_be_taken_back() {
    let mut book = sample();
    let old = book.clone();
    let mut changes = book.drop_subject(Id(1));
    changes.push(Change::Task(Task { id: Id(9), title: "new".into(), ..Task::default() }));
    changes.push(Change::Frame(Frame { weekend: true, ..Frame::default() }));
    let undo = run(&mut book, changes);
    assert!(book.subjects.is_empty() && book.lessons.is_empty() && book.tasks[0].subject.is_none());
    let back = book.back(undo);
    book.make(back);
    assert_eq!(book, old);
}

#[test]
fn undo_keeps_what_others_have_changed_since() {
    let mut book = sample();
    let task = book.tasks[0].clone();
    let undo = run(&mut book, vec![Change::Task(Task { note: "mine".into(), ..task.clone() })]);
    book.make(vec![Change::Task(Task { title: "theirs".into(), note: "mine".into(), ..task })]);
    let back = book.back(undo.clone());
    book.make(back);
    assert_eq!((book.tasks[0].title.as_str(), book.tasks[0].note.as_str()), ("theirs", ""));
    book.make(vec![Change::NoTask(Id(2))]);
    assert!(book.back(undo).is_empty());
}

#[test]
fn shared_tasks_use_own_subjects_or_bring_a_guest() {
    let mut book = sample();
    book.make(vec![Change::Task(shared(5, "mathematik")), Change::Task(shared(6, "Astronomie"))]);
    assert_eq!(book.task(Id(5)).unwrap().subject, Some(Id(1)));
    let guest = book.named("astronomie").cloned().unwrap();
    assert!(guest.guest && book.task(Id(6)).unwrap().subject == Some(guest.id));
    run(&mut book, vec![Change::Task(Task { id: Id(7), subject: Some(guest.id), ..Task::default() })]);
    let own = book.named("Astronomie").cloned().unwrap();
    assert!(!own.guest && book.subjects.len() == 2);
    assert!([6, 7].iter().all(|id| book.task(Id(*id)).unwrap().subject == Some(own.id)));
    let gone = book.drop_subject(Id(1));
    run(&mut book, gone);
    assert_eq!(book.task(Id(5)).unwrap().label, "mathematik");
    assert!(book.named("mathematik").unwrap().guest);
}

#[test]
fn a_task_takes_its_subject_into_a_list() {
    let mut book = sample();
    let task = Task { list: Some(Id(4)), ..book.tasks[0].clone() };
    run(&mut book, vec![Change::Task(task)]);
    assert_eq!((book.tasks[0].label.as_str(), book.tasks[0].subject), ("Mathe", Some(Id(1))));
    let task = Task { subject: None, ..book.tasks[0].clone() };
    run(&mut book, vec![Change::Task(task)]);
    assert!(book.tasks[0].label.is_empty() && book.tasks[0].subject.is_none());
    let gone = book.drop_list(Id(4));
    book.make(gone);
    assert!(book.tasks.is_empty() && book.lists.is_empty());
}

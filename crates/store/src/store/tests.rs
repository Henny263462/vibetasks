use super::*;
use vibetasks_core::model::{Lesson, Subject, Task};
use vibetasks_core::plan::Frame;

fn sample(store: &mut Store) -> Vec<Change> {
    let (subject, task, lesson) = (store.fresh(), store.fresh(), store.fresh());
    vec![
        Change::Subject(Subject { id: subject, name: "Mathe".into(), color: "#2f7de1".into() }),
        Change::Task(Task { id: task, title: "S. 42".into(), subject: Some(subject), ..Task::default() }),
        Change::Lesson(Lesson { id: lesson, subject, long: 2, ..Lesson::default() }),
        Change::Frame(Frame { weekend: true, ..Frame::default() }),
    ]
}

#[test]
fn keeps_everything() {
    let folder = tempfile::tempdir().unwrap();
    let Opened { mut store, mut book, .. } = open(folder.path()).unwrap();
    assert!(book.is_empty());
    let changes = sample(&mut store);
    store.write(&changes).unwrap();
    changes.into_iter().for_each(|change| book.apply(change));
    drop(store);
    let Opened { mut store, book: again, broken, unread } = open(folder.path()).unwrap();
    assert_eq!((again, broken, unread), (book.clone(), None, 0));
    assert_eq!(store.fresh(), 4);
    let gone = book.drop_subject(1);
    store.write(&gone).unwrap();
    gone.into_iter().for_each(|change| book.apply(change));
    drop(store);
    let again = open(folder.path()).unwrap().book;
    assert_eq!(again, book);
    assert!(again.lessons.is_empty() && again.subjects.is_empty() && again.tasks[0].subject.is_none());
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
fn an_unreadable_row_stays_and_keeps_its_number() {
    let folder = tempfile::tempdir().unwrap();
    let store = open(folder.path()).unwrap().store;
    let write = store.data.begin_write().unwrap();
    write.open_table(TASKS).unwrap().insert(9, b"{".as_slice()).unwrap();
    write.commit().unwrap();
    drop(store);
    let mut opened = open(folder.path()).unwrap();
    assert_eq!((opened.unread, opened.store.fresh()), (1, 10));
}

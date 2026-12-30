use std::panic::Location;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tempfile::TempDir;
use tokio::runtime::Runtime;
use vibetasks_core::Id;
use vibetasks_core::model::{Subject, Task};
use vibetasks_store::book::{Book, Change};
use vibetasks_store::{Base, Bond, Opened, Store};
use vibetasks_sync::vibesync::{Event, Events, SignUp, State, Sync};
use vibetasks_sync::{BOOK, Need, Report, Round};

const PASSWORD: &str = "richtig langes Passwort";

pub struct Host {
    pub url: String,
    folder: TempDir,
    server: Option<Runtime>,
}

pub struct Device {
    pub sync: Sync,
    pub store: Store,
    pub book: Book,
    pub bond: Bond,
    pub base: Base,
    _events: Events<Event>,
}

async fn run(data: PathBuf, address: String) -> (String, Runtime) {
    let server = Runtime::new().unwrap();
    let listener = server.spawn(async move { tokio::net::TcpListener::bind(address).await.unwrap() }).await.unwrap();
    let listen = listener.local_addr().unwrap();
    let config = vibesync_server::Config { data, listen, trust: None };
    server.spawn(async move { vibesync_server::serve(listener, config).await.unwrap() });
    (format!("http://{listen}"), server)
}

impl Host {
    pub async fn start() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let (url, server) = run(folder.path().join("server"), "127.0.0.1:0".into()).await;
        Self { url, folder, server: Some(server) }
    }

    pub async fn stop(&mut self) {
        let server = self.server.take().unwrap();
        tokio::task::spawn_blocking(move || server.shutdown_timeout(Duration::from_secs(2))).await.unwrap();
    }

    pub async fn again(&mut self) {
        let address = self.url.trim_start_matches("http://").to_owned();
        self.server = Some(run(self.folder.path().join("server"), address).await.1);
    }

    fn db(&self) -> rusqlite::Connection {
        let db = rusqlite::Connection::open(self.folder.path().join("server/vibesync.db")).unwrap();
        db.busy_timeout(Duration::from_secs(5)).unwrap();
        db
    }

    async fn setup_code(&self) -> String {
        for _ in 0..500 {
            let text = self.db().query_row("SELECT value FROM settings WHERE name = 'setup'", [], |row| row.get::<_, String>(0));
            if let Ok(text) = text {
                return text.trim_matches('"').to_owned();
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("the server did not start");
    }

    fn open_to_all(&self) {
        let rules = r#"{"name":"Test","entry":"open","confirm":true,"limit":1073741824}"#;
        self.db().execute("INSERT INTO settings VALUES ('rules', ?1) ON CONFLICT DO UPDATE SET value = excluded.value", [rules]).unwrap();
    }

    pub fn home(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    pub fn device(&self, name: &str) -> Device {
        Device::open(&self.home(name))
    }

    pub async fn sign_up(&self, device: &Device, name: &str) {
        let is_first = !self.folder.path().join("first").exists();
        std::fs::write(self.folder.path().join("first"), "").unwrap();
        let code = if is_first { self.setup_code().await } else { String::new() };
        let (server, email, password) = (self.url.clone(), format!("{name}@example.com"), PASSWORD.to_owned());
        let new = SignUp { server, email, name: name.into(), password, lang: "de".into(), code };
        device.sync.sign_up(new).await.unwrap();
        self.sign_in(device, name).await;
        if is_first {
            self.open_to_all();
        }
    }

    pub async fn sign_in(&self, device: &Device, name: &str) {
        device.sync.sign_in(&self.url, &format!("{name}@example.com"), PASSWORD).await.unwrap();
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        if let Some(server) = self.server.take() {
            server.shutdown_background();
        }
    }
}

impl Device {
    pub fn open(home: &Path) -> Self {
        let Opened { store, book, bond, base, .. } = vibetasks_store::open(home).unwrap();
        let (sync, events) = vibetasks_sync::open(&home.join("sync"), Some(&home.join("account.bin"))).unwrap();
        Self { sync, store, book, bond, base, _events: events }
    }

    pub fn make(&mut self, changes: Vec<Change>) {
        let changes = self.book.ready(changes);
        self.store.write(&changes).unwrap();
        self.book.make(changes);
    }

    pub fn round(&mut self) -> Report {
        let Self { sync, store, book, bond, base, .. } = self;
        Round { sync, store, book, bond, base }.run().unwrap()
    }

    pub async fn step(&mut self) -> Report {
        let report = self.round();
        if report.need == Need::Space {
            self.sync.make_space("VibeTasks", BOOK).await.unwrap();
        }
        report
    }

    pub fn subject(&mut self, name: &str) -> Id {
        let id = Id::fresh();
        self.make(vec![Change::Subject(Subject { id, name: name.into(), color: "#2f7de1".into(), guest: false })]);
        id
    }

    pub fn task(&mut self, title: &str, subject: Option<Id>, list: Option<Id>) -> Id {
        let id = Id::fresh();
        self.make(vec![Change::Task(Task { id, title: title.into(), subject, list, ..Task::default() })]);
        id
    }

    pub fn edit(&mut self, id: Id, change: impl FnOnce(&mut Task)) {
        let mut task = self.book.task(id).cloned().unwrap();
        change(&mut task);
        self.make(vec![Change::Task(task)]);
    }

    pub fn titles(&self) -> Vec<&str> {
        let mut titles: Vec<_> = self.book.tasks.iter().map(|task| task.title.as_str()).collect();
        titles.sort();
        titles
    }
}

#[track_caller]
pub fn settle<'a>(devices: &'a mut [&mut Device], check: impl Fn(&[&mut Device]) -> bool + 'a) -> impl Future<Output = ()> + 'a {
    let place = Location::caller();
    async move {
        for _ in 0..1500 {
            let mut quiet = true;
            for device in devices.iter_mut() {
                quiet &= !device.step().await.changed;
            }
            if quiet && check(devices) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let seen: Vec<_> = devices.iter().map(|device| format!("{:?} {:?}", device.sync.state(), device.titles())).collect();
        panic!("nothing happened within thirty seconds at {place}: {seen:#?}");
    }
}

pub fn is_live(device: &Device) -> bool {
    device.sync.state() == State::Live && device.sync.is_sent()
}

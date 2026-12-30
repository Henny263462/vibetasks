use crate::link::Link;
use crate::why::why;
use gpui::Context;
use vibetasks_lang::{code, t};
use vibetasks_sync::vibesync::{About, AccountState, Error, Fault, HOME, Result, SignUp, Sync};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Step {
    #[default]
    In,
    Up,
    Rescue,
    Confirm,
    Waiting,
}

#[derive(Clone)]
pub struct Entry {
    pub step: Step,
    pub server: String,
    pub email: String,
    pub rescue: String,
    pub about: Option<About>,
    pub busy: bool,
    pub note: Option<String>,
    password: String,
    then: AccountState,
}

impl Default for Entry {
    fn default() -> Self {
        Self {
            step: Step::In,
            server: HOME.into(),
            email: String::new(),
            rescue: String::new(),
            about: None,
            busy: false,
            note: None,
            password: String::new(),
            then: AccountState::Active,
        }
    }
}

impl Entry {
    pub fn shown(&self) -> Self {
        Self { password: String::new(), ..self.clone() }
    }
}

async fn sign_in(sync: Sync, server: String, email: String, password: String) -> Result<AccountState> {
    match sync.sign_in(&server, &email, &password).await {
        Ok(_) => Ok(AccountState::Active),
        Err(Error::Refused(Fault::State, Some(state))) if state == "confirm" => Ok(AccountState::Confirm),
        Err(Error::Refused(Fault::State, Some(state))) if state == "waiting" => Ok(AccountState::Waiting),
        Err(error) => Err(error),
    }
}

impl Link {
    fn work<T: 'static, F: Future<Output = Result<T>> + 'static>(
        &mut self,
        cx: &mut Context<Self>,
        job: impl FnOnce(Sync) -> F,
        then: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        let Some(sync) = self.sync.clone().filter(|_| !self.entry.busy) else { return };
        (self.entry.busy, self.entry.note) = (true, None);
        let job = job(sync);
        cx.spawn(async move |this, cx| {
            let done = job.await;
            let _ = this.update(cx, |link, cx| {
                link.entry.busy = false;
                match done {
                    Ok(value) => then(link, value, cx),
                    Err(error) => link.entry.note = Some(why(&error)),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn turn_to(&mut self, step: Step, cx: &mut Context<Self>) {
        (self.entry.step, self.entry.note) = (step, None);
        cx.notify();
    }

    pub fn ask_server(&mut self, server: String, cx: &mut Context<Self>) {
        self.entry.about = None;
        self.work(cx, |sync| async move { sync.about(&server).await }, |link, about, _| link.entry.about = Some(about));
    }

    fn at(&mut self, state: AccountState, cx: &mut Context<Self>) {
        self.entry.step = match state {
            AccountState::Active => Step::In,
            AccountState::Confirm => Step::Confirm,
            AccountState::Waiting => Step::Waiting,
            AccountState::Blocked => {
                self.entry.note = Some(t("This account is blocked.").into());
                Step::In
            }
        };
        if self.entry.step != Step::Confirm {
            self.entry.password.clear();
        }
        self.trade(cx);
    }

    pub fn enter(&mut self, server: String, email: String, password: String, cx: &mut Context<Self>) {
        (self.entry.server, self.entry.email, self.entry.password) = (server.clone(), email.clone(), password.clone());
        self.work(cx, |sync| sign_in(sync, server, email, password), Self::at);
    }

    pub fn sign_up(&mut self, server: String, email: String, name: String, password: String, invite: String, cx: &mut Context<Self>) {
        (self.entry.server, self.entry.email, self.entry.password) = (server.clone(), email.clone(), password.clone());
        let new = SignUp { server, email, name, password, lang: code().into(), code: invite };
        self.work(
            cx,
            |sync| async move { sync.sign_up(new).await },
            |link, joined, _| (link.entry.step, link.entry.rescue, link.entry.then) = (Step::Rescue, joined.rescue, joined.state),
        );
    }

    fn enter_again(&mut self, cx: &mut Context<Self>) {
        let (server, email, password) = (self.entry.server.clone(), self.entry.email.clone(), self.entry.password.clone());
        self.entry.step = Step::In;
        self.enter(server, email, password, cx);
    }

    pub fn noted(&mut self, cx: &mut Context<Self>) {
        self.entry.rescue.clear();
        match self.entry.then {
            AccountState::Active => self.enter_again(cx),
            other => self.at(other, cx),
        }
    }

    pub fn confirm(&mut self, code: String, cx: &mut Context<Self>) {
        let (server, email, password) = (self.entry.server.clone(), self.entry.email.clone(), self.entry.password.clone());
        self.work(
            cx,
            |sync| async move { sync.confirm(&server, &email, &password, &code).await },
            |link, state, cx| match state {
                AccountState::Active => link.enter_again(cx),
                other => link.at(other, cx),
            },
        );
    }

    pub fn sign_out(&mut self, cx: &mut Context<Self>) {
        self.work(cx, |sync| async move { sync.sign_out().await }, |link, (), cx| link.trade(cx));
    }
}

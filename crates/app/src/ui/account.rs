use super::settings::Settings;
use super::widgets::{block, field, icon, link as words, main_button, quiet_button};
use crate::data::data;
use crate::entry::{Entry, Step};
use crate::link::{Link, Sign, link};
use crate::theme::{Colors, colors};
use gpui::{App, ClipboardItem, Context, Div, Entity, Subscription, Window, div, prelude::*, px};
use gpui_component::input::{IndentInline, Input, InputEvent, InputState, OutdentInline};
use vibetasks_lang::{t, tf};
use vibetasks_sync::Need;
use vibetasks_sync::vibesync::Entry as Gate;

pub struct Account {
    server: Entity<InputState>,
    email: Entity<InputState>,
    name: Entity<InputState>,
    password: Entity<InputState>,
    code: Entity<InputState>,
    asked: String,
    _watch: Vec<Subscription>,
}

impl Account {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let own = link(cx);
        let entry = &own.read(cx).entry;
        let (server, email) = (entry.server.clone(), entry.email.clone());
        let mut input = |value: String, hint: &'static str| cx.new(|cx| InputState::new(window, cx).placeholder(hint).default_value(value));
        let (server, email) = (input(server, "https://"), input(email, t("name@example.com")));
        let (name, password, code) = (input(String::new(), t("The others see this name")), input(String::new(), ""), input(String::new(), ""));
        password.update(cx, |state, cx| state.set_masked(true, window, cx));
        let mut watch = vec![cx.observe(&own, |_, _, cx| cx.notify()), cx.observe(&data(cx), |_, _, cx| cx.notify())];
        for state in [&server, &email, &name, &password, &code] {
            watch.push(cx.subscribe_in(state, window, |account, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => account.go(window, cx),
                InputEvent::Blur => account.ask(cx),
                InputEvent::Change => link(cx).update(cx, |link, cx| {
                    link.entry.note = None;
                    cx.notify();
                }),
                _ => cx.notify(),
            }));
        }
        Self { server, email, name, password, code, asked: String::new(), _watch: watch }
    }

    fn read(&self, state: &Entity<InputState>, cx: &App) -> String {
        state.read(cx).value().trim().to_string()
    }

    fn ask(&mut self, cx: &mut Context<Self>) {
        let (own, server) = (link(cx), self.read(&self.server, cx));
        if own.read(cx).entry.step == Step::Up && !server.is_empty() && server != self.asked {
            self.asked = server.clone();
            own.update(cx, |link, cx| link.ask_server(server, cx));
        }
    }

    fn turn(&mut self, step: Step, cx: &mut Context<Self>) {
        link(cx).update(cx, |link, cx| link.turn_to(step, cx));
        self.asked.clear();
        self.ask(cx);
    }

    fn go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (own, step) = (link(cx), link(cx).read(cx).entry.step);
        let (server, email, name, code) =
            (self.read(&self.server, cx), self.read(&self.email, cx), self.read(&self.name, cx), self.read(&self.code, cx));
        let password = self.password.read(cx).value().to_string();
        let missing = match step {
            Step::In => server.is_empty() || email.is_empty() || password.is_empty(),
            Step::Up => server.is_empty() || email.is_empty() || password.is_empty() || name.is_empty(),
            Step::Confirm => code.is_empty(),
            Step::Rescue | Step::Waiting => true,
        };
        own.update(cx, |link, cx| match step {
            _ if link.entry.busy => {}
            Step::In | Step::Up | Step::Confirm if missing => {
                link.entry.note = Some(t("Fill in everything first.").into());
                cx.notify();
            }
            Step::Up if password.chars().count() < 10 => {
                link.entry.note = Some(t("Take a password with at least 10 characters. It also protects your data from the server.").into());
                cx.notify();
            }
            Step::In => link.enter(server, email, password, cx),
            Step::Up => link.sign_up(server, email, name, password, code, cx),
            Step::Confirm => link.confirm(code, cx),
            Step::Rescue | Step::Waiting => {}
        });
        if step != Step::In {
            self.code.update(cx, |code, cx| code.set_value("", window, cx));
        }
    }

    fn row(&self, name: &'static str, state: &Entity<InputState>, c: &Colors) -> Div {
        block(name, c).child(field(state, c))
    }

    fn secret(&self, c: &Colors) -> Div {
        let input = Input::new(&self.password).appearance(false).bordered(false).focus_bordered(false).mask_toggle();
        let plate = div().h(px(38.)).px(px(3.)).flex().items_center().rounded(px(9.)).border_1().border_color(c.line).bg(c.panel);
        block(t("Password"), c).child(plate.text_size(px(14.)).child(input))
    }

    fn page(&self, id: &'static str, label: &'static str, c: &Colors, cx: &Context<Self>) -> impl IntoElement + use<> {
        let server = self.read(&self.server, cx);
        words(id, label, c).on_click(move |_, _, cx| cx.open_url(&server))
    }

    fn form(&self, entry: &Entry, c: &Colors, cx: &mut Context<Self>) -> Div {
        let step = entry.step;
        let about = entry.about.as_ref().filter(|_| step == Step::Up);
        let needs = about.is_some_and(|about| about.entry == Gate::Invite || about.setup);
        let hint = about.and_then(|about| match about.entry {
            _ if about.setup => Some(t("This server has no account yet. The first one needs the setup code from its log.")),
            Gate::Invite => Some(t("This server only takes people with an invite code.")),
            Gate::Request => Some(t("An admin of this server has to agree before you can sign in.")),
            Gate::Closed => Some(t("This server takes no new accounts.")),
            _ => None,
        });
        let (yes, other, next) = match step {
            Step::Up => (t("Create account"), t("I have an account"), Step::In),
            _ => (t("Sign in"), t("Create account"), Step::Up),
        };
        let go = main_button("enter", if entry.busy { t("One moment …") } else { yes }, c).when(entry.busy, |button| button.opacity(0.6));
        let foot = div()
            .pt(px(4.))
            .flex()
            .items_center()
            .gap(px(9.))
            .child(go.on_click(cx.listener(|account, _, window, cx| account.go(window, cx))))
            .child(quiet_button("other", other, c).on_click(cx.listener(move |account, _, _, cx| account.turn(next, cx))))
            .when(step == Step::In, |foot| foot.child(div().pl(px(6.)).child(self.page("forgot", t("Forgot your password?"), c, cx))));
        div()
            .child(self.row(t("Server"), &self.server, c))
            .when(step == Step::Up, |form| form.child(self.row(t("Name"), &self.name, c)))
            .child(self.row(t("E-mail address"), &self.email, c))
            .child(self.secret(c))
            .children(hint.map(|hint| div().text_size(px(13.)).text_color(c.mid).child(hint)))
            .when(needs, |form| form.child(self.row(t("Code"), &self.code, c)))
            .child(foot)
    }

    fn rescue(&self, key: String, c: &Colors, cx: &mut Context<Self>) -> Div {
        let shown = div().p(px(13.)).rounded(px(10.)).border_1().border_color(c.line).bg(c.bg).text_size(px(15.)).line_height(px(24.));
        let done = main_button("noted", t("I have saved it"), c);
        div()
            .child(div().font_weight(gpui::FontWeight::SEMIBOLD).child(t("Your rescue key")))
            .child(div().text_size(px(13.5)).text_color(c.mid).child(t(
                "If you forget your password, only this key gets your data back. Nobody else has it, and it is shown only now. Write it down or save it somewhere safe.",
            )))
            .child(shown.child(key.clone()))
            .child(
                div()
                    .flex()
                    .gap(px(9.))
                    .child(done.on_click(cx.listener(|_, _, _, cx| link(cx).update(cx, |link, cx| link.noted(cx)))))
                    .child(quiet_button("copy", t("Copy"), c).on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(key.clone())))),
            )
    }

    fn outside(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let entry = link(cx).read(cx).entry.shown();
        let note = |text: String| div().text_size(px(13.5)).text_color(c.mid).child(text);
        let back = quiet_button("back", t("Back"), c).on_click(cx.listener(|account, _, _, cx| account.turn(Step::In, cx)));
        let body = match entry.step {
            Step::In | Step::Up => self.form(&entry, c, cx),
            Step::Rescue => self.rescue(entry.rescue.clone(), c, cx),
            Step::Confirm => {
                let go = main_button("confirm", t("Confirm"), c).on_click(cx.listener(|account, _, window, cx| account.go(window, cx)));
                let text = tf("A code was sent to {}. If it does not arrive, look into the spam folder.", &[&entry.email]);
                div().child(note(text)).child(self.row(t("Code"), &self.code, c)).child(div().flex().gap(px(9.)).child(go).child(back))
            }
            Step::Waiting => div()
                .child(note(t("An admin of the server has to agree first. After that you can sign in here.").into()))
                .child(div().flex().child(back)),
        };
        let intro = t(
            "With an account your tasks are the same on all your computers, and you can share lists with others. Everything is encrypted before it leaves this computer. Without an account everything works as before.",
        );
        div()
            .pt(px(4.))
            .max_w(px(480.))
            .child(div().pb(px(16.)).text_size(px(13.5)).line_height(px(21.)).text_color(c.mid).child(intro))
            .child(body.flex().flex_col().gap(px(13.)))
            .children(entry.note.map(|text| div().pt(px(13.)).text_size(px(13.5)).text_color(c.danger).child(text)))
    }
}

impl Settings {
    pub(super) fn account_ready(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.account.is_none() {
            self.account = Some(cx.new(|cx| Account::new(window, cx)));
        }
    }

    pub(super) fn inside(&self, own: &Link, c: &Colors, cx: &App) -> Option<Div> {
        let sync = own.sync.as_ref()?;
        let (me, server) = (sync.me()?, sync.server()?);
        let (sign, text) = own.sign(cx)?;
        let (color, name) = match sign {
            Sign::Fine => (c.good, "cloud-check"),
            Sign::Busy => (c.low, "cloud"),
            Sign::Offline => (c.low, "cloud-off"),
            Sign::Bad => (c.danger, "cloud-alert"),
        };
        let settle = |label| quiet_button("settle", label, c).on_click(|_, _, cx| link(cx).update(cx, |link, cx| link.settle(cx)));
        let (note, act) = match own.need {
            Need::Stranger => (
                t("They were synced with another account before. Sign out, or use them with this account too."),
                Some(settle(t("Use with this account"))),
            ),
            Need::Removed => (t("Here they are all still there."), Some(settle(t("Upload again")))),
            _ => ("", None),
        };
        let leave = quiet_button("leave", t("Sign out"), c).on_click(|_, _, cx| link(cx).update(cx, |link, cx| link.sign_out(cx)));
        let page = server.clone();
        let web = quiet_button("web", t("Open web page"), c).on_click(move |_, _, cx| cx.open_url(&page));
        let state = div().children(act).child(icon(name, 20., color)).flex().flex_row_reverse().items_center().gap(px(12.));
        Some(
            div()
                .child(self.line(me.name, format!("{} · {server}", me.email), c, leave))
                .child(self.line(text, note, c, state))
                .child(self.line(t("Devices, password and storage"), t("You find them on the web page of the server."), c, web))
                .child(self.line(t("Your key"), t("If somebody invites you, you can compare it with what they see."), c, div()).border_0().pb(px(2.)))
                .children(sync.fingerprint().map(|key| div().pb(px(13.)).text_size(px(13.)).text_color(c.mid).child(key)))
                .child(self.text(
                    &[t(
                        "All Vibe apps on this computer use the same account. Signing out here signs them out too. Your tasks stay on this computer.",
                    )],
                    c,
                )),
        )
    }

    pub(super) fn sync(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let own = link(cx);
        let own = own.read(cx);
        self.inside(own, c, cx).unwrap_or_else(|| div().children(self.account.clone()))
    }
}

impl Render for Account {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let body = self.outside(&c, cx);
        div()
            .capture_action(cx.listener(|_, _: &IndentInline, window, cx| {
                window.focus_next(cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|_, _: &OutdentInline, window, cx| {
                window.focus_prev(cx);
                cx.stop_propagation();
            }))
            .child(body)
    }
}

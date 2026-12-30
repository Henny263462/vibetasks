use super::settings::Settings;
use super::widgets::{choice, choices};
use crate::NAME;
use crate::renew::Renew;
use crate::saved::Saved;
use crate::shelf::shelf;
use crate::stage::stage;
use crate::theme::Colors;
use gpui::{Context, Div, div, prelude::*};
use vibetasks_lang::t;
use vibetasks_win::{autostart, set_autostart};

impl Settings {
    fn switch(&self, on: bool, c: &Colors, cx: &mut Context<Self>, change: fn(&mut Saved, bool)) -> Div {
        let both = [(t("On"), true), (t("Off"), false)];
        choices(c).children(both.map(|(label, new)| self.pick(choice(label, on == new, c), cx, move |saved| change(saved, new))))
    }

    fn starts(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let on = autostart(NAME);
        let both = [(t("On"), true), (t("Off"), false)].map(|(label, new)| {
            choice(label, on == new, c).on_click(cx.listener(move |settings, _, _, cx| {
                let exe = std::env::current_exe().ok().filter(|_| new);
                if let Err(error) = set_autostart(NAME, exe.as_deref(), crate::QUIET) {
                    let _ = settings.main.update(cx, |main, cx| main.say(format!("{error:#}"), true, cx));
                }
                cx.notify();
            }))
        });
        choices(c).children(both)
    }

    pub(super) fn behave(&self, c: &Colors, cx: &mut Context<Self>) -> Vec<Div> {
        let saved = shelf(cx).read(cx).saved.clone();
        let keys = self.switch(saved.hotkey, c, cx, |saved, on| saved.hotkey = on);
        let stay = self.switch(saved.background, c, cx, |saved, on| saved.background = on);
        let note = match saved.hotkey && Renew::official() && !stage(cx).read(cx).has_hotkey() {
            true => t("Another program already uses this shortcut."),
            false => t("Opens a small field for a new task while you are in another app."),
        };
        let kinds = [(t("Short"), false), (t("Step by step"), true)];
        let kinds = kinds.map(|(label, new)| self.pick(choice(label, saved.options == new, c), cx, move |saved| saved.options = new));
        let form = t(
            "Step by step asks for one thing after the other: Tab changes the choice, Enter goes on, Esc goes back. In the short field, Tab gets you there too.",
        );
        let mut lines = vec![
            self.line(t("Shortcut Ctrl Alt H"), note, c, keys),
            self.line(t("Field for new tasks"), form, c, choices(c).children(kinds)),
            self.line(t("Keep running when closed"), t("VibeTasks stays next to the clock, so the shortcut keeps working."), c, stay),
        ];
        if Renew::official() && saved.background {
            let starts = self.starts(c, cx);
            lines.push(self.line(t("Start with Windows"), t("Starts without a window, next to the clock."), c, starts));
        }
        lines
    }

    pub(super) fn reminders(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let saved = shelf(cx).read(cx).saved.clone();
        let hour = |hour: i8| if hour == 0 { t("Off").to_string() } else { format!("{hour}:00") };
        let evening =
            [0, 15, 16, 17, 18, 19, 20].map(|new| self.pick(choice(hour(new), saved.evening == new, c), cx, move |saved| saved.evening = new));
        let morning = [0, 6, 7, 8].map(|new| self.pick(choice(hour(new), saved.morning == new, c), cx, move |saved| saved.morning = new));
        let ahead = [(0, t("Off")), (2, t("2 days")), (3, t("3 days")), (7, t("1 week"))]
            .map(|(new, name)| self.pick(choice(name, saved.ahead == new, c), cx, move |saved| saved.ahead = new));
        div()
            .child(self.line(t("The day before"), t("Reminds you of what is due tomorrow."), c, choices(c).children(evening)))
            .child(self.line(t("In the morning"), t("Reminds you of what is due today."), c, choices(c).children(morning)))
            .child(self.line(t("Before exams"), t("An extra reminder, so there is time left to study."), c, choices(c).children(ahead)))
            .child(self.text(&[t("Windows shows the reminders, even when VibeTasks is closed.")], c))
    }
}

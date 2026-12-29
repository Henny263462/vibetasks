use super::settings::Settings;
use super::widgets::quiet_button;
use crate::data::data;
use crate::days::today;
use crate::theme::Colors;
use gpui::{Context, Div, PathPromptOptions, div, prelude::*};
use std::path::{Path, PathBuf};
use vibetasks_lang::{t, tf};
use vibetasks_store::book::Book;
use vibetasks_store::{Result, backup, old, old_place};

fn hausi() -> Option<PathBuf> {
    old_place(&dirs::data_local_dir()?)
}

impl Settings {
    fn say(&self, text: String, bad: bool, cx: &mut Context<Self>) {
        self.note.replace(Some((text.clone(), bad)));
        let _ = self.main.update(cx, |main, cx| main.say(text, bad, cx));
        cx.notify();
    }

    fn save_as(&self, cx: &mut Context<Self>) {
        let folder = dirs::document_dir().unwrap_or_default();
        let asked = cx.prompt_for_new_path(&folder, Some(&format!("VibeTasks {}.json", today())));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = asked.await else { return };
            let _ = this.update(cx, |settings, cx| {
                let done = backup::save(&path, &data(cx).read(cx).book);
                match done {
                    Ok(()) => settings.say(tf("Saved as {}", &[&path.display()]), false, cx),
                    Err(error) => settings.say(format!("{error:#}"), true, cx),
                }
            });
        })
        .detach();
    }

    fn load(&self, path: &Path, read: fn(&Path) -> Result<Book>, cx: &mut Context<Self>) {
        match read(path) {
            Ok(book) => {
                self.note.replace(None);
                data(cx).update(cx, |data, cx| data.take(book, cx));
            }
            Err(error) => self.say(format!("{error:#}"), true, cx),
        }
    }

    fn load_file(&self, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(t("Choose").into()) });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = asked.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let _ = this.update(cx, |settings, cx| settings.load(&path, backup::load, cx));
        })
        .detach();
    }

    pub(super) fn depot(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let folder = crate::saved::folder();
        let book = &data(cx).read(cx).book;
        let counts =
            tf("{} tasks, {} subjects and {} lessons in {}", &[&book.tasks.len(), &book.subjects.len(), &book.lessons.len(), &folder.display()]);
        let show = quiet_button("data-open", t("Open folder"), c).on_click(move |_, _, cx| cx.open_with_system(&folder));
        let save = quiet_button("data-save", t("Save as …"), c).on_click(cx.listener(|settings, _, _, cx| settings.save_as(cx)));
        let load = quiet_button("data-load", t("Choose file"), c).on_click(cx.listener(|settings, _, _, cx| settings.load_file(cx)));
        let hausi = hausi().map(|path| {
            let take = quiet_button("data-hausi", t("Take over"), c).on_click(cx.listener(move |settings, _, _, cx| settings.load(&path, old, cx)));
            self.line(t("From Hausi"), t("The old Hausi was found on this computer. Takes over its timetable and tasks."), c, take)
        });
        let note = self.note.borrow().clone();
        div()
            .child(self.line(t("Your database"), counts, c, show))
            .child(self.line(
                t("Backup"),
                t("Writes everything into one file. VibeTasks also keeps a copy of the last seven days by itself."),
                c,
                save,
            ))
            .child(self.line(t("Read a backup"), t("Adds what is missing. Nothing that you have now is deleted."), c, load))
            .children(hausi)
            .children(note.map(|(text, bad)| div().pt(gpui::px(14.)).text_color(if bad { c.danger } else { c.good }).child(text)))
    }
}

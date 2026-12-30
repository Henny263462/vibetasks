use vibetasks_lang::t;
use vibetasks_sync::vibesync::{Error, Fault, Trouble};

pub fn why(error: &Error) -> String {
    let text = match error {
        Error::Offline(_) => t("The server cannot be reached. Check your connection and the address."),
        Error::Foreign => t("There is no VibeSync at this address."),
        Error::Old => t("VibeTasks needs an update first."),
        Error::SignedOut => t("Sign in first."),
        Error::KeyChanged => t("The key of this person is not the one known so far. Ask them before you share anything."),
        Error::ReadOnly => t("You can only read this list."),
        Error::NoSpace => t("This list does not exist any more."),
        Error::Name => t("This name is not allowed."),
        Error::Keys(_) => t("This does not fit. Check whether everything was copied."),
        Error::Local(text) => return text.clone(),
        Error::Refused(fault, _) => refused(*fault),
    };
    text.into()
}

fn refused(fault: Fault) -> &'static str {
    match fault {
        Fault::Bad => t("Something is missing or not allowed here."),
        Fault::Closed => t("This server takes no new accounts."),
        Fault::Code => t("This code is wrong or no longer valid."),
        Fault::Forbidden | Fault::LastAdmin => t("You are not allowed to do that."),
        Fault::Full => t("The storage of the owner is full."),
        Fault::Large => t("This is too large."),
        Fault::Login => t("The e-mail address or the password is wrong."),
        Fault::Mail => t("The server could not send an e-mail."),
        Fault::Missing => t("This does not exist any more."),
        Fault::Often => t("Too many attempts. Wait a few minutes."),
        Fault::State => t("This account is blocked."),
        Fault::Taken => t("There is already an account with this e-mail address."),
        Fault::Epoch | Fault::Server => t("The server has a problem. Try again later."),
    }
}

pub fn trouble(what: Trouble) -> &'static str {
    match what {
        Trouble::Full => t("The storage is full. Everything is still here, but nothing is sent."),
        Trouble::Large => t("There is too much in one place to send it."),
        Trouble::Unreadable => t("A newer VibeTasks has written something. Update this one."),
        Trouble::Keys => t("The server sends keys that do not fit. For safety, this part is not synced."),
    }
}

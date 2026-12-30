<p align="center"><img src="docs/logo.svg" width="96" alt="VibeTasks"></p>
<h1 align="center">VibeTasks</h1>
<p align="center">Homework, exams and your timetable in one fast app.</p>
<p align="center"><a href="https://github.com/Henny263462/vibetasks/releases/latest/download/VibeTasks-Setup.exe">Download for Windows</a> · <a href="https://henny263462.github.io/vibetasks/">Website</a> · <a href="https://henny263462.github.io/vibe/">All Vibe apps</a></p>

![The task list with an open exam next to it](docs/shots/start-light.webp)

Write "Math p. 42 by Friday" and VibeTasks knows the subject and the date. It is the successor of Hausi, written from scratch and entirely in Rust, and [GPUI](https://www.gpui.rs) draws the interface on the graphics card.

The interface speaks English and German, and it understands tasks in both languages.

## Download

For Windows 10 and 11, 64-bit:

- [VibeTasks-Setup.exe](https://github.com/Henny263462/vibetasks/releases/latest/download/VibeTasks-Setup.exe) installs it for your account, without administrator rights. You can remove it in the Windows settings.
- [VibeTasks.exe](https://github.com/Henny263462/vibetasks/releases/latest/download/VibeTasks.exe) is the portable version: one file that runs from anywhere.

The files are not signed, so Windows may warn you on the first start. Choose "More info" and then "Run anyway" if you trust them, or [build it yourself](#build).

### Updates

VibeTasks updates itself, installed or portable. It looks for a new version at the start and every hour, loads it in the background, compares its SHA-256 with the one GitHub lists and uses it from the next start on. "Restart" at the top switches at once.
Under Settings, Updates you can turn this off or change the channel:

| Channel | What you get |
| --- | --- |
| Release | Finished versions |
| Dev | A new build after every change to the program. It may have bugs. Also under [Releases](https://github.com/Henny263462/vibetasks/releases) |

If you go back from Dev to Release, you keep your build until a newer release is out.
The check asks GitHub for the list of versions and sends nothing about you or your tasks. A program you built yourself does not update.

## What it does

- Recognizes subject, date and exams while you type: "tomorrow", "by Friday", "on 14 January", "in 2 weeks", "next lesson"
- Puts homework without a date on the next lesson of the subject
- Timetable with double lessons, A and B weeks, rooms and your own times. Drag a lesson to move it
- Calendar with everything that is due, and the lessons of each day
- Reminders from Windows the evening before, in the morning and some days before an exam, even when VibeTasks is closed
- A small field for a new task from any other app, with `Ctrl Alt H`. Or step by step: `Tab` goes through today's subjects, starting with the one you have now, and `Enter` goes on to the date. In the settings you can have it start that way
- Notes for each task, search, and undo for everything you tick off or delete
- Takes over tasks and timetable from the old Hausi
- Light, dark or like Windows, ten accent colours and six backgrounds

It does not manage grades.

## Sync and shared lists

So far only in the Dev channel.

With a [VibeSync](https://github.com/Henny263462/vibesync) account your tasks, subjects and timetable are the same on all your computers. You find it under Settings, Sync. Without an account everything stays on your computer and works the same.

- The server address can be changed, so you can run your own server
- Everything is encrypted on your computer. The server cannot read it
- You can go on working without internet. If two devices change different parts of the same task, both changes stay
- A shared list, for example the homework of a class, belongs to several people. Invite them by e-mail address or with a link, and choose who can edit and who can only read
- Everybody ticks off the tasks of a shared list for themselves
- Nothing on your computer is deleted because a list is no longer shared or the server is gone

## Keys

| Key | What happens |
| --- | --- |
| `Ctrl Alt H` | New task from any other app |
| `Tab` | In that field: choose step by step. Then next choice, `Shift Tab` goes back one |
| `Enter`, `Esc` | Next step, one step back |
| First letter | Jump to that subject |
| `Ctrl Enter` | Save at once |
| `Ctrl N` | New task |
| `Ctrl 1` to `Ctrl 4` | Tasks, calendar, timetable, done |
| `Ctrl F` | Search |
| `Ctrl Z` | Undo the last tick, deletion or move |
| `Ctrl B` | Show or hide the sidebar |
| `Ctrl ,` | Settings |

## Your data

Everything is stored in `%LOCALAPPDATA%\VibeTasks\tasks.redb`. It only leaves your computer if you sign in under Sync, and then encrypted. The database is [redb](https://www.redb.org), which is written in Rust too. The folder `backup` next to it holds a readable copy of the last seven days on which you used VibeTasks, and one more from before the update that brought sync and before the first sync.

Closing the window keeps VibeTasks next to the clock, so that the shortcut works. You can turn that off in the settings.

## Build

You need [Rust](https://rustup.rs) and the C++ build tools for Windows.

```
cargo build --release -p vibetasks
cargo test --workspace
python tools/check.py
```

| Crate | What it holds |
| --- | --- |
| `core` | Tasks, subjects, timetable, dates and the reading of typed text |
| `store` | Database, backups and the import from Hausi |
| `sync` | Compares the database with VibeSync |
| `win` | Reminders, tray icon, shortcut and autostart |
| `update` | Updates from GitHub |
| `lang` | English and German |
| `app` | The interface |

No file is longer than 300 lines; `tools/check.py` makes sure of that.

## License

[AGPL-3.0](LICENSE). The font Inter (SIL Open Font License) and the Lucide icons (ISC) keep their own licences, see [licenses](licenses).

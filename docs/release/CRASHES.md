# Crash reports

**Recommended: the app never sends one by itself.** After a crash it shows a short report. The person copies it, or opens it
on GitHub with one press, reads it there, and submits it or closes the page. This needs no account, no server and no money, and
it is what the Rust app does now. Kai chooses; the other ways are below.

## What a report holds

```
Crash 1a2b3c4d
Neue (Rust preview) 2.0.0 · windows (x86_64)

panic: (its words stay on this device)
  at com.kaiharimoto.rs.neue_pages.decks(decks.rs:40)
  at com.kaiharimoto.rs.neue_pages.shell.Shell.input
```

- The crash's name. Two people with the same crash have the same name, and a release's notes say "Fixes crash 1a2b3c4d".
- The app's version, the system and its kind of processor. On Android, the version of Android and the device's model.
- The kind of error, and the app's own functions it was in, with file and line.

An error's words are left out, because they can be the person's: Rust says "it is inside `Moss Golem for the regional`" when a
deck's name is cut wrongly, and an error on a file names the folder, which often holds the person's name. Eighteen sentences
of Rust's own that can hold nothing but numbers are let through. The file and line lead to the rest in the source.

The report is made from a list of what may go in, not by taking things out. A line the app does not know is left out. The desk
and the APK make the same report, and a test holds them to each other with made-up names hidden in every part of a crash
(`rust/crates/neue-host/tests/crash_report.rs`).

The whole trace and the log's last lines stay on the person's computer, in `last-crash.txt` and `crashes/`. No report takes
them.

## How a person meets it

| When | What they see |
| --- | --- |
| The next start after a crash | A note, "Neue closed after an error last time", with **Copy report** |
| Two crashes in a row at the start | A window of its own with the report, and **Copy**, **Report** and **Continue** |
| On Android | A screen with the report, and **Share report** and **Continue** |

What is shown is all that is copied, shared or opened. Nothing leaves the computer before a press. **Report** opens GitHub's
new-issue page with the report in its address, so GitHub has the text from that press on, before it is submitted. An
issue on GitHub is public, and submitting one needs a GitHub account.

## Where it could go

| | Costs | Who can send | Who sees it | What it asks of kai |
| --- | --- | --- | --- | --- |
| **GitHub issues** (now, recommended) | Nothing | Whoever has a GitHub account | Everyone | Read the issues |
| Copy, and paste it somewhere kai names, such as a chat server | Nothing | Everyone | Whoever is there | Name the place |
| An e-mail address made for it | Nothing, or a domain's mail | Everyone | Kai, with the sender's address | Open the mailbox. The sender's address is personal data |
| A crash service such as [Sentry](https://sentry.io/pricing) | Free for one person and 5,000 errors a month; the next plan is about $26 a month | Everyone, in one press | Kai | Open an account, a privacy notice, and one more company holding the reports |
| A server of kai's own | A server | Everyone, in one press | Kai | Run and guard it |

Sentry's prices are as other sites gave them on 23 December 2026; its own page could not be read from here, so check it
before choosing.

GitHub is enough to begin with. Its weakness is that most players have no account there, so **Copy report** has to have a place
to go: the second row, a place kai names, costs nothing and closes that gap. A service is worth its privacy notice only when
more reports come in than can be read.

## For kai to choose

1. Keep GitHub and Copy, with nothing sent by itself. *Recommended.*
2. The place to name beside **Copy report** for people with no GitHub account. Until there is one, the note names none.

## Not done

- The Kotlin app still puts the first 5,000 characters of the whole trace into the issue. Its reports can hold a deck's name
  or a folder's. It is worth changing if the Kotlin app is the one released to the public.
- The Kotlin app's diagnostics file (Settings, Diagnostics) has no Rust twin yet. It holds the log, which is more than
  a stranger should be asked for. It should stay a thing kai asks one person for, never the first step.

//! What the app wrote down: a deck's guide, the decisions, the digest and its measures, the crashes, and what the app is now.

use neue_core::ai::feedback::{self, Tap};
use neue_core::ai::report::book::guide_book::{self, Chapter, GuideBook};
use neue_core::ai::report::book::guide_pages;
use neue_core::ai::swarm::campaign;
use neue_core::ai::tool_spec;
use neue_core::ai::trace::run_trace::{self, RunTrace};
use neue_core::ai::web::untrusted;
use neue_core::crash::crash_again;
use neue_core::crash::crash_entry::{self, CrashEntry, crash_journal};
use neue_core::crash::crash_status::{self, release_notes_book};
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::operator::operator_digest::{self, DigestCrew, DigestInput, HOUR_MS};
use neue_core::operator::operator_log::{self, OperatorAlive, OperatorRefusal};
use neue_core::operator::paired_measures::{self, MeasuresInput};
use neue_core::operator::run_hours::{self, RunHours};
use neue_core::operator::{decision_log, operator_tools as names};
use neue_core::update::app_version::AppVersion;

use super::runs::{CrewLog, CrewRun};
use super::{Answer, DAY_MS, Tools, safe_id, said, trimmed};
use neue_host::crash;
use neue_host::log::{self, Stamps};

use crate::center::{ALIVE, BEFORE, REFUSED};
use crate::decisions;
use crate::files::{Files, Found, size};
use crate::words::{NOTE, named, quote};

/// `GuidePages.find(book, id)`: the chapter whose id, or else whose title, is `id`.
fn find<'a>(book: &'a GuideBook, id: &str) -> Option<&'a Chapter> {
    let titled = |c: &&Chapter| kotlin::equals_ignore_case(&c.title, id);
    book.chapters.iter().find(|c| c.id == id).or_else(|| book.chapters.iter().find(titled))
}

impl Tools {
    #[allow(clippy::case_sensitive_file_extension_comparisons)] // As Kotlin reads the names.
    pub(super) fn guide(&self, input: &Object) -> Result<String, String> {
        let files = self.files()?;
        let Some(deck) = trimmed(input, "deck") else {
            let mut books = files.inside("ai/guides");
            books.retain(|f| !f.folder && f.name().ends_with(".book.json"));
            books.sort_by_key(|f| std::cmp::Reverse(f.changed));
            if books.is_empty() {
                return Ok("No deck has a guide book yet.".to_string());
            }
            let line = |f: &Found| {
                let book = guide_book::read(files.text(&f.rel).as_deref());
                let title = book.map_or("(unreadable)".to_string(), |b| named(&b.title));
                let id = f.name().trim_end_matches(".book.json");
                let id = named(id);
                format!("- {id} \u{b7} {title} \u{b7} {} \u{b7} changed {}", size(f.size), self.when(f.changed))
            };
            let lines: Vec<String> = books.iter().map(line).collect();
            return Ok(format!("Guide books, newest first:\n{}", lines.join("\n")));
        };
        if !safe_id(deck) {
            return Err("A deck id is letters, digits, '.', '_' and '-' only".to_string());
        }
        let found = files.resolve(&format!("ai/{}", guide_book::path(deck))).ok().filter(|f| !f.folder);
        let Some(found) = found else { return Ok(format!("Deck {deck} has no guide book.")) };
        let Some(book) = guide_book::read(files.text(&found.rel).as_deref()) else {
            return Ok(format!("Deck {deck}'s guide book cannot be read by this version: it is left as it is."));
        };
        let failed = |why| format!("The guide could not be read: {why:?}");
        // Ai's words, what it read among them: a book, and never the app's word.
        let of_it = |text: &str| untrusted::wrap(&format!("the guide of deck {deck}"), text);
        let outline = || guide_pages::outline(&book).map(|text| of_it(&text)).map_err(failed);
        let Some(chapter) = trimmed(input, "chapter") else {
            return Ok(format!("{}\n\nChanged {}.", outline()?, self.when(found.changed)));
        };
        let Some(c) = find(&book, chapter) else {
            return Ok(format!("No chapter {chapter}.\n\n{}", outline()?));
        };
        Ok(of_it(&guide_pages::text(c, tool_spec::int(input, "from").unwrap_or(0)).map_err(failed)?.text))
    }

    /// `lastDigest(now)`: when a digest was last read, before `now`; 0 for never.
    pub(super) fn last_digest(files: &Files, now: i64) -> i64 {
        let text = files.text(&format!("{}/{}", operator_log::FOLDER, operator_log::FILE)).unwrap_or_default();
        let calls = operator_log::read(&text);
        calls.iter().filter(|c| c.tool == names::DIGEST && c.ok && c.at < now).map(|c| c.at).max().unwrap_or(0)
    }

    #[allow(clippy::case_sensitive_file_extension_comparisons)] // As Kotlin reads the names.
    pub(super) fn traces(files: &Files, since: i64) -> Vec<RunTrace> {
        let mut all = files.inside(&format!("ai/{}", run_trace::FOLDER));
        all.retain(|f| !f.folder && f.name().ends_with(".jsonl") && f.changed >= since);
        all.iter().flat_map(|f| run_trace::read(&files.text(&f.rel).unwrap_or_default())).collect()
    }

    /// `CrashJournalWriter.entries(data)`, through [`Files`].
    pub(super) fn entries(files: &Files) -> Vec<CrashEntry> {
        let all =
            files.inside(crash_journal::FOLDER).into_iter().filter(|f| !f.folder && crash_journal::is_entry(f.name()));
        all.filter_map(|f| crash_journal::decode(&files.text(&f.rel)?)).collect()
    }

    pub(super) fn digest(&self, input: &Object) -> Result<String, String> {
        let files = self.files()?;
        let own = |name: &str| files.text(&format!("{}/{name}", operator_log::FOLDER));
        let now = self.desk.now();
        let last = Self::last_digest(&files, now);
        let from = match tool_spec::int(input, "hours") {
            Some(hours) => now - i64::from(hours.clamp(1, 168)) * HOUR_MS,
            None if last > 0 && now - last <= 168 * HOUR_MS => last,
            None => now - DAY_MS,
        };
        let calls =
            [BEFORE, operator_log::FILE].iter().flat_map(|name| operator_log::read(&own(name).unwrap_or_default()));
        let refusals = OperatorRefusal::read(&own(REFUSED).unwrap_or_default());
        let knocked =
            refusals.iter().filter(|r| (from..=now).contains(&r.minute)).fold(0i32, |n, r| n.wrapping_add(r.count));
        let crew = |r: CrewRun| DigestCrew {
            conversation: r.conversation,
            started: r.started,
            last: r.file.changed,
            snapshot: r.snapshot,
        };
        // The digest tells of those that began in its hours or were over in them.
        let counts = |log: &CrewLog| (from..=now).contains(&log.started) || log.file.changed >= from;
        let digest = DigestInput {
            from,
            to: now,
            crews: self.crews(&files, None, counts).into_iter().map(crew).collect(),
            calls: calls.collect(),
            inbox: self.desk.inbox().map(|inbox| inbox.everything(now)).unwrap_or_default(),
            decisions: decisions::read(&files, decision_log::KINDS),
            traces: Self::traces(&files, from - DAY_MS),
            crashes: crash_journal::crashes(Self::entries(&files)),
            readers: self.readers(|readers| (readers.clone(), false)),
            alive: own(ALIVE).and_then(|text| OperatorAlive::decode(&text)),
            knocks_refused: knocked,
            last_digest: last,
            measures: self.measures(false, Some(2), |input, me| paired_measures::latest(input, |at| me.day(at)))?,
            feedback: self.taps(),
            reviews: Self::reviews(&files),
        };
        Ok(operator_digest::of(&digest, |at| self.day(at)))
    }

    /// `measuresInput(decks, releases)`, reported by `say`.
    pub(super) fn measures(
        &self,
        decks: bool,
        releases: Option<usize>,
        say: impl FnOnce(&MeasuresInput, &Self) -> String,
    ) -> Result<String, String> {
        let files = self.files()?;
        let hours = RunHours::read(files.text(&format!("{}/{}", operator_log::FOLDER, run_hours::FILE)).as_deref());
        let mut firsts: Vec<i64> = hours.versions.iter().map(|v| v.first).collect();
        firsts.sort_unstable();
        let releases = releases.unwrap_or(paired_measures::RELEASES + 1);
        let since = firsts[firsts.len().saturating_sub(releases)..].first().copied();
        let input = MeasuresInput {
            hours,
            crashes: crash_journal::crashes(Self::entries(&files)),
            traces: since.map(|since| Self::traces(&files, since)).unwrap_or_default(),
            decks: if decks { self.desk.measure_decks() } else { Vec::new() },
        };
        Ok(say(&input, self))
    }

    /// `taps()`: the person's own, read and never written; none when the file cannot be read.
    pub(super) fn taps(&self) -> Option<Vec<Tap>> {
        let at = format!("ai/{}", feedback::FILE);
        let files = self.files().ok()?;
        match files.resolve(&at) {
            Ok(found) => Some(feedback::read(Some(&files.text(&found.rel)?))),
            Err(_) => Some(Vec::new()),
        }
    }

    pub(super) fn decisions(&self, input: &Object) -> Result<String, String> {
        let days = i64::from(tool_spec::int(input, "days").unwrap_or(30).clamp(1, 365));
        let kind = said(input, "kind").filter(|k| decision_log::KINDS.contains(k));
        let deck = trimmed(input, "deck");
        let now = self.desk.now();
        let mut all = match kind {
            Some(kind) => decisions::read(&self.files()?, &[kind]),
            None => decisions::read(&self.files()?, decision_log::KINDS),
        };
        all.retain(|d| now - d.at <= days * DAY_MS && deck.is_none_or(|deck| d.deck == deck));
        Ok(decision_log::lines(&all, now, |at| self.day(at)))
    }

    pub(super) fn crashes(&self, input: &Object) -> Answer {
        let files = self.files()?;
        let mut entries = Self::entries(&files);
        entries.sort_by_key(|e| std::cmp::Reverse(e.at));
        if let Some(asked) = said(input, "fingerprint") {
            let exact = entries.iter().find(|e| e.id == asked || e.fingerprint == asked);
            let begun = || entries.iter().find(|e| e.id.starts_with(asked) || e.fingerprint.starts_with(asked));
            let e = exact.or_else(begun).ok_or_else(|| {
                format!("No crash with the fingerprint {asked}: desk_crashes with no input lists them.")
            })?;
            let from = format!("the crash journal's entry {}", e.id);
            let its: Vec<&CrashEntry> = entries.iter().filter(|other| other.id == e.id).collect();
            let mut out = String::new();
            if its.len() > 1 {
                let often = pattern(&its).map(|said| format!(": {said}")).unwrap_or_default();
                let rows = crash_again::side_by_side(
                    &its,
                    |e, stamp| crash::began(e, stamp, self.desk.zone()),
                    |at| self.when(at),
                );
                out =
                    format!("Kept {} times{often}. The newest first, and the newest whole below:\n{rows}\n", its.len());
            }
            out += &self.crash(e);
            return Ok(untrusted::wrap(&from, &self.page(&out, input)).into());
        }
        if entries.is_empty() {
            return Ok("No crashes kept. (The journal is crashes/ in the data folder; it began with Phase K.1b.)"
                .to_string()
                .into());
        }
        Ok(self.page(&self.crash_list(&files, &entries), input).into())
    }

    pub(super) fn crash(&self, e: &CrashEntry) -> String {
        let mut out = format!(
            "Fingerprint {}: {}\nKind {} \u{b7} {} \u{b7} version {} \u{b7} {}\n",
            e.id,
            e.fingerprint,
            e.kind,
            self.when(e.at),
            e.version,
            e.system
        );
        let mut say = |before: &str, words: &str, after: &str| {
            if !kotlin::is_blank(words) {
                out.push_str(&format!("{before}{words}{after}"));
            }
        };
        // One time throughout, whichever the version that crashed wrote its log in.
        let stamps = Stamps::of_entry(e, self.desk.zone());
        say("The launch of ", &stamps.here(&e.session), "\n");
        say("Thread: ", &e.thread, "\n");
        say("", &format!("{}\n", e.headline), "");
        say("Page in view: ", &e.page, "\n");
        let ran: Vec<String> = e.running.iter().map(|r| format!("- {r}")).collect();
        say("What ran:\n", &ran.join("\n"), "\n");
        say("Native report: crashes/", &e.report, "\n");
        say("\nTrace:\n", &e.trace, "\n");
        say(&format!("\nThe log's last {} lines:\n", e.log.len()), &log::entry_here(e, self.desk.zone()), "\n");
        out
    }

    /// The journal a line a fingerprint, `entries` being the newest first.
    pub(super) fn crash_list(&self, files: &Files, entries: &[CrashEntry]) -> String {
        let notes = release_notes_book::decode(files.text(release_notes_book::PATH).as_deref());
        let mut groups: Vec<Vec<&CrashEntry>> = Vec::new();
        for e in entries {
            match groups.iter_mut().find(|g| g[0].id == e.id) {
                Some(group) => group.push(e),
                None => groups.push(vec![e]),
            }
        }
        // What the memory guard wrote is kept beside the crashes and is not counted as one.
        let guard = entries.iter().filter(|e| e.kind == crash_entry::GUARD).count();
        let mut out = format!("{} fingerprints, {} crashes kept", groups.len(), entries.len() - guard);
        if guard > 0 {
            out.push_str(&format!(" and {guard} memory-guard notes"));
        }
        out.push_str(&format!(" (newest {}); running {}; ", crash_journal::KEEP, self.desk.version()));
        out.push_str(&match notes.len() {
            0 => "no release notes read yet (the updater keeps them when it checks).\n\n".to_string(),
            n => format!("{n} releases' notes read.\n\n"),
        });
        for group in groups {
            let newest = group[0];
            let mut versions: Vec<(&str, usize)> = Vec::new();
            for e in &group {
                match versions.iter_mut().find(|(v, _)| *v == e.version) {
                    Some((_, n)) => *n += 1,
                    None => versions.push((&e.version, 1)),
                }
            }
            versions.sort_by(|a, b| AppVersion::parse(a.0).compare(&AppVersion::parse(b.0)));
            let seen: Vec<String> = group.iter().map(|e| e.version.clone()).collect();
            let status = crash_status::of(&newest.id, &newest.fingerprint, &seen, &notes);
            let per: Vec<String> = versions.iter().map(|(v, n)| format!("v{} \u{d7}{n}", named(v))).collect();
            out.push_str(&format!(
                "- {} \u{b7} {status} \u{b7} {}\n  {}\n  first {} \u{b7} last {} \u{b7} {}{}\n",
                named(&newest.id),
                named(&newest.kind),
                quote(&newest.fingerprint, NOTE),
                self.when(group[group.len() - 1].at),
                self.when(newest.at),
                per.join(", "),
                pattern(&group).map(|said| format!(" \u{b7} {said}")).unwrap_or_default()
            ));
        }
        out
    }

    pub(super) fn status(&self) -> Result<String, String> {
        let files = self.files()?;
        let mut out = self.desk.live().unwrap_or_else(|why| format!("The window: {why}\n"));
        out.push_str(&format!("\nThe last ten ends:\n{}", self.last_ends(&files, 10)));
        let running: Vec<String> = Self::holding(&files, "ai/swarm", "campaign.json")
            .iter()
            .filter_map(|(d, f)| {
                let c = campaign::read(files.text(&f.rel).as_deref())?;
                if Self::state_of(&files, &d.rel) != campaign::RUNNING {
                    return None;
                }
                let name = named(if kotlin::is_blank(&c.name) { &c.deck } else { &c.name });
                Some(format!("{} ({name})", named(d.name())))
            })
            .collect();
        let running = if running.is_empty() { "none".to_string() } else { running.join(", ") };
        out.push_str(&format!("\nCampaigns marked running: {running}\n"));
        out.push_str(&format!(
            "Operator: {}, this server since the app's own start; data {}\n",
            self.desk.version(),
            self.desk.data().describe()
        ));
        let alive = files.text(&format!("{}/{ALIVE}", operator_log::FOLDER));
        out.push_str(&match alive.and_then(|text| OperatorAlive::decode(&text)) {
            None => "alive.json: none this launch\n".to_string(),
            Some(a) => {
                let server = if a.server_at > 0 {
                    format!("open since {} on port {}", self.when(a.server_at), a.port)
                } else {
                    "not open yet".to_string()
                };
                format!("alive.json: {} running since {}; server {server}\n", named(&a.version), self.when(a.at))
            }
        });
        Ok(out)
    }
}

/// How often a crash came, of which `kept` are the entries: the memory guard's notes are none.
fn pattern(kept: &[&CrashEntry]) -> Option<String> {
    let times: Vec<i64> = kept.iter().filter(|e| e.kind != crash_entry::GUARD).map(|e| e.at).collect();
    crash_again::pattern(&times)
}

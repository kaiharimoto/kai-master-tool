//! `OperatorUnattended`: `desk_restart`, and `desk_update`, which says first what it would install and whether there is a way
//! back and installs only with `confirm: true`. Either waits for the work that runs, or is refused with it unless `force`.
//!
//! The way back is Kotlin's: the installer of the version that runs is kept, a script puts the new one in place once this one
//! has gone, and puts the kept one back when the new one does not say that it is alive (`operator/alive.json`). What that rests
//! on is what an installer was checked against: GitHub's own sum of it ([`crate::desk::Releases`]).

use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::tool_spec;
use neue_core::crash::crash_status::release_notes_book as notes;
use neue_core::edition::THIS;
use neue_core::json::Object;
use neue_core::kotlinx::Map;
use neue_core::operator::operator_log::OperatorAlive;
use neue_core::operator::{operator_inbox, unattended};
use neue_core::update::release_track::ReleaseAsset;
use neue_host::{Leaves, guard};

use super::{Operated, late};
use crate::center::{ALIVE, Center};
use crate::desk::{Desk, Install, kept_name};

/// `MAX_WAIT_MINUTES`.
const MOST_MINUTES: i32 = 30;
/// How often what runs is looked at again.
const LOOKS: Duration = Duration::from_secs(5);
/// How long the answer has to get out before the app closes (`QUIT_AFTER_MS`).
const ANSWERED: Duration = Duration::from_millis(1_500);
/// How long the app's own close has before the program is ended (`CLOSE_GRACE_MS`).
const GRACE: Duration = Duration::from_secs(15);

const UNDER_WAY: &str = "An update or a restart is already under way: its end is said in desk_wait.";

/// What a confirmed update puts in place of what.
struct Job {
    version: String,
    from: String,
    asset: ReleaseAsset,
    force: bool,
}

impl Center {
    /// `busy()`: what runs now that a restart would cut short.
    fn busy(&self) -> Result<Vec<String>, String> {
        self.window().does(|host| guard::blockers(&host.app)).map_err(late)
    }

    /// `settle(input)`: [`Center::busy`] waited for as long as `wait_minutes` says: what still runs then, or nothing.
    fn settle(&self, input: &Object) -> Result<Vec<String>, String> {
        if tool_spec::bool(input, "force") == Some(true) {
            return Ok(Vec::new());
        }
        let minutes = tool_spec::int(input, "wait_minutes").unwrap_or(0).clamp(0, MOST_MINUTES);
        let until = Instant::now() + Duration::from_secs(60 * u64::try_from(minutes).unwrap_or(0));
        let began = self.operating.closings.load(Ordering::SeqCst);
        loop {
            let now = self.busy()?;
            let left = until.saturating_duration_since(Instant::now());
            if now.is_empty() || left.is_zero() {
                return Ok(now);
            }
            thread::sleep(LOOKS.min(left));
            if self.operating.closings.load(Ordering::SeqCst) != began {
                return Err("Claude at your desk was turned off while it waited: nothing was done.".to_string());
            }
        }
    }

    /// Nothing closes the app over a deck of the person's that is nowhere but in its window (B1747): nobody may be there to be asked.
    fn loses_no_deck(&self) -> Result<(), String> {
        let kept = self.window().does(neue_host::Host::keeps_the_deck).map_err(late)?;
        let why = "The deck on the builder has changes that could be written nowhere, as on a full disk: closing now would lose them. Tell \
                   the person; nothing was closed.";
        if kept { Ok(()) } else { Err(why.to_string()) }
    }

    /// The app closed a moment from now, once this answer is out, through its own close, so that nothing owed is lost.
    fn leaves(&self, how: Leaves) {
        let Some(center) = self.shared() else { return };
        let closes = move || {
            thread::sleep(ANSWERED);
            let taken = center.window().does(move |host| host.leaves = Some(how));
            if how == Leaves::HandedOver {
                // A script waits for this program to go. What a window that hangs still owes cannot be kept by anybody.
                thread::sleep(GRACE);
                center.says("Claude at your desk: the app's own close did not end it; ending it");
                if let Some(launch) = &center.outside().launch {
                    launch.end();
                }
            } else if let Err(why) = taken {
                center.operating.under_way.store(false, Ordering::SeqCst);
                center.tell(operator_inbox::UPDATE, &format!("Not restarted: {}", late(why)), &[]);
            }
        };
        if let Err(why) = thread::Builder::new().name("closing".to_string()).spawn(closes) {
            self.operating.under_way.store(false, Ordering::SeqCst);
            self.says(&format!("Claude at your desk: the app could not be closed: {why}"));
        }
    }

    /// Whether nothing of the kind is under way, and from now on this is.
    fn begins(&self) -> bool {
        !self.operating.under_way.swap(true, Ordering::SeqCst)
    }

    pub(super) fn restart(&self, input: &Object) -> Operated {
        if !self.begins() {
            return Err(UNDER_WAY.to_string());
        }
        let settled = self
            .settle(input)
            .and_then(|busy| if busy.is_empty() { Ok(()) } else { Err(unattended::busy_words(&busy)) })
            .and_then(|()| self.loses_no_deck());
        if let Err(why) = settled {
            self.operating.under_way.store(false, Ordering::SeqCst);
            return Err(format!("Not restarted. {why}"));
        }
        self.says("Claude at your desk restarts the app");
        self.leaves(Leaves::Again);
        Ok("Restarting: this build closes now and opens again. Claude at your desk comes back with it.".to_string())
    }

    /// How the last update ended, told once (`tellLaunch`).
    pub(crate) fn tells_update(&self, told: &[String]) {
        let Some(last) = unattended::last(self.read_file(unattended::LOG).as_deref()) else { return };
        let key = format!("update:{}:{}", last.word, last.version);
        if !told.contains(&key) {
            self.tell(operator_inbox::UPDATE, &last.line, &[key]);
        }
    }

    /// How the last update ended, by its log.
    fn last_update(&self) -> String {
        let last = unattended::last(self.read_file(unattended::LOG).as_deref());
        last.map_or("No update by Claude yet.".to_string(), |last| format!("Last update: {}", last.line))
    }

    pub(super) fn update(&self, input: &Object) -> Operated {
        let yes = |key: &str| tool_spec::bool(input, key) == Some(true);
        let (current, last) = (Desk::version(self).to_string(), self.last_update());
        let Some((releases, launch)) = self.outside().releases.as_ref().zip(self.outside().launch.as_ref()) else {
            return Err(format!("This app has no releases to ask after. {last}"));
        };
        let newer = releases.newer().map_err(|why| format!("Could not ask GitHub: {why}. {last}"))?;
        let Some((update, fresh)) = newer else {
            let ours = THIS.track().prefix;
            return Ok(format!("Up to date: {current} is the newest {ours} release for this computer. {last}"));
        };
        let version = update.version_name;
        let Some(asset) = update.installer else {
            return Err(format!("{version} is out, but has no installer for this computer. {last}"));
        };
        let read = notes::merge(&self.release_notes(), &fresh);
        self.keep_release_notes(&read);
        let kept = kept_name(&current, launch.extension());
        let way = if self.outside().root.list(unattended::UPDATES).unwrap_or_default().contains(&kept) {
            format!("Way back: the installer of {current} kept in updates/{kept}.")
        } else {
            format!(
                "Way back: the installer of {current} is not kept yet; it is fetched from its release first, and the update \
                 stops if it cannot be."
            )
        };
        let what = format!(
            "Would install {version} ({}, {} MB) over {current}. Its first start has {} s to say it is alive, or {current} is \
             put back; three crashes within an hour of it put {current} back too. {way}",
            asset.name,
            asset.size_bytes / 1_000_000,
            unattended::ALIVE_SECONDS
        );
        // The way back puts the build back and never the database, which only ever goes up.
        let schema = unattended::schema_changes(&Map(read), &current, &version);
        let schema_words = if schema.is_empty() {
            String::new()
        } else {
            let said = |(v, line): &(String, String)| format!("{v}: {}", line.trim_start_matches(['-', '*', ' ']));
            let changes = schema.iter().map(said).collect::<Vec<_>>().join("; ");
            format!(
                "\nThe database changes on the way ({changes}). Going back keeps the newer database, which {current} may not \
                 read: the backup the new build takes at its first start is the way back for your data. Installing needs \
                 force: true."
            )
        };
        if let Err(why) = launch.can_install() {
            let said =
                format!("{what}{schema_words}\nThis run cannot install over itself: {why} Install it by hand. {last}");
            return if yes("confirm") { Err(said) } else { Ok(said) };
        }
        if !yes("confirm") {
            let busy = self.busy()?;
            let busy = if busy.is_empty() {
                "Nothing is running that it would cut.".to_string()
            } else {
                unattended::busy_words(&busy)
            };
            return Ok(format!(
                "{what}{schema_words}\nNothing is installed until desk_update is called again with confirm: true. {busy} {last}"
            ));
        }
        if !schema.is_empty() && !yes("force") {
            return Err(format!("Not installed.{schema_words}"));
        }
        if !self.begins() {
            return Err(UNDER_WAY.to_string());
        }
        // Off the call: waiting for the work and downloading take longer than the tunnel holds one.
        let job = Job { version: version.clone(), from: current.clone(), asset, force: yes("force") };
        let (center, input) = (self.shared().ok_or("The app is closing.")?, input.clone());
        let runs = move || {
            let about = [format!("update:job:{}", job.version)];
            let words = center.install(&input, &job).unwrap_or_else(|why| {
                center.operating.under_way.store(false, Ordering::SeqCst);
                format!("Not installed: {why}")
            });
            center.tell(operator_inbox::UPDATE, &words, &about);
        };
        if let Err(why) = thread::Builder::new().name("Claude's update".to_string()).spawn(runs) {
            self.operating.under_way.store(false, Ordering::SeqCst);
            return Err(format!("Not installed: {why}"));
        }
        Ok(format!(
            "Started installing {version} over {current} as a job: it waits for running work (wait_minutes), downloads, checks \
             again that nothing new runs, then installs. Its end \u{2014} installing, or why not \u{2014} comes in desk_wait; when \
             the new build answers, desk_status says how the update ended."
        ))
    }

    /// The confirmed update's work: the way back kept, the new one fetched, what runs looked at again, and then installed.
    fn install(&self, input: &Object, job: &Job) -> Operated {
        let Job { version, from, asset, force } = job;
        let waited = self.settle(input)?;
        if !waited.is_empty() {
            return Err(unattended::busy_words(&waited));
        }
        let (releases, launch) =
            self.outside().releases.as_ref().zip(self.outside().launch.as_ref()).ok_or("nothing here installs it.")?;
        let began = self.operating.closings.load(Ordering::SeqCst);
        let names = |v: &str| kept_name(v, launch.extension());
        let (kept, fresh) = (names(from), names(version));
        let mine = releases
            .installer_of(from)
            .map_err(|why| format!("the installer of {from} could not be found to keep ({why})."))?
            .ok_or_else(|| {
                format!(
                    "GitHub has no installer of {from} for this computer to keep as the way back, so this cannot be done from \
                     here. Ask the person to update it themselves: Settings \u{203a} App & support \u{203a} Updates & setup, \
                     Check now.",
                )
            })?;
        releases
            .keep(&mine, &kept, None)
            .map_err(|why| format!("the installer of {from} could not be kept ({why})."))?;
        releases
            .keep(asset, &fresh, Some(&kept))
            .map_err(|why| format!("{} could not be downloaded ({why}).", asset.name))?;
        if self.operating.closings.load(Ordering::SeqCst) != began {
            return Err("Claude at your desk was turned off while it downloaded.".to_string());
        }
        // Work begun while it downloaded is never cut unasked.
        let busy = if *force { Vec::new() } else { self.busy()? };
        if !busy.is_empty() {
            return Err(format!("work began while it downloaded. {}", unattended::busy_words(&busy)));
        }
        // Before the script is begun: from then on the app goes, whatever it still owes.
        self.loses_no_deck()?;
        self.says(&format!("Claude at your desk installs {version} over {from}"));
        // The operator served before the update, so the new build must open it too, or it is put back.
        let alive = self.read_file(ALIVE).and_then(|text| OperatorAlive::decode(&text));
        let server = unattended::needs_server(Desk::prefs(self).on, alive.as_ref());
        launch.install(&Install { installer: &fresh, kept: &kept, version, from, server })?;
        self.leaves(Leaves::HandedOver);
        Ok(format!(
            "Installing {version}: this build closes now. The new one has {} s to say it is alive{}, else {from} is put back. \
             Read desk_status or operator/update.log when it answers again.",
            unattended::alive_seconds(server),
            if server { " and open this server" } else { "" }
        ))
    }

    /// The notes of the releases read so far.
    fn release_notes(&self) -> Vec<(String, String)> {
        let kept = self.outside().root.read(notes::PATH).ok().and_then(|bytes| String::from_utf8(bytes).ok());
        notes::decode(kept.as_deref())
    }

    /// Kept, where `desk_crashes` reads which release mended a crash.
    fn keep_release_notes(&self, read: &[(String, String)]) {
        let root = &self.outside().root;
        let wrote =
            root.create_dir(unattended::UPDATES).and_then(|()| root.write(notes::PATH, notes::encode(read).as_bytes()));
        if let Err(why) = wrote {
            self.says(&format!("Claude at your desk: the releases' notes could not be kept ({why})"));
        }
    }
}

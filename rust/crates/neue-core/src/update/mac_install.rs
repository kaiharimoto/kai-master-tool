//! `core/update/MacInstall.kt`: Neue installing its own update on a Mac: the script that waits for this process to end, puts
//! the new bundle where the old one stood and opens it, and with a [`Check`] puts the old one back when the new build never
//! says it is alive. Text alone: nothing here is run.
//!
//! **Not as Kotlin writes it** (`docs/rust/BUGS.md`, B806): the new bundle is on the disk (`sync`) before it has the app's name, and
//! that name is before the old one is thrown away, so a power cut never leaves an app of empty files as the only one. Between the two
//! `mv`s there is still a moment with none under the name; both lie beside it then. The lane takes our word out
//! ([`as_kotlin_writes`]).
//!
//! Parity lane: `operator-scripts`.

use crate::kotlin;

/// `bundleOf(command)`: the `.app` a launcher's path is inside; none for anything else, a development run among it.
#[must_use]
pub fn bundle_of(command: &str) -> Option<&str> {
    let at = command.find(".app/Contents/").filter(|at| *at > 0)?;
    command.get(..at + ".app".len())
}

/// `quote(value)`: one `sh` word, whatever it holds.
#[must_use]
pub fn quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

/// `HOLD`: the word a script writes in the quit file while it runs, so nothing is started in the middle of it.
pub const HOLD: &str = "update";

/// `holdSh(quit)`: the lines that hold the keeper off, let go on every way out. The person's own quit is never written over nor
/// taken away.
#[must_use]
pub fn hold_sh(quit: &str) -> String {
    format!(
        "QUIT={}\n{REHOLD}\ntrap '[ \"$(head -n 1 \"$QUIT\" 2>/dev/null)\" = {HOLD} ] && rm -f \"$QUIT\"' EXIT\n",
        quote(quit)
    )
}

/// `REHOLD`: the hold written again, unless the person's own quit is there.
pub const REHOLD: &str = "[ -e \"$QUIT\" ] || printf '%s\\n' update >\"$QUIT\"";

/// `waitingLine(version, from)`: an update script's first word in the report, before it waits. No outcome's word.
#[must_use]
pub fn waiting_line(version: &str, from: &str) -> String {
    format!("waiting for {from} to close, then {version} goes in")
}

/// `Check`: what the new build has to say, how soon, and what goes back when it does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// The file it says it in.
    pub alive: String,
    /// The version it must name.
    pub version: String,
    /// The version it replaced.
    pub from: String,
    /// Where each outcome is a line.
    pub report: String,
    /// How long it has.
    pub seconds: i32,
    /// Whether its server must say it opened too.
    pub server: bool,
}

fn late(c: &Check) -> String {
    let what = if c.server { "its server did not open" } else { "it did not say it was alive" };
    format!("{what} within {} s", c.seconds)
}

/// The hold's lines under the script's margin.
fn held(quit: Option<&str>) -> String {
    let Some(quit) = quit else { return String::new() };
    let hold = hold_sh(quit);
    format!("|{}\n", kotlin::lines(hold.trim_end_matches('\n')).join("\n|"))
}

/// `script(dmg, bundle, pid, log, check, quit)`.
#[must_use]
pub fn script(dmg: &str, bundle: &str, pid: i64, log: &str, check: Option<&Check>, quit: Option<&str>) -> String {
    let Some(check) = check else { return plain(dmg, bundle, pid, log, quit) };
    let (dmg, bundle, log, hold) = (quote(dmg), quote(bundle), quote(log), held(quit));
    let Check { version, from, seconds, .. } = check;
    let late = late(check);
    let rehold = if quit.is_some() { format!("|{REHOLD}\n") } else { String::new() };
    let named = quote(&format!("\"{version}\""));
    let served = if check.server {
        format!(" && grep -q {} \"$ALIVE\" 2>/dev/null", quote("\"serverAt\":[1-9]"))
    } else {
        String::new()
    };
    let waiting = quote(&waiting_line(version, from));
    let installing = quote(&format!("installing {version} over {from}"));
    let stays = quote(&format!("failed {version}: the new bundle could not be put in place, so {from} stays"));
    let said = quote(&format!("alive {version}"));
    let back = quote(&format!("rolled back {version} to {from}: {late}"));
    let lost = quote(&format!("failed {version}: {late}, and {from} could not be put back"));
    let (alive, report) = (quote(&check.alive), quote(&check.report));
    kotlin::trim_margin(&format!(
        r#"
|#!/bin/sh
|# Neue Master Tool's update, written by the build that is quitting, with a way back.
|DMG={dmg}
|APP={bundle}
|PID={pid}
|ALIVE={alive}
|REPORT={report}
|exec >>{log} 2>&1
{hold}|say() {{ echo "$(date '+%Y-%m-%d %H:%M:%S') $1" >>"$REPORT"; }}
|say {waiting}
|while kill -0 "$PID" 2>/dev/null; do sleep 0.2; done
|say {installing}
|SWAPPED=
|MNT="$(mktemp -d /tmp/neue-update.XXXXXX)"
|if hdiutil attach -nobrowse -noautoopen -readonly -mountpoint "$MNT" "$DMG"; then
|  NEW="$(find "$MNT" -maxdepth 1 -name '*.app' | head -n 1)"
|  rm -rf "$APP.new"
|  if [ -n "$NEW" ] && ditto "$NEW" "$APP.new"; then
|    sync
|    rm -rf "$APP.old"
|    if mv "$APP" "$APP.old"; then
|      if mv "$APP.new" "$APP"; then SWAPPED=1; else mv "$APP.old" "$APP"; fi
|      sync
|    fi
|    xattr -dr com.apple.quarantine "$APP" 2>/dev/null
|  fi
|  rm -rf "$APP.new"
|  hdiutil detach "$MNT" -quiet
|fi
|rmdir "$MNT" 2>/dev/null
|if [ -z "$SWAPPED" ]; then
|  say {stays}
|  open "$APP"
|  exit 0
|fi
|rm -f "$ALIVE"
|open "$APP"
|i=0
|while [ $i -lt {seconds} ]; do
|  sleep 5; i=$((i + 5))
|  if grep -q {named} "$ALIVE" 2>/dev/null{served}; then
|    rm -rf "$APP.old"
|    say {said}
|    exit 0
|  fi
|done
{rehold}|pkill -f "$APP/Contents/MacOS/" 2>/dev/null
|sleep 2
|rm -rf "$APP.failed"
|if mv "$APP" "$APP.failed" && mv "$APP.old" "$APP"; then
|  sync
|  rm -rf "$APP.failed"
|  say {back}
|else
|  say {lost}
|fi
|open "$APP"
|"#
    ))
}

/// A script of [`script`]'s without the waiting that is ours alone, for the lane.
#[must_use]
pub fn as_kotlin_writes(script: &str) -> String {
    let kept: Vec<&str> = script.split('\n').filter(|line| kotlin::trim(line) != "sync").collect();
    kept.join("\n").replace("then sync; ", "then ")
}

/// The script with no way back.
fn plain(dmg: &str, bundle: &str, pid: i64, log: &str, quit: Option<&str>) -> String {
    let (dmg, bundle, log, hold) = (quote(dmg), quote(bundle), quote(log), held(quit));
    kotlin::trim_margin(&format!(
        r#"
|#!/bin/sh
|# Neue Master Tool's update, written by the build that is quitting.
|DMG={dmg}
|APP={bundle}
|PID={pid}
|exec >>{log} 2>&1
{hold}|while kill -0 "$PID" 2>/dev/null; do sleep 0.2; done
|MNT="$(mktemp -d /tmp/neue-update.XXXXXX)"
|if hdiutil attach -nobrowse -noautoopen -readonly -mountpoint "$MNT" "$DMG"; then
|  NEW="$(find "$MNT" -maxdepth 1 -name '*.app' | head -n 1)"
|  rm -rf "$APP.new"
|  if [ -n "$NEW" ] && ditto "$NEW" "$APP.new"; then
|    sync
|    rm -rf "$APP.old"
|    if mv "$APP" "$APP.old"; then
|      if mv "$APP.new" "$APP"; then sync; rm -rf "$APP.old"; else mv "$APP.old" "$APP"; fi
|    fi
|    xattr -dr com.apple.quarantine "$APP" 2>/dev/null
|  fi
|  rm -rf "$APP.new"
|  hdiutil detach "$MNT" -quiet
|fi
|rmdir "$MNT" 2>/dev/null
|open "$APP"
|"#
    ))
}

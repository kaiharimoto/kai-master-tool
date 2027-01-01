//! What may wake the window or a thread of the app, file by file and with why (`AmbientLoopLawTest`, `FrameLoopExitLawTest`,
//! `docs/PERFORMANCE.md` §1).
//!
//! Kotlin's app drew 33 frames a second all night because any part of it may loop on the frame clock, so its law reads every
//! loop. Here a page has two ways to ask for a tick and no other: `ambient`, which the shell passes on only while somebody is
//! there, and `wakes`, for what the person asked for and which ends by itself. So a new `wakes`, a thread that sleeps and looks
//! again, or an event loop that never waits is refused until it is named here with what ends it. That no page there is asks for
//! anything at rest is `neue-host/tests/rest.rs`'s.

use std::fs;
use std::path::{Path, PathBuf};

#[path = "../../../shipped.rs"]
mod sources_own;

/// The files that say when a tick is next wanted, and what ends it.
const WAKES: &[(&str, &str)] = &[
    ("neue-ai/src/talks.rs", "never: it is handed the window's waker, for a conversation that could not be saved"),
    ("neue-host/src/background.rs", "never: it is handed the window's waker, for work that breaks down behind it"),
    (
        "neue-pages/src/ai/face.rs",
        "the assistant's faces that are laid out, each its next step while somebody is there; then once, to fall asleep, and \
         until each has settled; and a hand on the face at the box, until it is answered",
    ),
    ("neue-pages/src/ai/hands.rs", "the demo the person started, to its last scene, while the panel is open"),
    (
        "neue-pages/src/ai/joined.rs",
        "once, as a question that took another's place may be answered; and a minute at a time while a model that is waited for says nothing",
    ),
    ("neue-pages/src/ai/seminar/bar.rs", "the seconds of a seminar the person records, until it is stopped or paused"),
    ("neue-pages/src/chessy/crew.rs", "a copy that comes, blinks and goes, and her face only while somebody is there"),
    (
        "neue-pages/src/chessy/petting.rs",
        "her room while somebody is there; else a line half typed, what flies or a press",
    ),
    ("neue-pages/src/chessy/stage.rs", "her copies', her room's and the takeover's, none of them hidden"),
    (
        "neue-pages/src/chessy/takeover.rs",
        "a film the person started, to its end; then her face while somebody is there",
    ),
    ("neue-pages/src/desk.rs", "a press until it is a hold"),
    ("neue-pages/src/drafting.rs", "a group's colours, for a moment after the pointer left them"),
    ("neue-pages/src/fingers.rs", "a finger's press until it is a hold, a phone's tap until it opens its card"),
    ("neue-pages/src/lean.rs", "a card leaning or carried, until it is still"),
    ("neue-pages/src/lounge/guest.rs", "a friend's table, and a deck they changed until it is checked"),
    ("neue-pages/src/pages/builder.rs", "the desk's"),
    ("neue-pages/src/pages/duel/mod.rs", "cards gliding, dice in the air, a moment said, a press until it is a hold"),
    ("neue-pages/src/pages/prep/drills.rs", "the seconds of a drill the person started"),
    ("neue-pages/src/pages/prep/mod.rs", "the drill's"),
    ("neue-pages/src/pages/present/canvas.rs", "a finger held on the slide until its menu opens"),
    ("neue-pages/src/pages/present/editor.rs", "the canvas's"),
    (
        "neue-pages/src/pages/present/export.rs",
        "a frame waiting for its pictures, until they are there or it gives them up",
    ),
    ("neue-pages/src/pages/present/mod.rs", "the show's, the editor's, an export's and what is to be kept"),
    (
        "neue-pages/src/pages/present/show.rs",
        "a slide on its way in, the seconds of a clock on show, and the pointer until it hides",
    ),
    (
        "neue-pages/src/pages/settings/mod.rs",
        "the seconds a code to pair a phone by has left, until it is over or put away",
    ),
    ("neue-pages/src/pages/world/mod.rs", "its clock as a minute begins, a run's seconds while it goes on, the desk's"),
    ("neue-pages/src/present/holder.rs", "an edit to be written, until it is"),
    ("neue-pages/src/present/takes.rs", "the seconds of the take the person records, until it is stopped or paused"),
    (
        "neue-pages/src/reader/page.rs",
        "a glide to a passage, and the pointer at rest on a link until its preview opens",
    ),
    ("neue-pages/src/shell/dialog.rs", "none, unless the dialog says"),
    ("neue-pages/src/shell/mod.rs", "the page's and a note's, and what moves by itself only while somebody is there"),
    ("neue-pages/src/shell/page.rs", "none, unless the page says"),
    ("neue-pages/src/showcase.rs", "a card shown alone coming in, until it is all the way in"),
    ("neue-pages/src/world/apps.rs", "an app's state to keep, a press that waits, and once for an app that is slow"),
    (
        "neue-pages/src/world/desk.rs",
        "a desk to keep, a toast to put away, a window that waits for Ai, Ai's walk to its end",
    ),
    (
        "neue-pages/src/zen.rs",
        "a phase coming or going, the clock to the next one, and the deck afloat while somebody is there",
    ),
];

/// The files with a thread that waits by the clock, how many waits each holds, and why it draws nothing and ends.
const SLEEPS: &[(&str, usize, &str)] = &[
    ("neue-ai/src/awake.rs", 1, "a second at a time while Ai's own sleep goes on, until its limit is over or it is"),
    (
        "neue-ai/src/crews/carry_on.rs",
        2,
        "a moment before a swarm's root is cued, and again while it makes a summary or answers Claude; and a night's swarm \
         waiting for its provider, until its time is up or it is stopped",
    ),
    (
        "neue-ai/src/crews/clearing.rs",
        2,
        "ten minutes after a start, then an hour between two looks at the crews ended long ago, while the crews are there",
    ),
    (
        "neue-ai/src/crews/hosted.rs",
        1,
        "to when the engine says something is due, fifteen seconds at the most, and it ends when nothing is",
    ),
    ("neue-ai/src/crews/keeper.rs", 1, "for the crews' files as the app closes, a few seconds at most"),
    (
        "neue-ai/src/crews/schedule_runs.rs",
        2,
        "between two looks at the schedules, for as long as one is on this device; and at a run that stands as the app closed under it, until it goes on or a day has gone",
    ),
    ("neue-ai/src/crews/tray.rs", 1, "for the person's answer, no longer than its time, or until it is stopped"),
    (
        "neue-ai/src/last_words.rs",
        1,
        "for a stopped app's last lines before the next run of its conversation, two seconds at most",
    ),
    (
        "neue-ai/src/nights.rs",
        2,
        "ten minutes between two looks at whether a morning came, or until a run ends, and then a few seconds for what it wrote last",
    ),
    (
        "neue-ai/src/programs/mod.rs",
        4,
        "for what a command-line app says, until it ends or its time is up; stopped, two seconds at most",
    ),
    ("neue-ai/src/programs/tree.rs", 2, "once, for an app's last line after its end"),
    ("neue-ai/src/swarm/campaigns.rs", 1, "for a deleted deck's campaign to end, a few seconds at most"),
    ("neue-ai/src/swarm/mod.rs", 1, "for its turn, until whoever has it is done or it is stopped itself"),
    ("neue-ai/src/talks.rs", 1, "for the conversations' files as the app closes, a few seconds at most"),
    ("neue-android/src/fetch.rs", 1, "between two requests, no faster than the site allows"),
    ("neue-android/src/stops.rs", 1, "the app's thread has kept what it keeps out of sight, or five seconds went by"),
    (
        "neue-app/src/last_resort.rs",
        2,
        "once, for the window to be put away and for Windows to end the process, as the app ends",
    ),
    (
        "neue-app/src/lounge/pictures.rs",
        1,
        "a friend's page behind another's: the maker of the pictures is asked for one at a time, and three seconds is the most one waits",
    ),
    ("neue-app/src/pictures.rs", 1, "between two requests, no faster than the site allows"),
    (
        "neue-app/src/second.rs",
        4,
        "a start of the app beside an open one: for its window to come up, and for its folder to be let go, seconds at most",
    ),
    (
        "neue-app/src/waiting.rs",
        2,
        "once, for the first copy to be done before a window is made for it; and before the library another program has is asked for again, until it lets go or the window is closed",
    ),
    (
        "neue-core/src/duel/mapper/map_work.rs",
        1,
        "for the engine's workers' next answer, looking between whether the run was stopped, until all of it is mapped",
    ),
    (
        "neue-devices/src/sound.rs",
        6,
        "for a device, while it is listened to or played on by whoever opened it; and for another in its place once it has gone, \
         until there is one, the time for it is up or the sound is stopped",
    ),
    ("neue-devices/src/whisper.rs", 1, "for the clip before this one to be written out, while this one is wanted"),
    ("neue-host/src/awake.rs", 1, "once, for the system to say it holds the request"),
    ("neue-host/src/crash.rs", 1, "once, for what was on show as the app crashed"),
    (
        "neue-host/src/crash_copy.rs",
        1,
        "once, for the copy of a deck nobody saved as the app breaks, two seconds at most",
    ),
    ("neue-host/src/health.rs", 1, "a line a minute in the log, for as long as the app runs"),
    ("neue-host/src/kept.rs", 1, "between two pictures for a guide's page, no faster than the site allows"),
    (
        "neue-host/src/last.rs",
        2,
        "for the close to get on, ten looks a second from its start until the process is over",
    ),
    ("neue-host/src/session_end.rs", 1, "once, for Windows to answer how its session ended, or five seconds"),
    (
        "neue-host/src/share.rs",
        2,
        "twenty seconds between two questions to the server of a data folder on a share, five while it is away, and until the window goes; \
         a folder on the computer's own disk has no such thread; and once at the close, two seconds at the most, for the folder to say so",
    ),
    (
        "neue-net/src/browser/mod.rs",
        2,
        "for what was asked of the study's browser, no longer than its time, and for it to close",
    ),
    ("neue-net/src/door.rs", 1, "a moment, after a connection the system would not hand over"),
    ("neue-net/src/live.rs", 1, "between a request that failed and its next try, until it is stopped"),
    ("neue-net/src/lounge_door.rs", 1, "a moment, after a connection the system would not hand over"),
    ("neue-net/src/phone_link.rs", 1, "for the desk's answer, no longer than its time"),
    ("neue-net/src/remote_server.rs", 1, "a moment, after a connection the system would not hand over"),
    ("neue-net/src/second_start.rs", 1, "a moment, after a connection the system would not hand over"),
    ("neue-net/src/sign_in.rs", 1, "for the browser to come back, until it does, is let go of or five minutes are up"),
    ("neue-net/src/table.rs", 1, "once, for a duel's last words to go out before the socket closes"),
    ("neue-net/src/tunnel.rs", 1, "for the tunnel the person started to end, until it does"),
    ("neue-net/src/ws.rs", 2, "for a friend's next word, a ping between, and once for the last words to go out"),
    (
        "neue-operator/src/center.rs",
        4,
        "once before a port or the tunnel is tried again, once an hour for a missed check-in, every half hour while the door \
         is on for a tunnel nobody came through, and a second for the answer \
         of the call that turned it off to get out",
    ),
    (
        "neue-operator/src/inbox.rs",
        1,
        "for a message, at most as long as whoever reads it said, or until the server stops",
    ),
    (
        "neue-operator/src/operate/versions.rs",
        3,
        "a moment before the app closes and fifteen seconds after, and every five while an update or a restart waits for work",
    ),
    ("neue-operator/src/server.rs", 1, "five moments at most, for this app's own last server to let go of the port"),
    (
        "neue-operator/src/window.rs",
        3,
        "for the window's answer, a minute and a half at most, or as long as a look is worth",
    ),
    (
        "neue-pages/src/ai/crews/hears.rs",
        1,
        "as the app closes, for what was pressed of a crew, two seconds at the most",
    ),
    ("neue-pages/src/ai/directory.rs", 1, "for the typing to pause, once"),
    (
        "neue-pages/src/ai/nights.rs",
        2,
        "for the person to be done at the app, four looks a second, and for another program to be done with the computer, one \
         each five seconds, while a deck's night is under way and until it is stopped",
    ),
    (
        "neue-pages/src/art_library.rs",
        3,
        "between two requests, no faster than the site allows; for a network that is away; and between two tellings of what \
         came, while anything comes and somebody is there",
    ),
    (
        "neue-pages/src/art_library/looks.rs",
        1,
        "for the next picture to be asked for again, no faster than the site allows, while any is due; else for a day, or a press",
    ),
    ("neue-pages/src/banlists.rs", 3, "between two requests, no faster than the site allows"),
    ("neue-pages/src/field.rs", 1, "between two requests, no faster than the site allows"),
    ("neue-pages/src/finder.rs", 1, "for the typing to pause, until it does or the search is stopped"),
    (
        "neue-pages/src/lounge/center.rs",
        2,
        "for the first cards, and for each tick of the rooms' clock while the Lounge is open",
    ),
    (
        "neue-pages/src/lounge/speaker.rs",
        1,
        "for the window's answer to a tool Ai calls at a room's table, until it comes or its cue is over",
    ),
    (
        "neue-pages/src/pages/duel/matches.rs",
        2,
        "for a player's time to run out, until the match is over; and between two moves or two tries, until Stop",
    ),
    ("neue-pages/src/pages/duel/net.rs", 1, "once, for a guest to say who it is"),
    (
        "neue-pages/src/pages/duel/saves.rs",
        1,
        "for the duel's last move to be in its file as the app closes, five seconds at the longest",
    ),
    ("neue-pages/src/pages/duel/search_seat.rs", 2, "for the app's own player's answer, until it comes or is stopped"),
    (
        "neue-pages/src/pages/duel/store.rs",
        1,
        "a moment, for whoever holds a file that is about to be written over, three tries at most",
    ),
    ("neue-pages/src/present/render.rs", 1, "for a video's pictures, until they are there or it is stopped"),
    (
        "neue-pages/src/present/takes.rs",
        2,
        "for a microphone to open, three seconds at most; and a picture of a render, until it is let go of",
    ),
    (
        "neue-pages/src/seminars/listen.rs",
        1,
        "for the microphone's own listener to be done, or the seminar's to be stopped",
    ),
    ("neue-pages/src/seminars/mod.rs", 1, "for a recording to be put down as the app closes, a moment at most"),
    (
        "neue-pages/src/seminars/record.rs",
        1,
        "between two savings of a recording the person began, until it is stopped",
    ),
    (
        "neue-pages/src/shot.rs",
        2,
        "for the sets a picture is drawn with, no longer than they are waited for; and once, for its cards' own pictures",
    ),
    (
        "neue-pages/src/study/halt.rs",
        1,
        "for a study's next page, at a person's pace, until it is due or the study is stopped",
    ),
    ("neue-pages/src/sync/centre.rs", 1, "for a running sync's next question, eight thousandths of a second at most"),
    (
        "neue-pages/src/sync/stores.rs",
        2,
        "for another program to let go of a file or a folder the sync goes by, a few tries at most",
    ),
    ("neue-pages/src/tools/duel.rs", 1, "once a move of a line Ai plays out, so that it is watched"),
    ("neue-pages/src/tools/present.rs", 1, "for the pictures of a slide Ai looks at, twenty seconds at most"),
    ("neue-pages/src/work.rs", 1, "for something done beside the window, the moment it is worth waiting for"),
    ("neue-pages/src/world/known.rs", 1, "for the typing to pause, until it does or the asking is stopped"),
    ("neue-prior/src/desk.rs", 1, "for a Python to say its version, until it does or its time is up"),
    ("neue-prior/src/process.rs", 4, "for the trainer the person started, until it ends, is stopped or its time is up"),
    (
        "neue-profile/src/lib.rs",
        5,
        "for whoever holds a file to let it go as it is replaced: three times at most, for what cost hours or money thirty, a \
         second apart, and for the long work of a start or an update ten seconds in all; and for Windows to name the file that is there now, ten times at most, two thousandths of a second apart",
    ),
    ("neue-profile/src/lock.rs", 1, "for the app before this one to let its folder go, a few seconds at most"),
    ("neue-runs/src/awake.rs", 1, "five seconds, while a swarm works on a computer the person had kept awake for it"),
    (
        "neue-runs/src/crews.rs",
        1,
        "a second, where a conversation does not read, to put a scheduled run's report in once more: five times at most",
    ),
    ("neue-script/src/python.rs", 5, "for a Python the person allowed, until it ends, is stopped or its time is up"),
    ("neue-script/src/run.rs", 1, "for a script, until it ends, is stopped or its time is up"),
    ("neue-sound/src/aloud.rs", 2, "for what is read aloud to end, or to be hushed"),
    ("neue-sound/src/recognised.rs", 1, "for what a phone hears, while somebody speaks to it"),
    ("neue-sound/src/source.rs", 1, "for a microphone's next piece, while it is listened to"),
    ("neue-sound/src/waits.rs", 1, "for a microphone to be shut, no longer than whoever waits said"),
    (
        "neue-store/src/adopt.rs",
        1,
        "at a first start, for Linux to write the copy to the disk, until it did, for half of 45 seconds or until it is stopped",
    ),
    ("neue-store/src/share.rs", 1, "a minute at a start, for another computer that left the folder on a share open"),
    (
        "neue-store/src/shelf.rs",
        3,
        "for the library's thread or whoever holds its file, no longer than whoever waits said",
    ),
    (
        "neue-store/src/start.rs",
        1,
        "for whoever holds the app's own word of who was here last to let it go, five times at most, a twenty-fifth of a second apart",
    ),
    (
        "neue-takes/src/listen.rs",
        1,
        "for the next of a video's sound, looking whether the study still wants it, until FFmpeg is held to have stopped",
    ),
    ("neue-takes/src/microphone.rs", 1, "silence at the clock's pace, while a take has no microphone"),
    ("neue-takes/src/phone.rs", 3, "for Java, and for its encoder, while a take or its video wants them"),
    (
        "neue-takes/src/program.rs",
        4,
        "for a camera's next picture and its time, and for FFmpeg to end, while either is wanted",
    ),
    ("neue-takes/src/video.rs", 3, "for FFmpeg to read or to take a picture, while a video is made"),
];

/// The words of a wait by the clock, however they are brought in.
const WAITS: &[&str] = &[
    "sleep(",
    // Handed on, for what it is given to to call.
    "thread::sleep)",
    "thread::sleep,",
    "sleep_until(",
    "recv_timeout(",
    "recv_deadline(",
    "wait_timeout(",
    "wait_timeout_while(",
    "wait_timeout_ms(",
    "park_timeout(",
];

/// The files that ask the window for a frame, that send its loop an event, and that wake it for a page: how many times, and
/// what for.
const ASKS: &[(&str, &str, usize, &str)] = &[
    (
        "request_redraw(",
        "neue-app/src/asks.rs",
        1,
        "the window of a question at a start, when the keys went to another answer",
    ),
    ("request_redraw(", "neue-app/src/beside.rs", 1, "the slides' own window, when something on it changed"),
    (
        "request_redraw(",
        "neue-app/src/main.rs",
        2,
        "when something drawn changed, and somebody can see it; the window beside it, when the phone in it turns",
    ),
    ("request_redraw(", "neue-app/src/report.rs", 1, "the crash report's own window, when its page changed"),
    (
        "request_redraw(",
        "neue-app/src/waiting.rs",
        2,
        "the first copy's own window, when it is further, and at another size",
    ),
    (
        "send_event(",
        "neue-app/src/main.rs",
        9,
        "the pool, a picture, a dialog, a minute, a stop, a wake, the match's own, the Mac's menu, a second start",
    ),
    ("send_event(", "neue-app/src/operator.rs", 1, "Claude at the desk asked the window something"),
    ("set_control_flow(", "neue-app/src/asks.rs", 1, "the window of a question at a start: until somebody answers"),
    ("set_control_flow(", "neue-app/src/main.rs", 3, "until the earliest thing owed, or until something happens"),
    (
        "set_control_flow(",
        "neue-app/src/waiting.rs",
        1,
        "how far the first copy is, ten times a second until it is done",
    ),
    ("wake(", "neue-ai/src/talks.rs", 1, "a conversation could not be saved: once, until a save of it is kept"),
    ("wake(", "neue-android/src/fetch.rs", 1, "a picture came"),
    (
        "wake(",
        "neue-android/src/handed.rs",
        8,
        "the system handed something over; a network only while somebody waits for one",
    ),
    (
        "wake(",
        "neue-android/src/platform.rs",
        10,
        "the system handed something over, or the input method said what it holds: after a telling, or by the person's hand",
    ),
    ("wake(", "neue-android/src/reader.rs", 3, "a screen reader came, went or asked for something"),
    ("wake(", "neue-android/src/remote.rs", 1, "the desk or the owner answered the remote"),
    ("wake(", "neue-android/src/shell.rs", 1, "the data is kept, and the first start goes on"),
    ("wake(", "neue-android/src/voice.rs", 1, "Java is asked to listen or to read"),
    ("wake(", "neue-app/src/operator.rs", 1, "what Claude's desk says of itself is another"),
    ("wake(", "neue-app/src/remote.rs", 1, "a phone was paired, and a note says it"),
    ("wake(", "neue-core/src/look/material/cadence.rs", 1, "where Material's own clock is woken, and no window"),
    (
        "wake(",
        "neue-host/src/background.rs",
        3,
        "work behind the window broke down or has a word to say, and a note says it once",
    ),
    ("wake(", "neue-host/src/companion.rs", 1, "the match was kept, or could not be"),
    (
        "wake(",
        "neue-host/src/lib.rs",
        2,
        "the library's thread wrote something, or read it, and once as the first frame was drawn",
    ),
    (
        "wake(",
        "neue-host/src/share.rs",
        2,
        "the line to a data folder on a share was found cut, and the folder is held again or another computer's: once each",
    ),
    (
        "wake(",
        "neue-operator/src/window.rs",
        2,
        "the window is asked something, and did something it is to keep and draw",
    ),
    ("wake(", "neue-pages/src/ai/crews/mod.rs", 1, "something of the crews that is shown is another"),
    (
        "wake(",
        "neue-pages/src/ai/crews/wishes.rs",
        3,
        "an engine asks the window something, or its own thread waits for it",
    ),
    (
        "wake(",
        "neue-pages/src/ai/seminar/list.rs",
        1,
        "a seminar's duel is on the table, and the page is to turn to it",
    ),
    ("wake(", "neue-pages/src/ai/state.rs", 1, "an answer that Claude's desk asked for was stopped, and is to be told"),
    (
        "wake(",
        "neue-pages/src/art_library.rs",
        2,
        "pictures came, a few times a second at most and only where somebody is there",
    ),
    (
        "wake(",
        "neue-pages/src/art_library/looks.rs",
        3,
        "a picture asked for again is another now, a large one was let go of for it, or a press was answered",
    ),
    ("wake(", "neue-pages/src/backups.rs", 1, "a backup ended"),
    ("wake(", "neue-pages/src/banlists.rs", 2, "a list came"),
    ("wake(", "neue-pages/src/field.rs", 3, "the field came, or was read off the disk"),
    ("wake(", "neue-pages/src/ground.rs", 1, "Material's clock, as somebody came back"),
    ("wake(", "neue-pages/src/lab/bench.rs", 1, "a trial got further"),
    ("wake(", "neue-pages/src/lab/mod.rs", 1, "an experiment asked something of the window"),
    ("wake(", "neue-pages/src/lounge/center.rs", 2, "a friend said something, or the rooms' clock went on"),
    ("wake(", "neue-pages/src/pages/duel/ear.rs", 1, "a command that nobody will hear is said on the next look"),
    ("wake(", "neue-pages/src/pages/duel/net.rs", 3, "the other player's table said something"),
    ("wake(", "neue-pages/src/pages/duel/saves.rs", 2, "the duel in play could not be kept"),
    (
        "wake(",
        "neue-pages/src/present/takes.rs",
        3,
        "a camera's picture came, or a microphone's level where it is shown",
    ),
    ("wake(", "neue-pages/src/remote.rs", 1, "a letter for the desk was written, for whoever syncs"),
    ("wake(", "neue-pages/src/shell/resting.rs", 3, "zen, by a key or a press"),
    ("wake(", "neue-pages/src/shell/waker.rs", 1, "where it is"),
    ("wake(", "neue-pages/src/shootout/worker.rs", 2, "a fit ended"),
    (
        "wake(",
        "neue-pages/src/shot.rs",
        2,
        "the sets came, or did not, or its cards' pictures were waited for long enough",
    ),
    ("wake(", "neue-pages/src/site.rs", 1, "a guide went up, came down or did not"),
    ("wake(", "neue-pages/src/study/engine.rs", 4, "a study read, wrote or asked something"),
    ("wake(", "neue-pages/src/study/exams.rs", 3, "an exam's turn was answered or marked"),
    ("wake(", "neue-pages/src/study/mod.rs", 1, "something done for a study ended"),
    (
        "wake(",
        "neue-pages/src/study/shelf.rs",
        2,
        "a replay is asked for, or is on the table and the page is to turn to it",
    ),
    ("wake(", "neue-pages/src/sync/centre.rs", 3, "a sync asked something or ended, or more of its questions wait"),
    ("wake(", "neue-pages/src/tools/mod.rs", 3, "Ai asked for a tool or something of the window, or let one go"),
    ("wake(", "neue-pages/src/updates.rs", 3, "GitHub answered, or an installer came or could not"),
    ("wake(", "neue-pages/src/work.rs", 2, "something done beside the window ended"),
    ("wake(", "neue-pages/src/zen.rs", 4, "where zen is woken, and what wakes it"),
    (
        "wake(",
        "neue-runs/src/crew_tools.rs",
        1,
        "what an agent, a helper or the person was waited for has come, or ended",
    ),
    ("wake(", "neue-runs/src/crews.rs", 1, "a question is taken back, for whoever asked it has ended"),
    (
        "wake(",
        "neue-runs/src/scores.rs",
        2,
        "a question of Test scores was graded, or the last; a crew's trial is over",
    ),
    ("wake(", "neue-runs/src/talk.rs", 3, "the run said something, or an answer is looked at from now on, or was"),
    ("wake(", "neue-takes/src/phone.rs", 1, "Java is asked for a camera, a microphone or a video"),
];

/// The crates that are the app; a lane, a test and the build's own tools never run with a window open.
const APP: &[&str] = &[
    "neue-ai",
    "neue-android",
    "neue-app",
    "neue-core",
    "neue-devices",
    "neue-host",
    "neue-kit",
    "neue-net",
    "neue-operator",
    "neue-pages",
    "neue-prior",
    "neue-profile",
    "neue-runs",
    "neue-script",
    "neue-sound",
    "neue-store",
    "neue-takes",
];

fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().expect("the crates")
}

/// Every source under `dir`, but a file or a folder of tests alone (`talk_tests.rs`, `evening_tests/`).
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("a folder of sources") {
        let path = entry.expect("a file").path();
        if path.is_dir() {
            if !path.to_string_lossy().ends_with("_tests") {
                sources(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") && !path.to_string_lossy().ends_with("_tests.rs") {
            out.push(path);
        }
    }
}

/// The app's own sources by name, without their comments and what is theirs only under test.
fn shipped() -> Vec<(String, String)> {
    let crates = crates();
    let mut files = Vec::new();
    for name in APP {
        sources(&crates.join(name).join("src"), &mut files);
    }
    // What a file brings in for its tests alone stands in a file of its own, in the folder of its name, or beside it where the
    // file is its folder's own; and what that one brings in, in a folder of its name in turn.
    let of_tests: Vec<PathBuf> = files
        .iter()
        .flat_map(|path| {
            let text = fs::read_to_string(path).expect("a source");
            let names = sources_own::modules_of_tests(&text);
            let own = ["mod.rs", "lib.rs", "main.rs"].iter().any(|name| path.ends_with(name));
            let folder = if own { path.parent().expect("a folder").to_path_buf() } else { path.with_extension("") };
            // Or by a path, from the folder this file is in.
            let by_path =
                text.split("#[cfg(test)]\n#[path = \"").skip(1).filter_map(|rest| rest.split_once("\"]\nmod "));
            let by_path = by_path.map(|(at, _)| path.parent().expect("a folder").join(at));
            names.iter().map(|name| folder.join(format!("{name}.rs"))).chain(by_path).collect::<Vec<_>>()
        })
        .collect();
    files
        .into_iter()
        .filter(|path| !of_tests.iter().any(|of| path == of || path.starts_with(of.with_extension(""))))
        .map(|path| {
            let name = path.strip_prefix(&crates).expect("one of the crates").to_string_lossy().replace('\\', "/");
            let text = fs::read_to_string(&path).expect("a source");
            let text = sources_own::own(&text);
            let code = text.lines().filter(|line| !line.trim_start_matches(' ').starts_with("//"));
            (name, code.collect::<Vec<_>>().join("\n"))
        })
        .collect()
}

/// The files that hold one of `words`, against the ones named: a new one, and one named that no longer does.
fn held_to(named: &[(&str, &str)], words: &[&str]) {
    let found: Vec<String> = shipped()
        .into_iter()
        .filter(|(_, code)| words.iter().any(|word| code.contains(word)))
        .map(|(name, _)| name)
        .collect();
    let mut found: Vec<&str> = found.iter().map(String::as_str).collect();
    found.sort_unstable();
    let named: Vec<&str> = named.iter().map(|(name, _)| *name).collect();
    assert_eq!(found, named, "the files with {words:?}, and the ones this law names with what ends them");
}

/// How many times `code` calls one of `words`, each a whole word: `sleep(` is one in `thread::sleep(` and none in
/// `asleep(`.
fn calls(code: &str, words: &[&str]) -> usize {
    let whole = |at: usize| !code[..at].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
    words.iter().map(|word| code.match_indices(word).filter(|(at, _)| whole(*at)).count()).sum()
}

/// The files that call one of `words`, and how many times.
fn counted(words: &[&str]) -> Vec<(String, usize)> {
    let mut found: Vec<(String, usize)> =
        shipped().into_iter().map(|(name, code)| (name, calls(&code, words))).filter(|(_, n)| *n > 0).collect();
    found.sort();
    found
}

#[test]
fn only_what_is_named_asks_the_window_for_anything() {
    for word in ["request_redraw(", "send_event(", "wake(", "set_control_flow("] {
        let named = ASKS.iter().filter(|(of, _, _, _)| *of == word).map(|(_, name, n, _)| ((*name).to_string(), *n));
        assert_eq!(counted(&[word]), named.collect::<Vec<_>>(), "{word}");
    }
}

#[test]
fn a_wait_is_seen_however_it_is_brought_in() {
    assert_eq!(calls("use std::thread::sleep;\nloop { sleep(MOMENT); come.recv_deadline(at); }", WAITS), 2);
    assert_eq!(calls("let_go(once, std::thread::sleep); again(thread::sleep, once)", WAITS), 2);
    assert_eq!(calls("use std::thread::sleep; asleep(1); fn sleeps() {}", WAITS), 0);
}

#[test]
fn only_what_is_named_asks_for_a_tick() {
    held_to(WAKES, &["fn wakes("]);
}

#[test]
fn only_what_is_named_sleeps_and_looks_again() {
    let named: Vec<(String, usize)> = SLEEPS.iter().map(|(name, n, _)| ((*name).to_string(), *n)).collect();
    assert_eq!(
        counted(WAITS),
        named,
        "the waits by the clock in each file, and the ones this law names with what ends them"
    );
}

#[test]
fn the_window_waits_and_never_spins() {
    let all = shipped();
    assert!(all.len() > 300, "read {} files", all.len());
    for (name, code) in &all {
        // The words of the event loop that never sleeps, and of a frame asked for by the one before it.
        for word in ["ControlFlow::Poll", "thread::yield_now", "spin_loop"] {
            assert!(!code.contains(word), "{name} holds {word}: a window at rest would take a whole processor");
        }
    }
    let waits = all.iter().filter(|(_, code)| code.contains("ControlFlow::Wait")).count();
    assert!(waits > 0, "the desk's loop waits");
}

/// What moves by itself goes through the one place that knows whether somebody is there.
#[test]
fn what_moves_by_itself_is_asked_for_only_while_somebody_is_there() {
    let all = shipped();
    let asks: Vec<&str> =
        all.iter().filter(|(_, code)| code.contains(".ambient(app)")).map(|(name, _)| name.as_str()).collect();
    assert_eq!(asks, ["neue-pages/src/shell/mod.rs"], "only the shell asks a page what moves on it by itself");
    let shell = all.iter().find(|(name, _)| name == asks[0]).expect("the shell");
    assert!(shell.1.contains("page.ambient(app).filter(|at| app.ambient.awake("), "and passes it on only while awake");
}

/// The files that ask the system itself where something stands, and why it is no file the app writes: on Windows one that is just then
/// written again answers with a place in a folder of the disk's own (B1413). Every other asks `neue_profile::standing`.
const STANDS: &[(&str, &str)] = &[
    ("neue-app/src/left_tunnel.rs", "a program"),
    ("neue-app/src/system.rs", "a file the person chose, against the place they chose for its copy"),
    ("neue-host/src/lent.rs", "Android's alone"),
    ("neue-operator/src/files.rs", "the data folder itself"),
    ("neue-profile/src/lib.rs", "it is what asks again"),
    ("neue-store/src/adopt.rs", "folders and links, before anything is written"),
    ("neue-store/src/diagnostics.rs", "folders, for their names"),
];

#[test]
fn where_a_file_of_the_apps_stands_is_asked_again_while_it_is_written() {
    held_to(STANDS, &["canonicalize("]);
}

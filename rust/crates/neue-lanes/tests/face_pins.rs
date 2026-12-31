//! The Kotlin lines the assistant beside the app is read from, held to the Kotlin source (R7.8f): what its face wears and when,
//! a hand on it, where its face and its mark stand, the commands that call Chessy up, her copies and her name, Settings' rows
//! for her, and the first setup's steps for Ai, the World and the camera.
//!
//! They are in `:neue` and `:table`, where no lane can call them: `neue_pages::ai::face` and what is named beside each are the
//! port, and `neue-pages/tests/ai_presence.rs` and `start.rs` hold them to what they do. The mood and how it answers a hand have
//! a lane (`avatar-mood`), and the commands' words another (`chessy-words`).

use std::fs;
use std::path::PathBuf;

/// What was ported, the Kotlin file it is in, and the lines of it the port depends on.
const PINS: &[(&str, &str, &[&str])] = &[
    (
        "ai::face",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiState.kt",
        &[
            "mood.moment(r.face, r.seconds, now)",
            "playLineUntil = now + r.seconds",
            "val handLine: String? get() = playLine?.takeIf { clock() < playLineUntil }",
            "waiting = confirm != null || question != null,",
            "drafting = draft.isNotBlank(),",
            "if (restNow) now - MoodTracker.SLEEP_AFTER - 1.0 else h.lastInput / 1e9,",
            "if (pictures.isEmpty() && by.isEmpty()) SlashCommand.parse(words)?.let { command(it); return null }",
            "if (MoodTracker.isThanks(words)) mood.thanked(clock())",
            "h.neue.note = com.kaiharimoto.neue.Note(\"$CHESSY_NAME is already here. Type /takeover to watch her break in\")",
            "h.neue.update { it.copy(ai = it.ai.copy(persona = AiPrefs.PERSONA_CHESSY, takeover = AiPrefs.TAKEOVER_SEEN)) }",
            "h.neue.note = com.kaiharimoto.neue.Note(\"$CHESSY_NAME is your assistant now. Type /ai for $ownName, /takeover for her break-in\")",
            "h.neue.note = com.kaiharimoto.neue.Note(\"$ownName is back. Type /chessy for $CHESSY_NAME\")",
            "prefs.persona != AiPrefs.PERSONA_CHESSY -> if (on) \"Cat mode on: it is $CHESSY_NAME's voice, for when she is your assistant (/chessy)\" else \"Cat mode off\"",
            "val name: String get() = if (prefs.persona == AiPrefs.PERSONA_CHESSY) CHESSY_NAME else prefs.name",
            "touched(AvatarPlay.Reaction(bye.mood, bye.seconds, bye.line))",
        ],
    ),
    (
        "ai::face (what an answer sets off)",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiRun.kt",
        &[
            "mood.stopped(clock())",
            "mood.done(clock())",
            "if (s?.mode == AiSession.MODE_CHAT) {",
            "kotlinx.coroutines.delay(1500)",
        ],
    ),
    (
        "ai::face (her copies)",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiHost.kt",
        &[
            "val copy = if (ai.prefs.persona == AiPrefs.PERSONA_CHESSY) ai.crew.act(spec.name, call.input, line) else null",
            "copy?.let { id -> said.let { a -> ai.crew.done(id, a?.let { cameOf(it.summary, it.isError) } ?: \"Stopped\", a?.isError ?: true) } }",
            "if (!answer.isError && spec.name in MoodTracker.finding && !answer.summary.startsWith(\"No \")) ai.mood.found(ai.clock())",
        ],
    ),
    (
        "ai::{face, talk} (an empty conversation)",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiChat.kt",
        &[
            "ai.express(Expression.WINK, 3)",
            "if (chessy) com.kaiharimoto.neue.ai.chessy.ChessySizes.greeting else AvatarSizes.greeting,",
            "if (chessy && Platform.os == DesktopOs.ANDROID) {",
            "val room = constraints.maxWidth.toFloat() * .96f",
            "onTap = { ai.touched(ai.play.tap(ai.clock(), ai.mood.sleeping)) },",
            "onDoubleTap = { ai.touched(ai.play.doubleTap(ai.clock())) },",
            "ai.touched(ai.holdFace(longer = false))",
        ],
    ),
    (
        "ai::{face, talk}::marked",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/avatar/AiAvatar.kt",
        &[
            "com.kaiharimoto.neue.ai.chessy.ChessyLineText(modifier, byline = mark < 20.dp)",
            "com.kaiharimoto.neue.ai.chessy.ChessyFaceText(modifier)",
            "fun AiName(name: String, color: androidx.compose.ui.graphics.Color, modifier: Modifier = Modifier, mark: Dp = 14.dp) {",
            "horizontalArrangement = androidx.compose.foundation.layout.Arrangement.spacedBy(5.dp),",
        ],
    ),
    (
        "ai::face::hand",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/chessy/ChessyAmieLayer.kt",
        &[
            "internal fun AiState.holdFace(longer: Boolean): AvatarPlay.Reaction? = if (prefs.persona == com.kaiharimoto.mastertool.core.prefs.AiPrefs.PERSONA_CHESSY) { openAmie(); null } else play.hold(longer)",
        ],
    ),
    (
        "chessy::glitch",
        "app/table/src/commonMain/kotlin/com/kaiharimoto/neue/ai/chessy/ChessyInk.kt",
        &[
            "val r = kotlin.random.Random(name.hashCode())",
            "delay(1800L + r.nextLong(3200L))",
            "repeat(5) { tear = r.nextInt(1, 1000); delay(55L) }",
            "val split = 1.dp.toPx() * reach * (if (t == 0) 1f else 2.6f)",
            "val top = ChessyInk.hash(t, 1) * this.size.height * .7f",
            "val tall = this.size.height * (.18f + ChessyInk.hash(t, 2) * .3f)",
            "val dx = (ChessyInk.hash(t, 3) - .5f) * 8.dp.toPx() * reach",
        ],
    ),
    (
        "shell::bar, pages::duel::log",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/NeueApp.kt",
        &[
            "if (neue.prefs.ai.enabled && neue.page != Page.DUEL && neue.page != Page.WORLD) {",
            "AiBadge(h, height = 32.dp)",
        ],
    ),
    (
        "pages::duel::log",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/duel/DuelPage.kt",
        &["if (h.neue.prefs.ai.enabled) AiBadge(h, height = 28.dp)"],
    ),
    (
        "operator::badge",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/operator/OperatorBadge.kt",
        &["AiMark(16.dp, name = \"Claude\")"],
    ),
    (
        "pages::duel::library",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/duel/DuelReplay.kt",
        &["AiName(aiName, Nu.colors.ink)"],
    ),
    (
        "pages::shootout::teach",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/shootout/ShootoutTeachViews.kt",
        &["AiName(h.ai.name, Nu.colors.ink)", "Title(\"The first exam\")"],
    ),
    (
        "pages::settings::rows::assistant",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/pages/SettingsPage.kt",
        &[
            "if (prefs.enabled) AiName(ai.name, Nu.colors.ink, mark = 28.dp)",
            "Toggle(prefs.catMode, { on -> neue.update { it.copy(ai = it.ai.copy(catMode = on)) } })",
            "Action(\"Play it\", { ai.takeovers.start() })",
            "Label(\"Sound\")",
            "Toggle(prefs.petSound, { on -> neue.update { it.copy(ai = it.ai.copy(petSound = on)) } })",
        ],
    ),
    (
        "start",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/start/StartScreen.kt",
        &[
            "aiConnected = h.neue.prefs.ai.connection != null,",
            "worldReady = !WorldPython.possible || h.neue.prefs.world.python,",
            "recordReady = !com.kaiharimoto.neue.platform.Capture.canRecord || h.neue.prefs.record.chosen,",
            "Action(\"Set it up\", {",
            "h.ai.setOpen(true)",
            "Action(\"Turn it off\", {",
            "neue.update { it.copy(ai = it.ai.copy(enabled = false)) }",
            "Words(\"Off hides every trace of it. Settings › Assistant turns it back on.\", quiet = true)",
            "Action(\"Allow Python\", {",
            "neue.update { it.copy(world = it.world.copy(python = true)) }",
            "Action(\"JavaScript is enough\", { next() })",
            "com.kaiharimoto.neue.present.record.RecordDevices(h, preview = false)",
            "Action(\"These are the ones\", {",
            "neue.update { it.copy(record = it.record.copy(chosen = true)) }",
        ],
    ),
];

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

#[test]
fn the_kotlin_lines_the_assistant_s_face_is_read_from_are_still_there() {
    let mut held = 0;
    for (port, file, lines) in PINS {
        let source = fs::read_to_string(repository().join(file)).unwrap_or_else(|error| {
            panic!("{file} cannot be read ({error}). {port} was read from it: find where it went and pin it here.")
        });
        for line in *lines {
            assert!(
                source.contains(line),
                "{file} no longer holds\n    {line}\nChange {port} and its tests to match the new Kotlin, then pin the new line here."
            );
            held += 1;
        }
    }
    assert!(held >= 67, "pinned lines were lost: {held}");
}

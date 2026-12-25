//! The Kotlin lines the Duel Companion is read from, held to the Kotlin source (R5.3).
//!
//! The companion is in `:neue` and its platform's half in the APK, where no lane can call it: `neue_core::companion` ports
//! its logic and `tests/companion.rs` there transcribes Kotlin's tests; `neue_host::companion` keeps the match;
//! `neue_pages::companion` draws it, held to the studio's shots (`fixtures/ui/companion/`); and the Java layer of
//! `neue-android` is its sensors, its shortcut and what an intent does. When one of these lines changes, this fails, and
//! the port, its tests and the pin change together.

use std::fs;
use std::path::PathBuf;

/// What was ported from it, a Kotlin file, and the lines of it the port depends on.
const PINS: &[(&str, &str, &[&str])] = &[
    (
        "companion/session",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/companion/CompanionSession.kt",
        &[
            "fun now() = RoundInstant(companionElapsedMillis(), System.currentTimeMillis())",
            "val minutes: Int = 50,",
            "val extension: Int = 0,",
            "val bankedMs: Long = 0L,",
            "val started: RoundInstant? = null,",
            "require(minutes in 1..999 && extension >= 0 && bankedMs >= 0L)",
            "val span = if (now.elapsed >= from.elapsed) now.elapsed - from.elapsed else now.wall - from.wall",
            "return bankedMs + span.coerceAtLeast(0L)",
            "fun secondsAt(now: RoundInstant) = (minutes.toLong() + extension) * 60L - elapsedAt(now) / 1000L",
            "else copy(bankedMs = elapsedAt(now), started = null)",
            "fun reset() = RoundTimer(minutes)",
            "val fresh get() = started == null && bankedMs == 0L && extension == 0",
            "val sign = if (seconds < 0) \"\u{2212}\" else \"\"",
            "internal enum class Player(val label: String) { ME(\"You\"), OTHER(\"Opponent\") }",
            "SUBTRACT(\"Subtract\"), ADD(\"Add\"), SET(\"Set\"), HALF(\"Half\");",
            "SUBTRACT -> (before - amount).coerceAtLeast(0)",
            "ADD -> (before.toLong() + amount).coerceAtMost(Int.MAX_VALUE.toLong()).toInt()",
            "HALF -> before / 2",
            "internal data class LifeTotals(val you: Int = 8000, val opponent: Int = 8000, val game: Int = 1) {",
            "require(you >= 0 && opponent >= 0 && game > 0)",
            "if (totals.game != previous.game) return \"Game ${totals.game} \u{b7} Both at 8000\"",
            "return \"${who.label}  ${previous[who]}  $amount  \u{2192}  ${totals[who]}\"",
            "val savedDeckId: String? = null,",
            "val look: String? = null,",
            "if (lp == totals[player]) return this",
            "copy(history = history + LifeEntry(LifeTotals(game = totals.game + 1), timer.secondsAt(now)))",
            "fun newMatch() = copy(timer = timer.reset(), history = emptyList())",
            "private val json = Json { encodeDefaults = true }",
            ".also { require(it.version == 1) }",
            "val file = CompanionFile(File(Platform.dataDir, \"companion/match.json\"))",
            "problem = \"The saved match could not be opened. Changes will only last while the app is open.\"",
            "val pending = Channel<CompanionSession>(Channel.CONFLATED)",
            "else \"Could not save this match. Check device storage. The next change will retry.\"",
        ],
    ),
    (
        "companion/cards",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/companion/CompanionCards.kt",
        &[
            "if (deck == null) return CompanionGallery(index.cards)",
            "val ids = deck.main + deck.extra + deck.side",
            "return CompanionGallery(known.distinctBy { it.id }, unique.size - known.size)",
            "val code = CardId.parseOrNull(query)?.let(index::byId)",
            "val hits = index.search(query, limit = index.size, cancelled = cancelled).cards",
            "return if (code == null) hits else listOf(code) + hits.filterNot { it.id == code.id }",
            "val needle = query.trim()",
            "delay(120)",
            "var foil by remember { mutableStateOf(h.neue.prefs.foil != Foils.OFF && h.neue.prefs.foilTilt) }",
            "columns = GridCells.Adaptive(96.dp),",
        ],
    ),
    (
        "companion/cards",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/companion/CompanionDeck.kt",
        &[
            "if (savedId == null) builder else entries.firstOrNull { it.id == savedId }?.deck",
            "h.deps.deckRepository.all().map { it.entry }.filterNot { it.id in hidden }.sortedByDescending { it.updatedAtEpochMs }",
            "DateTimeFormatter.ofPattern(\"d MMM yyyy \u{b7} HH:mm\").withZone(ZoneId.systemDefault())",
            "val suffix = if ((duplicates[entry.name] ?: 0) > 1) \" \u{b7} ${entry.id.takeLast(6)}\" else \"\"",
            "val matching = entries.filter { it.name.contains(query.trim(), ignoreCase = true) }",
        ],
    ),
    (
        "companion/cards",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/companion/CompanionCardsFace.kt",
        &[
            "if (card.category != CardCategory.MONSTER) return \"\"",
            "fun stat(value: Int?) = value?.takeIf { it >= 0 }?.toString() ?: \"?\"",
            "card.level?.let { add((if (card.frameType.contains(\"xyz\", true)) \"Rank \" else \"Level \") + it) }",
            "if (card.linkValue == null) add(\"DEF \" + stat(card.def))",
            "card.type, card.race, card.attribute.takeUnless { it == Attribute.UNKNOWN }?.name,",
            "Label(card.id.value.toString().padStart(8, '0'), Modifier.padding(top = 24.dp), quiet = true)",
            "val beside = maxWidth >= faceWidth + 344.dp",
            "val fit = width * (if (foil) 0.94f else 1f)",
        ],
    ),
    (
        "companion/tilt",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/companion/CompanionCardsFace.kt",
        &["internal fun Tilt.companionPose() = LeanPose(rotationX = y * 8f, rotationY = -x * 8f)"],
    ),
    (
        "companion/tilt",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/companion/TiltCompanion.kt",
        &[
            "fun project(column: Int) = x * matrix[column] + y * matrix[column + 3] + z * matrix[column + 6]",
            "if (rotation != turns || seconds <= 0f || seconds > 0.5f || project(2) < 0.5f) {",
            "x = matrix[2]",
            "y = matrix[5]",
            "z = matrix[8]",
            "return filter.feed(project(0), project(1), project(2), rotation, seconds)",
        ],
    ),
    (
        "companion/tilt",
        "app/neue/src/androidMain/kotlin/com/kaiharimoto/neue/companion/TiltCompanion.android.kt",
        &[
            "manager?.getDefaultSensor(Sensor.TYPE_GAME_ROTATION_VECTOR)",
            "return rememberDeviceTilt(on = lifecycle != null)",
            "val dt = if (last == 0L) 0f else (event.timestamp - last) / 1_000_000_000f",
            "SensorManager.getRotationMatrixFromVector(matrix, event.values)",
            "if (previous == null || abs(previous.x - next.x) > 0.012f || abs(previous.y - next.y) > 0.012f) {",
            "active = manager.registerListener(listener, sensor, SensorManager.SENSOR_DELAY_GAME)",
            "if (!active) fallback = true",
        ],
    ),
    (
        "the tilt's fallback",
        "app/table/src/androidMain/kotlin/com/kaiharimoto/neue/kit/Tilt.android.kt",
        &[
            "manager?.getDefaultSensor(Sensor.TYPE_GRAVITY) ?: manager?.getDefaultSensor(Sensor.TYPE_ACCELEROMETER)",
            "val next = filter.feed(event.values[0], event.values[1], event.values[2], turns, dt)",
            "private const val STEP = 0.012f",
        ],
    ),
    (
        "the shortcut",
        "app/neue/src/androidMain/kotlin/com/kaiharimoto/neue/companion/CompanionPlatform.android.kt",
        &[
            "internal actual fun companionElapsedMillis(): Long = SystemClock.elapsedRealtime()",
            "?.isRequestPinShortcutSupported == true",
            "ShortcutInfo.Builder(context, \"duel-companion\")",
            ".setShortLabel(\"Companion\")",
            ".setLongLabel(\"Duel Companion\")",
            ".addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))",
            "manager.requestPinShortcut(shortcut, null)",
        ],
    ),
    (
        "the page",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/companion/DuelCompanion.kt",
        &[
            "internal enum class CompanionPage { MATCH, CARDS, NOTES, STANDBY }",
            "reader.minimize() -> true",
            "page == CompanionPage.MATCH -> false",
            "val look = if (standby) NuLook.DARK else match?.session?.look?.let { NuLook.of(it) } ?: Nu.colors.look",
        ],
    ),
    (
        "Back over the page",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/NeueHolders.kt",
        &["if (!closesDialog() && neue.companionBack?.invoke() != true) neue.companionOpen = false"],
    ),
    (
        "More's entries",
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/NeuePalette.kt",
        &[
            "add(MenuEntry(\"Duel Companion\", hint = \"Life points, timer and cards\") { neue.openCompanion() })",
            "add(MenuEntry(\"Rotate: ${next.label}\", hint = \"Now ${neue.orientation.label}\", separatorBefore = true) { neue.rotate() })",
        ],
    ),
    (
        "the activity",
        "app/androidApp/src/main/kotlin/com/kaiharimoto/mastertool/MainActivity.kt",
        &[
            "applyOrientation(null)",
            "if (h.neue.ready) applyOrientation(h.neue.prefs.orientation, presenting)",
            "ScreenOrientation.PORTRAIT -> android.content.pm.ActivityInfo.SCREEN_ORIENTATION_USER_PORTRAIT",
            "ScreenOrientation.LANDSCAPE -> android.content.pm.ActivityInfo.SCREEN_ORIENTATION_USER_LANDSCAPE",
            "ScreenOrientation.AUTO -> android.content.pm.ActivityInfo.SCREEN_ORIENTATION_FULL_USER",
            "!h.neue.companionOpen && (h.neue.immersive && h.neue.zen == com.kaiharimoto.mastertool.core.motion.ZenPhase.DEEP ||",
            "window.clearFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)",
            "isAppearanceLightStatusBars = paper",
            "isAppearanceLightNavigationBars = paper",
            "opened = HandedOver(intent?.data?.toString(), intent?.action == com.kaiharimoto.neue.companion.OPEN_COMPANION),",
            "incoming = waiting.deck?.let(Uri::parse)?.let(::readDeckFile)",
            "holders?.neue?.openCompanion() ?: run {",
            "val file = intent.data?.let(::readDeckFile) ?: return",
            "h.neue.page = Page.BUILDER",
        ],
    ),
    (
        "the deck files another app opens",
        "app/androidApp/src/main/AndroidManifest.xml",
        &[
            "<action android:name=\"android.intent.action.VIEW\" />",
            "<data android:scheme=\"content\" />",
            "<data android:host=\"*\" />",
            "<data android:mimeType=\"*/*\" />",
            "<data android:pathPattern=\".*\\\\.ydk\" />",
            "<data android:pathPattern=\".*\\\\.ydkx\" />",
            "<data android:pathPattern=\".*\\\\.ydkw\" />",
            "<data android:mimeType=\"application/octet-stream\" />",
            "<data android:mimeType=\"text/*\" />",
        ],
    ),
    (
        "Kotlin's own tests, transcribed",
        "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/companion/CompanionSessionTest.kt",
        &[
            "fun timerStartsOnTapAndCountsPastZeroWithoutTickUpdates() {",
            "fun pauseKeepsFractionsAndRecoveringFromRebootUsesTheWallClock() {",
            "fun lifeHistoryBothPlayersAndUndoAcrossGamesLeaveClockAndNotesAlone() {",
            "fun savedDeckSelectionUsesIdsAndBuilderKeepsUnsavedChangesAndAllSections() {",
            "fun localSessionRestoresATimerAndKeepsUnknownVersionsIntact() {",
        ],
    ),
    (
        "Kotlin's own tests, transcribed",
        "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/companion/CompanionCardsTest.kt",
        &[
            "@Test fun oneEntryPerIdentityAcrossTheWholeDeckIncludingAlternatePrintings() {",
            "@Test fun aNameSearchIncludesEveryMatchEvenBeyondTheBuildersFirstPage() {",
            "@Test fun statsKeepRanksUnknownValuesAndLinkMonstersWithoutDefense() {",
            "@Test fun gyroRespondsToAnUprightTurnAndResetsWhenTheDisplayRotatesOrResumes() {",
            "@Test fun phoneHidesOtherCardsInTheOfflineTextViewAndFindsAnOpponentsCard() = runComposeUiTest {",
        ],
    ),
    (
        "Kotlin's own tests, transcribed",
        "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/companion/MatchBoardTest.kt",
        &[
            "fun keypadPreviewsBeforeApplyingToTheChosenPlayerAndUndoRestoresBothTotals() = runComposeUiTest {",
            "fun phoneFitsItsPrimaryActionsAndCustomTimeRequiresAValidConfirmation() = runComposeUiTest {",
        ],
    ),
];

#[test]
fn the_kotlin_lines_the_companion_is_read_from_are_still_there() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut held = 0;
    for (port, file, lines) in PINS {
        let source = fs::read_to_string(root.join(file)).unwrap_or_else(|error| {
            panic!(
                "{file} cannot be read ({error}). {port} was read from it: find where the rule went and pin it here."
            )
        });
        for line in *lines {
            assert!(
                source.contains(line),
                "{file} no longer holds\n    {line}\nChange the Android preview's companion ({port}) to match the new Kotlin, then pin the new line here."
            );
            held += 1;
        }
    }
    assert!(held >= 110, "pinned lines were lost: {held}");
}

/// `Holo.kt`'s shader, letter for letter: the foil on a card shown alone is Kotlin's own (`neue-pages/src/foil.rs`).
#[test]
fn the_foils_shader_is_kotlins() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let kotlin = "app/table/src/commonMain/kotlin/com/kaiharimoto/neue/cards/Holo.kt";
    let source = fs::read_to_string(root.join(kotlin)).expect("Holo.kt");
    let (_, rest) = source.split_once("private const val SKSL = \"\"\"").expect("its shader");
    let (theirs, _) = rest.split_once("\"\"\"").expect("the shader's end");
    let ours = fs::read_to_string(root.join("rust/crates/neue-pages/src/holo.sksl")).expect("holo.sksl");
    let lines = |text: &str| -> Vec<String> {
        text.lines().map(|line| line.trim_end_matches(' ').to_string()).filter(|line| !line.is_empty()).collect()
    };
    assert_eq!(
        lines(&ours),
        lines(theirs),
        "copy {kotlin}'s SKSL into neue-pages/src/holo.sksl, and draw the shots again"
    );
}

/// The shortcut's icon is the Kotlin APK's drawable.
#[test]
fn the_shortcuts_icon_is_kotlins() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    // By their lines: Git may give Kotlin's file Windows' line ends there, and never the port's (.gitattributes).
    let read = |path: &str| {
        fs::read_to_string(root.join(path)).unwrap_or_else(|why| panic!("{path}: {why}")).replace("\r\n", "\n")
    };
    assert_eq!(
        read("rust/crates/neue-android/apk/src/main/res/drawable/ic_duel_companion.xml"),
        read("app/neue/src/androidMain/res/drawable/ic_duel_companion.xml")
    );
}

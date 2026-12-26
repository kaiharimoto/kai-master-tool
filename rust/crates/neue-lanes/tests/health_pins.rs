//! The Kotlin lines the app's own health is read from, held to the Kotlin source (R7.14).
//!
//! The log's minute, the hours each version ran, the file a person sends, the frame times, the memory guard, keeping the
//! computer awake and the app at rest are `:neue`'s and `:table`'s, which no lane can call: `neue_host::{health, log, guard,
//! awake, background}`, `neue_store::diagnostics`, `neue_pages::diagnostics` and `neue_pages::shell::{ambient, meter}` are their ports.
//! What `:core` decides of them is held by lanes (`frame-stats`, `operator-updates`, `crash`). When one of these lines
//! changes, this fails, and the port, its tests and the pin change together.

use std::fs;
use std::path::PathBuf;

/// A Kotlin file, and the lines of it the port depends on.
const PINS: &[(&str, &[&str])] = &[
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/platform/DiagnosticLog.kt",
        &[
            "private const val LIMIT = 2L * 1024 * 1024",
            "private const val EVERY_MS = 60_000L",
            r#"DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm:ss")"#,
            r#"File(file.parentFile, "neue.1.log")"#,
            r#"write("started · ${Platform.systemLine()}${DiagnosticSystem.process()} · memory ${DiagnosticSystem.memory()}", at)"#,
            r#"write("${DiagnosticSystem.ending()} · memory ${DiagnosticSystem.memory()}")"#,
            r#"write("memory ${DiagnosticSystem.memory()}" + if (now.isNotBlank()) " · $now" else "")"#,
            r#"val now = doingNow().joinToString(" · ")"#,
            r#"fun doingNow(): List<String> = TreeMap(doing).map { (k, v) -> "$k: $v" }"#,
            "doing[what] = KeyScrub.line(line, 200)",
            "fun event(text: String) = write(KeyScrub.line(text, 600))",
            r#"event("failed in the background · $where · ${fault(e)}")"#,
            r#"f.appendText("${at.format(stamp)}  $line\n")"#,
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/NeueEffects.kt",
        &[
            r#"neue.note = Note("Something in ${f.where} failed: ${f.what}. The app carries on, and it is written in the log.", lastsMs = 9000)"#,
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/platform/RunHoursKeeper.kt",
        &[
            "hours = load().launched(Platform.version, System.currentTimeMillis())",
            "hours = (hours ?: load()).ticked(Platform.version, System.currentTimeMillis())",
            "if (++unsaved >= SAVE_EVERY) save()",
            "if (unsaved > 0) save()",
            "const val SAVE_EVERY = 10",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/platform/Diagnostics.kt",
        &[
            r#"working = "Gathering""#,
            r#"DateTimeFormatter.ofPattern("yyyy-MM-dd-HHmm")"#,
            "fun clean(text: String) = scrub.scrub(KeyScrub.whole(Withheld.keys(text, secrets)))",
            r#"deliverFile("neue-diagnostics-$stamp.zip", "application/zip", bytes)"#,
            r#""Diagnostics saved: $where""#,
            r#"appendLine("System: ${Platform.systemLine()}")"#,
            r#"appendLine("Memory: ${DiagnosticSystem.memory()}")"#,
            r#"appendLine("Connection ${i + 1}: ${c.provider} · ${c.model.ifBlank { "its default model" }}""#,
            r#"listOf("logs/neue.log", "logs/neue.1.log", "crash.txt", "last-crash.txt").forEach { rel ->"#,
            r#"CrashJournal.isEntry(it.name) || (it.name.startsWith("hs_err") && it.name.endsWith(".log"))"#,
            r#"File(dataDir, "ai/${TraceBook.FOLDER}").listFiles().orEmpty().filter { it.isFile && it.name.endsWith(".jsonl") }"#,
            r#"both(dataDir.path).plus(dataDir.absolutePath).distinct().map { it to "<data>" }"#,
            r#"both(temp).map { it to "<temp>" } + both(home).map { it to "<home>" } + both(work).map { it to "<work>" }"#,
            r#"z.putNextEntry(ZipEntry("about.txt"))"#,
        ],
    ),
    (
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/platform/ProcessMemory.kt",
        &[
            r#"r.privateMb?.let { add("private $it MB") }"#,
            r#"r.residentMb?.let { add("working set $it MB") }"#,
            r#"DesktopOs.MAC -> r.residentMb?.let { add("resident $it MB") }"#,
            r#"r.privateMb?.let { add("anonymous $it MB") }"#,
            r#"Reading(it["RssAnon"], it["VmRSS"])"#,
        ],
    ),
    (
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/platform/WindowFrames.kt",
        &[
            r#""first frame drawn, ${sinceStartMs()} ms after the process began, ${DiagnosticLog.sinceStartedMs()} ms after its log""#,
            "for (i in 0 until SLOTS) if (seconds[i] in (now - SLOTS + 1)..now) sum += counts[i]",
            "private const val SLOTS = 60",
        ],
    ),
    (
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/platform/KeepAwake.jvm.kt",
        &[
            r#"DesktopOs.MAC -> listOf("caffeinate", "-i", "-w", pid.toString())"#,
            r#"listOf("systemd-inhibit", "--what=idle:sleep", "--who=Neue Master Tool", "#,
            r#""--mode=block", "tail", "--pid=$pid", "-f", "/dev/null")"#,
            "if (!said.await(20, java.util.concurrent.TimeUnit.SECONDS) || !p.isAlive) {",
            r#""powershell", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand", encode(script)"#,
            "if ([W.P]::SetThreadExecutionState([uint32]2147483649) -eq 0) { exit 1 }",
            "while (Get-Process -Id $pid -ErrorAction SilentlyContinue) { Start-Sleep 30 }",
        ],
    ),
    (
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/platform/SessionRest.kt",
        &[
            "override fun userSessionDeactivated(e: UserSessionEvent) = Ambient.gone()",
            "override fun systemAboutToSleep(e: SystemSleepEvent) = Ambient.gone()",
            "override fun screenAboutToSleep(e: ScreenSleepEvent) = Ambient.gone()",
        ],
    ),
    (
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/platform/MinimisedStop.kt",
        &["val stopped: Boolean get() = minimised && lifts == 0", "layer.needRedraw()"],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/shell/FrameMeter.kt",
        &[
            r#"var line by remember { mutableStateOf("—") }"#,
            "if (now - written >= 500_000_000L) {",
            r#""${r.fps.toInt()} fps · ${ms(r.medianMs)} · p95 ${ms(r.p95Ms)} · worst ${ms(r.worstMs)}""#,
            "val tenths = (v * 10f + 0.5f).toInt()",
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/perf/AppWork.kt",
        &[
            r#"if (duel.role != null && duel.network.canLeave) add("a duel over the network")"#,
            r#"if (runCatching { duel.match.running }.getOrDefault(false)) add("an Ai vs Ai match")"#,
        ],
    ),
    (
        "app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/perf/MemoryGuardRunner.kt",
        &[
            r#"journal(data, "memory-guard: rising", "#,
            r#""The app's memory is $gb (warning at ${limits.warnMb} MB, restart at ${limits.restartMb} MB)""#,
            r#"not restarted: ${busy.ifEmpty { listOf("in use") }.joinToString(", ")}"#,
            r#""Neue's memory has grown to $gb. Restart it when convenient: it opens again on the deck you saved last, in the same place on the screen. The page you are on is not kept.""#,
            "Act.RESTART -> withContext(Dispatchers.Main) { restartForMemory(data, gb) }",
            "val copy = if (builder.unkept()) recoveryCopy(data) else null",
            r#""Neue restarted itself at $at because its memory had grown to $gb, and opened again on the deck you saved last. ""#,
            r#"private const val KEPT_AS = "Your unsaved deck was kept as ""#,
            r#"private const val KEPT_IN = " in the recovered folder.""#,
            r#"FileNames.safe("$called.ydkx").removeSuffix(".ydkx")"#,
            "} while (after != null && withContext(Dispatchers.IO) { File(data, MARKER).isFile })",
            // Said in the port's own words.
            r#"", unsaved deck kept in the recovered folder""#,
            r"it.kind == CrashEntry.GUARD && it.id == id && it.at >= since",
            "Note(text, lastsMs = 20_000)",
            r#"Note(text, action = "Open", lastsMs = 60_000, "#,
            r#"private const val MARKER = "operator/guard-restart.txt""#,
        ],
    ),
    (
        "app/table/src/commonMain/kotlin/com/kaiharimoto/neue/kit/Ambient.kt",
        &[
            "const val IDLE_AFTER_MS = 60_000L",
            "const val AWAY_AFTER_MS = 10 * 60_000L",
            "fun sinceInputMs(): Long = now() - lastInput",
        ],
    ),
    // Left out here, since a program with no collector has nothing to tell it: held so that a rest that comes to give back
    // more than the collector's memory is seen.
    (
        "app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/perf/RestGiveBack.kt",
        &["if (!set(bean, started, RestGiveBackPlan.AT_REST)) return false"],
    ),
    // Their cases, transcribed where they ask something of this app.
    (
        "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/DiagnosticBundleTest.kt",
        &[
            "fun itHoldsTheLogsTheCrashAndTheTracesAndNothingElse() {",
            "fun theFoldersOfThisComputerNeverGoInTheFile() {",
        ],
    ),
    (
        "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/AmbientLoopLawTest.kt",
        &["fun everySleepingLoopRestsOrSaysWhyNot() {"],
    ),
    ("app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/FrameLoopExitLawTest.kt", &["fun noFrameLoopWaitsOnADraw() {"]),
    (
        "app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/perf/OvernightRestTest.kt",
        &["fun facesAtWorkRestWithNobodyThere() = runBlocking(Dispatchers.Swing) {"],
    ),
];

#[test]
fn the_kotlin_lines_the_apps_health_is_read_from_are_still_there() {
    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut gone = Vec::new();
    let mut held = 0;
    for (file, lines) in PINS {
        let source = fs::read_to_string(repository.join(file))
            .unwrap_or_else(|why| panic!("{file} cannot be read ({why}). Find where the rule went and pin it here."));
        for line in *lines {
            if source.contains(line) {
                held += 1;
            } else {
                gone.push(format!("{file}\n    {line}"));
            }
        }
    }
    assert!(gone.is_empty(), "change the port to match the new Kotlin, then pin the new line:\n{}", gone.join("\n"));
    assert!(held >= 71, "pinned lines were lost: {held}");
}

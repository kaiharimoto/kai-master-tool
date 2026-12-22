package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.crash.CrashEntry
import com.kaiharimoto.mastertool.core.crash.CrashFingerprint
import com.kaiharimoto.mastertool.core.crash.CrashJournal
import com.kaiharimoto.mastertool.core.crash.CrashStatus
import com.kaiharimoto.mastertool.core.crash.ReleaseNotesBook
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put

/*
 * R5.2, the crash journal (`core/crash`), which the Android preview keeps as the APK keeps it.
 *
 * `crash-journal`: a crash's fingerprint read off a trace as `Throwable.stackTraceToString()` writes it, off a native
 * report and for an end the app could not catch; the journal's names, its cap, which entries are crashes, the last run
 * read off the diagnostic log and whether it owes an entry; and an entry as it is kept, `CrashJournal.decode` then
 * `CrashJournal.encode` (`ignoreUnknownKeys`, no defaults, no nulls, pretty), with every property of a full entry moved
 * to another value, to a value of the wrong type, to null and out. `OldDataTest` holds no older shape of an entry: the
 * journal came in Phase K with the shape it has.
 *
 * `crash-status`: a fingerprint's standing read off the release notes kept (`Fixes crash <id>`), and the notes kept as
 * `<data>/updates/notes.json` read, written and merged. A map is written as a list of pairs, so its order is in the file.
 *
 * Every trace, report and log here is made up; the frames name the app's own packages, which is what a fingerprint
 * reads, and the exceptions' classes are made up or the JDK's.
 */
internal object ParityCrash {
    fun lanes(): List<ParityLane> = listOf(journal(), status())

    private fun strs(xs: Iterable<String>): JsonArray = buildJsonArray { xs.forEach { add(JsonPrimitive(it)) } }

    private fun pairs(m: Map<String, String>): JsonArray =
        buildJsonArray { m.forEach { (k, v) -> add(buildJsonArray { add(JsonPrimitive(k)); add(JsonPrimitive(v)) }) } }

    private fun ordered(pairs: List<Pair<String, String>>): Map<String, String> = LinkedHashMap<String, String>().apply { pairs.forEach { put(it.first, it.second) } }

    private fun pairsIn(pairs: List<Pair<String, String>>): JsonArray =
        buildJsonArray { pairs.forEach { add(buildJsonArray { add(JsonPrimitive(it.first)); add(JsonPrimitive(it.second)) }) } }

    private fun print(p: CrashFingerprint.Print): JsonObject = buildJsonObject { put("key", p.key); put("id", p.id) }

    // ---- crash-journal --------------------------------------------------------------------------------------------

    /** `CrashJournalTest`'s trace: two of our frames, a library's, two more of ours, and a cause. */
    private fun trace(line: Int, anon: Int = 1, version: String = "1.2.16") =
        "java.lang.IllegalStateException: The deck has no main section ($version)\n" +
            "\tat com.kaiharimoto.neue.builder.DeckPane.layout(DeckPane.kt:$line)\n" +
            "\tat com.kaiharimoto.neue.builder.DeckPane\$draw\$$anon.invoke(DeckPane.kt:${line + 40})\n" +
            "\tat androidx.compose.ui.node.LayoutNode.measure(LayoutNode.kt:999)\n" +
            "\tat com.kaiharimoto.mastertool.core.layout.DeckFitter.fit(DeckFitter.kt:${line * 2})\n" +
            "\tat com.kaiharimoto.mastertool.core.layout.DeckFitter.again(DeckFitter.kt:7)\n" +
            "Caused by: java.lang.ArithmeticException: / by zero\n" +
            "\tat com.kaiharimoto.mastertool.core.layout.Grid.cell(Grid.kt:${line + 3})\n" +
            "\t... 4 more"

    private val traces: List<Pair<String, String>> = listOf(
        "two versions, one" to trace(120, 1, "1.2.16"),
        "two versions, the other" to trace(131, 3, "1.2.17"),
        "another place" to trace(120).replace("DeckPane.layout", "DeckPane.measure"),
        "thrown in a library" to "made.up.WrappedFault: wrapped\n\tat java.base/java.util.concurrent.FutureTask.report(FutureTask.java:122)\nCaused by: made.up.DiskFault: disk full\n" +
            "\tat java.base/made.up.Out.write(Out.java:1)\n\tat com.kaiharimoto.neue.art.ArtLibrary.save(ArtLibrary.kt:88)",
        "none of ours anywhere" to "made.up.Fault: x\n\tat java.base/made.up.A.b(A.java:1)\nCaused by: made.up.Other: y\n\tat made.up.C.d(C.java:2)",
        "none of ours, and no cause" to "made.up.Fault: x\n\tat made.up.A.b(A.java:1)",
        "the cause is the same class" to "made.up.Fault: outer\n\tat com.kaiharimoto.a.B.c(B.kt:1)\nCaused by: made.up.Fault: inner\n\tat com.kaiharimoto.a.B.d(B.kt:2)",
        "four of ours, three kept" to "made.up.Fault\n\tat com.kaiharimoto.a.A.one(A.kt:1)\n\tat com.kaiharimoto.a.A.two(A.kt:2)\n\tat com.kaiharimoto.a.A.three(A.kt:3)\n\tat com.kaiharimoto.a.A.four(A.kt:4)",
        "a suppressed trace is not this crash's" to "made.up.Fault: x\n\tat made.up.A.b(A.java:1)\n\tSuppressed: made.up.Closing: y\n\t\tat com.kaiharimoto.a.Close.it(Close.kt:9)\n" +
            "\tat com.kaiharimoto.a.After.suppressed(After.kt:3)",
        "a cause after a suppressed one" to "made.up.Fault: x\n\tSuppressed: made.up.Closing: y\n\t\tat com.kaiharimoto.a.Close.it(Close.kt:9)\nCaused by: made.up.Root: z\n\tat com.kaiharimoto.a.Root.r(Root.kt:4)",
        "a class with no message" to "made.up.Fault\n\tat com.kaiharimoto.a.B.c(B.kt:1)",
        "a message with a colon" to "made.up.Fault: one: two\n\tat com.kaiharimoto.a.B.c(B.kt:1)",
        "words before the colon" to "made.up.Fault with words: x\n\tat com.kaiharimoto.a.B.c(B.kt:1)",
        "a colon with no space" to "made.up.Fault:x\n\tat com.kaiharimoto.a.B.c(B.kt:1)",
        "lambdas and anonymous classes" to "made.up.Fault: x\n\tat com.kaiharimoto.a.B\$1\$22.invoke(B.kt:10)\n\tat com.kaiharimoto.a.B.lambda\$3(B.kt:11)\n\tat com.kaiharimoto.a.B.m\$lambda\$0(B.kt:12)",
        "a dollar before a name" to "made.up.Fault: x\n\tat com.kaiharimoto.a.B\$Companion.of(B.kt:10)\n\tat com.kaiharimoto.a.B\$1a.of(B.kt:10)",
        "line numbers that are not where they end" to "made.up.Fault: x\n\tat com.kaiharimoto.a.B.c(B.kt:12:3)\n\tat com.kaiharimoto.a.B.d(B.kt:)\n\tat com.kaiharimoto.a.B.e(B.kt:12x)",
        "no line number" to "made.up.Fault: x\n\tat com.kaiharimoto.a.B.c(Native Method)\n\tat com.kaiharimoto.a.B.d(Unknown Source)",
        "digits of another script" to "made.up.Fault: x\n\tat com.kaiharimoto.a.B.c(B.kt:\u0661\u0662)\n\tat com.kaiharimoto.a.B\$\u0663.d(B.kt:4)",
        "not quite our package" to "made.up.Fault: x\n\tat com.kaiharimotox.a.B.c(B.kt:1)\n\tat com.kaiharimoto.B.d(B.kt:2)\n\tat Com.kaiharimoto.a.B.e(B.kt:3)",
        "frames before any class" to "\n\tat com.kaiharimoto.a.B.c(B.kt:1)\nCaused by: made.up.Root: z\n\tat com.kaiharimoto.a.Root.r(Root.kt:4)",
        "no first line at all" to "\nCaused by: made.up.Root",
        "nothing" to "",
        "blank" to "   \n\t",
        "frames with no class anywhere" to "\n\tat com.kaiharimoto.a.B.c(B.kt:1)",
        "a cause written without its space" to "made.up.Fault: x\nCaused by:made.up.Root\n\tat com.kaiharimoto.a.B.c(B.kt:1)",
        "a frame without its space" to "made.up.Fault: x\n\tat\tcom.kaiharimoto.a.B.c(B.kt:1)\n\tatcom.kaiharimoto.a.B.d(B.kt:2)\n\tat  com.kaiharimoto.a.B.e(B.kt:3)",
        "Windows line ends" to "made.up.Fault: x\r\n\tat com.kaiharimoto.a.B.c(B.kt:1)\r\nCaused by: made.up.Root: y\r\n\tat com.kaiharimoto.a.B.d(B.kt:2)\r\n",
        "old Mac line ends" to "made.up.Fault: x\r\tat com.kaiharimoto.a.B.c(B.kt:1)",
        "the JVM's spaces round the header" to "\u001c made.up.Fault: x\u001f\n\tat com.kaiharimoto.a.B.c(B.kt:1)",
        "a space the JVM does not trim" to "\u0085made.up.Fault: x\n\tat com.kaiharimoto.a.B.c(B.kt:1)",
        "a no-break space" to "\u00a0made.up.Fault\u00a0more: x\n\tat com.kaiharimoto.a.B.c(B.kt:1)",
        "words outside ASCII" to "made.up.Fehler\u00e4: \ud83d\ude00\n\tat com.kaiharimoto.a.B.\u00fcber(B.kt:1)",
        "a cause's frames are not the thrown one's" to "made.up.Fault: x\n\tat com.kaiharimoto.a.Top.t(Top.kt:1)\nCaused by: made.up.Mid: y\n\tat com.kaiharimoto.a.Mid.m(Mid.kt:2)\nCaused by: made.up.Root: z\n\tat com.kaiharimoto.a.Root.r(Root.kt:3)",
        "a cause with no frames of ours" to "made.up.Fault: x\n\tat made.up.A.b(A.java:1)\nCaused by: made.up.Mid: y\n\tat com.kaiharimoto.a.Mid.m(Mid.kt:2)\nCaused by: made.up.Root: z\n\tat made.up.R.r(R.java:3)",
    )

    private val reports: List<Pair<String, String>> = listOf(
        "the test's report" to "#\n# A fatal error has been detected by the made-up environment:\n#\n#  EXCEPTION_ACCESS_VIOLATION (0xc0000005) at pc=0x00007ff, pid=4242, tid=17\n" +
            "#\n# Problematic frame:\n# C  [skiko-windows-x64.dll+0x1a2b3c]  sk_draw+0x44\n",
        "the same at other offsets" to "#\n#  EXCEPTION_ACCESS_VIOLATION (0xc0000005) at pc=0x1\n#\n# Problematic frame:\n# C  [skiko-windows-x64.dll+0x999]  sk_draw+0x48\n",
        "a signal" to "#  SIGSEGV (0xb) at pc=0x0000, pid=1, tid=2\n# Problematic frame:\n# C  [libmadeup.so+0x10]  made_up+0x2\n",
        "a bus error" to "#  SIGBUS (0x7) at pc=0x0\n# Problematic frame:\n# V  [libjvm.so+0x1]",
        "an illegal instruction" to "#  SIGILL (0x4) at pc=0x0\n# Problematic frame:\n# J 12 c2 made.up.Hot.loop()V (9 bytes) @ 0x00007f+0x5c",
        "no problematic frame" to "#  SIGSEGV (0xb) at pc=0x0\n#\n# nothing more\n",
        "the frame is the last line" to "#  SIGSEGV (0xb)\n# Problematic frame:",
        "a signal said with one space" to "# SIGSEGV (0xb) at pc=0x0\n# Problematic frame:\n# C  [a.so+0x1]",
        "two spaces and nothing known" to "#  Out of memory (0xb)\n# Problematic frame:\n# C  [a.so+0x1]",
        "a signal with no bracket" to "#  SIGSEGV at the edge\n# Problematic frame:\n# C  [a.so+0x1]",
        "upper-case offsets stay" to "#  SIGSEGV (0xb)\n# Problematic frame:\n# C  [a.so+0X1A]  f+0xAbC",
        "tabs and runs of space" to "#  SIGSEGV (0xb)\n# Problematic frame:\n# C \t [a.so+0x1]\t\tf",
        "a space the pattern does not know" to "#  SIGSEGV (0xb)\n# Problematic frame:\n# C\u2003[a.so+0x1]\u2003\u2003f\u2003",
        "two problematic frames" to "#  SIGSEGV (0xb)\n# Problematic frame:\n# C  [first.so+0x1]\n# Problematic frame:\n# C  [second.so+0x1]",
        "a frame line without its mark" to "#  SIGSEGV (0xb)\n# Problematic frame:\nC  [a.so+0x1]",
        "the signal under the frame" to "# Problematic frame:\n# C  [a.so+0x1]\n#  SIGILL (0x4)",
        "Windows line ends" to "#  SIGSEGV (0xb)\r\n# Problematic frame:\r\n# C  [a.so+0x1]  f\r\n",
        "nothing" to "",
        "an offset alone" to "#  SIGSEGV (0xb)\n# Problematic frame:\n# +0x12",
    )

    /** A diagnostic log's lines: `yyyy-MM-dd HH:mm:ss`, two spaces, then what happened. */
    private const val DOT = "\u00b7"

    private val logs: List<Pair<String, String>> = listOf(
        "the test's log" to "2026-12-03 22:00:00  started $DOT Neue Master Tool 1.2.16 $DOT Windows 11\n2026-12-03 22:00:01  memory heap 300 of 4096 MB\n" +
            "2026-12-03 22:30:00  closed $DOT memory heap 310 of 4096 MB\n2026-12-04 01:00:00  started $DOT Neue Master Tool 1.2.16 $DOT Windows 11\n" +
            "2026-12-04 01:01:00  memory heap 900 of 4096 MB $DOT study: notes on chapter 4",
        "the test's log, closed" to "2026-12-04 01:00:00  started $DOT x\n2026-12-04 01:01:00  y\n2026-12-04 02:00:00  closed $DOT memory heap 1 of 2 MB",
        "nothing" to "",
        "no start" to "2026-12-04 01:00:00  memory\n2026-12-04 01:01:00  closed",
        "a start alone" to "2026-12-04 01:00:00  started $DOT x",
        "closed on the start's own line does not count" to "2026-12-04 01:00:00  started $DOT closed",
        "a word that begins with closed" to "2026-12-04 01:00:00  started $DOT x\n2026-12-04 01:01:00  closedown",
        "closed in the middle of a line" to "2026-12-04 01:00:00  started $DOT x\n2026-12-04 01:01:00  not closed",
        "blank lines are not lines" to "\n\n2026-12-04 01:00:00  started $DOT x\n   \n\t\n2026-12-04 01:01:00  y\n\n",
        "started without its dot" to "2026-12-04 01:00:00  started: x\n2026-12-04 01:01:00  y",
        "spaces after the stamp" to "2026-12-04 01:00:00     \tstarted $DOT x\n2026-12-04 01:01:00   \u001cclosed",
        "a short stamp" to "2026-12-04 1:00  started $DOT x\n2026-12-04 01:01:00  y",
        "a line shorter than the stamp" to "started $DOT x\n2026-12-04 01:00:00  started $DOT y\nshort",
        "a run of many lines" to (listOf("2026-12-04 01:00:00  started $DOT x") + (1..230).map { "2026-12-04 01:01:00  line $it" }).joinToString("\n"),
        "two starts, the last counts" to "2026-12-04 01:00:00  started $DOT a\n2026-12-04 02:00:00  started $DOT b\n2026-12-04 02:01:00  closed",
        "Windows line ends" to "2026-12-04 01:00:00  started $DOT x\r\n2026-12-04 01:01:00  closed\r\n",
        "words outside ASCII in the stamp" to "2026-12-04 \u00e9\u00e9:00:00  started $DOT x",
        "a pair split where the words begin" to "2026-12-04 01:00:00 \ud83d\ude00started $DOT x",
        "a tab for a space" to "2026-12-04 01:00:00\t\tstarted $DOT x",
        "spaces at the stamp's end" to "  2026-12-04 1:00:00  started $DOT x",
    )

    /** An entry with every property away from its default, all made up. */
    private val full = CrashEntry(
        kind = CrashEntry.CAUGHT, at = 1765000000000, version = "1.2.16", system = "Made-up app 1.2.16 $DOT made-up system",
        session = "2026-12-04 01:00:00", thread = "made-up-thread", headline = "made.up.Fault: made-up",
        trace = "made.up.Fault: made-up\n\tat com.kaiharimoto.a.B.c(B.kt:1)", fingerprint = "made.up.Fault @ com.kaiharimoto.a.B.c(B.kt)",
        id = "0123456789", page = "Builder", running = listOf("crew c1: made-up", "study: made-up"), log = listOf("line 1", "line 2"),
        report = "hs_err_pid1.log",
    )

    private val entryJson = Json

    private fun written(text: String): JsonElement = CrashJournal.decode(text)?.let { JsonPrimitive(CrashJournal.encode(it)) } ?: JsonNull

    private fun another(e: JsonElement): JsonElement = when {
        e is JsonArray -> buildJsonArray { add(JsonPrimitive("another")) }
        e is JsonPrimitive && e.isString -> JsonPrimitive("another")
        else -> JsonPrimitive(7)
    }

    private fun wrong(e: JsonElement): JsonElement = when {
        e is JsonArray -> JsonPrimitive("x")
        e is JsonPrimitive && e.isString -> JsonPrimitive(5)
        else -> JsonPrimitive("x")
    }

    private fun with(o: JsonObject, key: String, value: JsonElement?): String =
        JsonObject(LinkedHashMap<String, JsonElement>().apply { o.forEach { (k, v) -> if (k != key) put(k, v) else if (value != null) put(k, value) } }).toString()

    private fun journal(): ParityLane {
        val cases = mutableListOf<ParityCase>()
        fun case(name: String, input: JsonObject, expect: JsonElement) { cases += ParityCase(name, input, expect) }

        case("constants", buildJsonObject { put("op", "constants") }, buildJsonObject {
            put("FOLDER", CrashJournal.FOLDER); put("KEEP", CrashJournal.KEEP); put("KEEP_REPORTS", CrashJournal.KEEP_REPORTS)
            put("LOG_LINES", CrashJournal.LOG_LINES); put("CAUGHT", CrashEntry.CAUGHT); put("UNCLEAN", CrashEntry.UNCLEAN)
            put("NATIVE", CrashEntry.NATIVE); put("GUARD", CrashEntry.GUARD); put("FRAMES", CrashFingerprint.FRAMES); put("OURS", CrashFingerprint.OURS)
        })

        // Fingerprints.
        for ((name, t) in traces) {
            case("trace: $name", buildJsonObject { put("op", "ofTrace"); put("trace", t) }, ParityJson.outcome { print(CrashFingerprint.ofTrace(t)) })
        }
        for ((name, r) in reports) {
            case("native: $name", buildJsonObject { put("op", "ofNative"); put("report", r) }, print(CrashFingerprint.ofNative(r)))
        }
        case("unclean", buildJsonObject { put("op", "unclean") }, print(CrashFingerprint.UNCLEAN))
        for (key in listOf("", "a", "made.up.Fault @ com.kaiharimoto.a.B.c(B.kt)", "\u00fcber \ud83d\ude00", "x\u0000y")) {
            case("of: ${key.length} units, ${key.take(8)}", buildJsonObject { put("op", "of"); put("key", key) }, print(CrashFingerprint.of(key)))
        }

        // The last run, and whether it owes an entry.
        for ((name, log) in logs) {
            val last = CrashJournal.lastRun(log)
            case("last run: $name", buildJsonObject { put("op", "lastRun"); put("log", log) }, last?.let {
                buildJsonObject { put("session", it.session); put("closed", it.closed); put("lines", strs(it.lines)) }
            } ?: JsonNull)
            for ((sname, sessions) in listOf("none covers it" to emptySet(), "one covers it" to setOf(last?.session ?: "x"), "another covers" to setOf("2026-01-01 00:00:00"))) {
                case("owes: $name, $sname", buildJsonObject { put("op", "owesUnclean"); put("log", log); put("sessions", strs(sessions)) },
                    JsonPrimitive(CrashJournal.owesUnclean(last, sessions)))
            }
        }
        case("owes: no log", buildJsonObject { put("op", "owesUnclean"); put("log", JsonNull); put("sessions", strs(emptyList())) }, JsonPrimitive(CrashJournal.owesUnclean(null, emptySet())))

        // Names, the cap and the crashes among the entries.
        for ((name, taken) in listOf(
            "nothing taken" to emptySet(), "the first taken" to setOf("20261204-010203.json"),
            "the first two taken" to setOf("20261204-010203.json", "20261204-010203-2.json"),
            "a later one taken, not the second" to setOf("20261204-010203.json", "20261204-010203-3.json"),
            "others taken" to setOf("20261204-010204.json"),
        )) {
            case("name: $name", buildJsonObject { put("op", "name"); put("stamp", "20261204-010203"); put("taken", strs(taken)) },
                JsonPrimitive(CrashJournal.name("20261204-010203") { it in taken }))
        }
        case("name: an odd stamp", buildJsonObject { put("op", "name"); put("stamp", ""); put("taken", strs(listOf(".json"))) }, JsonPrimitive(CrashJournal.name("") { it == ".json" }))
        val names = listOf(
            "20261204-010203.json", "a.json", "1.JSON", "1.json ", ".json", "\u0663.json", "\u00b2.json", "\ud835\udfce.json", "\uff11.json", "9", "9.json.bak", "0.json",
            "hs_err_pid4.log", "notes.txt", "20261204-010203-2.json",
        )
        case("is an entry", buildJsonObject { put("op", "isEntry"); put("names", strs(names)) }, buildJsonArray { names.forEach { add(JsonPrimitive(CrashJournal.isEntry(it))) } })
        val many = (1..205).map { "202612${(1 + it / 100).toString().padStart(2, '0')}-${it.toString().padStart(6, '0')}.json" } +
            (1..25).map { "hs_err_pid$it.log" } + "notes.txt"
        case("overflow: the test's folder", buildJsonObject { put("op", "overflow"); put("names", strs(many)) }, strs(CrashJournal.overflow(many)))
        val odd = listOf("9.json", "10.json", "\uff11.json", "\ud83d\ude00x", "1\ue000.json", "1\ud83d\ude00.json", "hs_errx", "hs_err", "HS_ERR_pid1.log", "hs_err_pid9.log") +
            (1..200).map { "5${it.toString().padStart(4, '0')}.json" }
        case("overflow: an odd folder", buildJsonObject { put("op", "overflow"); put("names", strs(odd)) }, strs(CrashJournal.overflow(odd)))
        val reportsOnly = (1..23).map { if (it % 2 == 0) "hs_err$it" else "hs_err_pid$it.log" } + "hs_er_pid1.log" + "Hs_err_pid2.log"
        case("overflow: reports of every name", buildJsonObject { put("op", "overflow"); put("names", strs(reportsOnly)) }, strs(CrashJournal.overflow(reportsOnly)))
        case("overflow: within the cap", buildJsonObject { put("op", "overflow"); put("names", strs(listOf("1.json", "hs_err_1"))) }, strs(CrashJournal.overflow(listOf("1.json", "hs_err_1"))))
        val kinds = listOf(CrashEntry.CAUGHT, CrashEntry.GUARD, "Guard", "", CrashEntry.NATIVE, "guard ", CrashEntry.UNCLEAN, CrashEntry.GUARD)
        case("crashes", buildJsonObject { put("op", "crashes"); put("kinds", strs(kinds)) },
            buildJsonArray { CrashJournal.crashes(kinds.mapIndexed { i, k -> CrashEntry(k, i.toLong(), "1") }).forEach { add(JsonPrimitive(it.at)) } })

        // An entry as it is kept: its stored shape.
        case("properties", buildJsonObject { put("op", "properties") },
            buildJsonArray {
                val d = CrashEntry.serializer().descriptor
                for (i in 0 until d.elementsCount) add(buildJsonArray { add(JsonPrimitive(d.getElementName(i))); add(JsonPrimitive(d.isElementOptional(i))) })
            })
        fun read(name: String, text: String) = case("entry: $name", buildJsonObject { put("op", "entry"); put("text", text) }, buildJsonObject { put("written", written(text)) })
        val fullText = CrashJournal.encode(full)
        read("everything set", fullText)
        read("the least", """{"kind":"caught","at":1,"version":"1.0.0"}""")
        read("a guard's", """{"kind":"guard","at":2,"version":"1.2.16","headline":"Memory high"}""")
        read("unclean, as the desk writes it", CrashJournal.encode(CrashEntry(kind = CrashEntry.UNCLEAN, at = 3, version = "1.2.15", system = "s", session = "2026-12-04 01:00:00",
            headline = "The launch of 2026-12-04 01:00:00 ended without \"closed\": the system ended it, or it crashed in native code.",
            fingerprint = CrashFingerprint.UNCLEAN.key, id = CrashFingerprint.UNCLEAN.id, log = listOf("a", "b"))))
        read("a later build's keys", """{"kind":"caught","at":1,"version":"1","later":{"a":[1,null]},"more":[true],"x":"y"}""")
        read("the keys in another order", """{"version":"1","log":["l"],"at":9,"kind":"native","report":"r"}""")
        read("a key twice", """{"kind":"caught","at":1,"version":"1","kind":"native"}""")
        read("a key twice, the first wrong", """{"kind":5,"at":1,"version":"1","kind":"native"}""")
        read("a quoted time", """{"kind":"caught","at":"5","version":"1"}""")
        read("a time with a point", """{"kind":"caught","at":5.0,"version":"1"}""")
        read("a time with an exponent", """{"kind":"caught","at":2e3,"version":"1"}""")
        read("a time past a Long", """{"kind":"caught","at":9223372036854775808,"version":"1"}""")
        read("the least time", """{"kind":"caught","at":-9223372036854775808,"version":"1"}""")
        read("a word for a time", """{"kind":"caught","at":soon,"version":"1"}""")
        read("a word for a text", """{"kind":caught,"at":1,"version":"1"}""")
        read("a number for a text", """{"kind":"caught","at":1,"version":1.5}""")
        read("true for a text", """{"kind":"caught","at":1,"version":true}""")
        read("a list's null", """{"kind":"caught","at":1,"version":"1","log":["a",null]}""")
        read("an empty list", """{"kind":"caught","at":1,"version":"1","running":[]}""")
        read("empty words", """{"kind":"","at":0,"version":"","system":""}""")
        read("escapes", """{"kind":"caught","at":1,"version":"1","trace":"a\tb\nc\u0000d\u2028e\\\"f\/g","headline":"\ud83d\ude00\u00e9"}""")
        read("a trailing comma", """{"kind":"caught","at":1,"version":"1",}""")
        read("spaces round it", "  \n{\"kind\":\"caught\",\"at\":1,\"version\":\"1\"}\n\t ")
        read("an empty object", "{}")
        read("a list", "[]")
        read("null", "null")
        read("not JSON", "not json")
        read("nothing", "")
        read("two values", """{"kind":"caught","at":1,"version":"1"}{}""")
        read("pretty, as written", CrashJournal.encode(CrashEntry("native", 4, "1", report = "hs_err_pid9.log", trace = "#\n# Problematic frame:")))
        // Every property of the full entry moved: to another value, to the wrong type, to null, and out.
        val fullObject = entryJson.parseToJsonElement(fullText).jsonObject
        ParityStir.documents("crashes", listOf(fullText)).forEachIndexed { i, t -> read("shaken ${i + 1}", t) }
        for ((key, value) in fullObject) {
            read("$key: another", with(fullObject, key, another(value)))
            read("$key: the wrong type", with(fullObject, key, wrong(value)))
            read("$key: null", with(fullObject, key, JsonNull))
            read("$key: out", with(fullObject, key, null))
        }
        return ParityLane("crash-journal", "com.kaiharimoto.mastertool.core.crash.CrashJournal", cases)
    }

    // ---- crash-status ---------------------------------------------------------------------------------------------

    private fun status(): ParityLane {
        val cases = mutableListOf<ParityCase>()
        fun case(name: String, input: JsonObject, expect: JsonElement) { cases += ParityCase(name, input, expect) }
        case("constants", buildJsonObject { put("op", "constants") }, buildJsonObject { put("PHRASE", CrashStatus.PHRASE); put("PATH", ReleaseNotesBook.PATH) })

        val p = CrashFingerprint.ofTrace(trace(120))
        fun of(name: String, id: String, key: String, seen: List<String>, notes: List<Pair<String, String>>) = case(
            "of: $name",
            buildJsonObject { put("op", "of"); put("id", id); put("key", key); put("seen", strs(seen)); put("notes", pairsIn(notes)) },
            ParityJson.outcome { JsonPrimitive(CrashStatus.of(id, key, seen, ordered(notes))) },
        )
        val notes = listOf("1.2.17" to "- Fixed the deck pane.\n- Fixes crash ${p.id}.", "1.2.18" to "- Nothing about crashes.")
        of("no notes", p.id, p.key, listOf("1.2.16"), emptyList())
        of("fixed", p.id, p.key, listOf("1.2.15", "1.2.16"), notes)
        of("back", p.id, p.key, listOf("1.2.16", "1.2.18"), notes)
        of("in backticks", p.id, p.key, listOf("1.2.16"), listOf("1.2.17" to "Fixes crash `${p.id}`"))
        of("another crash", "other12345", "x", listOf("1.2.16"), notes)
        of("named by its key", "zzzzzzzzzz", p.key, listOf("1.2.16"), listOf("1.3.0" to "Fixes crash ${p.key} at last."))
        of("the earliest release that fixes it", "abc", "k", listOf("1.0.0"), listOf("1.4.0" to "Fixes crash abc", "1.3.0" to "Fixes crash abc", "1.3.5" to "Fixes crash abc"))
        of("seen again on the release that fixed it", "abc", "k", listOf("1.3.0"), listOf("1.3.0" to "Fixes crash abc"))
        of("seen on two later releases", "abc", "k", listOf("1.5.0", "1.4.0", "1.3.9"), listOf("1.3.0" to "Fixes crash abc"))
        of("seen as 1.3, the fix 1.3.0", "abc", "k", listOf("1.3"), listOf("1.3.0" to "Fixes crash abc"))
        of("two fixes that compare equal, 1.3 first", "abc", "k", listOf("1.0"), listOf("1.3" to "Fixes crash abc", "1.3.0" to "Fixes crash abc"))
        of("two fixes that compare equal, 1.3.0 first", "abc", "k", listOf("1.0"), listOf("1.3.0" to "Fixes crash abc", "1.3" to "Fixes crash abc"))
        of("two sightings that compare equal", "abc", "k", listOf("1.4.0", "1.4"), listOf("1.3" to "Fixes crash abc"))
        of("a pre-release before its release", "abc", "k", listOf("1.3.0-beta"), listOf("1.3.0" to "Fixes crash abc"))
        of("a pre-release that fixes it", "abc", "k", listOf("1.3.0"), listOf("1.3.0-beta" to "Fixes crash abc"))
        of("a version written with its v", "abc", "k", listOf("v1.4.0"), listOf("v1.3.0" to "Fixes crash abc"))
        of("notes of a version that does not read", "abc", "k", listOf("1.4.0"), listOf("next" to "Fixes crash abc", "" to "Fixes crash abc"))
        of("seen on versions that do not read", "abc", "k", listOf("next", "", "3ds-v9.0.0"), listOf("1.3.0" to "Fixes crash abc"))
        of("a version past an Int that fixes it", "abc", "k", listOf("1.0"), listOf("1.99999999999" to "Fixes crash abc"))
        of("a version past an Int that does not fix it", "abc", "k", listOf("1.0"), listOf("1.99999999999" to "Nothing", "1.3" to "Fixes crash abc"))
        of("seen past an Int", "abc", "k", listOf("2.99999999999"), listOf("1.3" to "Fixes crash abc"))
        of("seen past an Int, and nothing fixed", "abc", "k", listOf("2.99999999999"), emptyList())
        of("in capitals", "abc", "k", listOf("1.0"), listOf("1.3" to "FIXES CRASH abc"))
        of("a long s", "abc", "k", listOf("1.0"), listOf("1.3" to "Fixe\u017f crash abc"))
        of("a dotless i", "abc", "k", listOf("1.0"), listOf("1.3" to "F\u0131xes crash abc"))
        of("a Kelvin sign is not a k", "abc", "k", listOf("1.0"), listOf("1.3" to "Fixes crash \u212abc"))
        of("its id in another case", "abc", "k", listOf("1.0"), listOf("1.3" to "Fixes crash ABC"))
        of("a phrase with no space after it", "abc", "k", listOf("1.0"), listOf("1.3" to "Fixes crashabc"))
        of("a phrase with two spaces after it", "abc", "k", listOf("1.0"), listOf("1.3" to "Fixes crash  abc"))
        of("marks round it", "abc", "k", listOf("1.0"), listOf("1.3" to "* Fixes crash  `**abc**`. "))
        of("marks inside it", "abc", "k", listOf("1.0"), listOf("1.3" to "Fixes crash a`bc"))
        of("its id longer in the notes", "abc", "k", listOf("1.0"), listOf("1.3" to "Fixes crash abcdef and more"))
        of("its id shorter in the notes", "abcdef", "k", listOf("1.0"), listOf("1.3" to "Fixes crash abc"))
        of("an empty id", "", "k", listOf("1.0"), listOf("1.3" to "Fixes crash whatever"))
        of("an empty id and no phrase", "", "", listOf("1.0"), listOf("1.3" to "Nothing"))
        of("the phrase at the end", "abc", "k", listOf("1.0"), listOf("1.3" to "Fixes crash "))
        of("the phrase twice, the first another's", "abc", "k", listOf("1.0"), listOf("1.3" to "Fixes crash zzz, Fixes crash abc"))
        of("on its own line", "abc", "k", listOf("1.0"), listOf("1.3" to "Fixes crash zzz\r\nFixes crash abc"))
        of("on a line after a lone return", "abc", "k", listOf("1.0"), listOf("1.3" to "Fixes crash zzz\rFixes crash abc"))
        of("its words outside ASCII", "\u00fcber", "k", listOf("1.0"), listOf("1.3" to "Fixes crash \u00fcber"))
        of("an emoji before the phrase", "abc", "k", listOf("1.0"), listOf("1.3" to "\ud83d\ude00 Fixes crash abc"))
        of("the JVM's spaces round the id", "abc", "k", listOf("1.0"), listOf("1.3" to "Fixes crash \u001cabc"))

        // The notes kept.
        fun decode(name: String, text: String?) = case("decode: $name", buildJsonObject { put("op", "notesDecode"); put("text", text?.let(::JsonPrimitive) ?: JsonNull) },
            pairs(ReleaseNotesBook.decode(text)))
        decode("none", null)
        decode("not JSON", "not json")
        decode("an empty object", "{}")
        decode("two releases", """{"1.2.16":"old","1.2.17":"new"}""")
        decode("as written", ReleaseNotesBook.encode(ordered(listOf("1.2.17" to "b", "1.2.16" to "a"))))
        decode("a key twice", """{"1.2.16":"old","1.2.17":"x","1.2.16":"newer"}""")
        decode("a number for notes", """{"1.2.16":5}""")
        decode("null for notes", """{"1.2.16":null}""")
        decode("a list", "[]")
        decode("a later build's shape", """{"1.2.16":{"notes":"x"}}""")
        decode("escapes and wide words", """{"\ud83d\ude00":"\u00e9\n\t","a\u0000":""}""")
        decode("a trailing comma", """{"1":"a",}""")
        decode("an unquoted key", """{a:"b"}""")
        fun encode(name: String, notes: List<Pair<String, String>>) =
            case("encode: $name", buildJsonObject { put("op", "notesEncode"); put("notes", pairsIn(notes)) }, JsonPrimitive(ReleaseNotesBook.encode(ordered(notes))))
        encode("nothing", emptyList())
        encode("one", listOf("1.2.16" to "x"))
        encode("in another order", listOf("1.2.9" to "nine", "1.2.10" to "ten", "1.10.0" to "x", "1.2.16" to "y"))
        encode("by UTF-16 units", listOf("\ue000" to "a", "\ud83d\ude00" to "b", "z" to "c", "\u00e9" to "d", "" to "e"))
        encode("words that need escapes", listOf("a\"b" to "line\nline\t\u0001\u007f\u2028", "k" to "\ud83d\ude00"))
        fun merge(name: String, old: List<Pair<String, String>>, fresh: List<Pair<String, String>>) =
            case("merge: $name", buildJsonObject { put("op", "notesMerge"); put("old", pairsIn(old)); put("fresh", pairsIn(fresh)) },
                pairs(ReleaseNotesBook.merge(ordered(old), ordered(fresh))))
        merge("the test's", listOf("1.2.16" to "old"), listOf("1.2.17" to "new"))
        merge("a fresh note over an old one keeps its place", listOf("a" to "1", "b" to "2", "c" to "3"), listOf("d" to "4", "b" to "two"))
        merge("nothing fresh", listOf("a" to "1"), emptyList())
        merge("nothing old", emptyList(), listOf("b" to "2", "a" to "1"))
        return ParityLane("crash-status", "com.kaiharimoto.mastertool.core.crash.CrashStatus", cases)
    }
}

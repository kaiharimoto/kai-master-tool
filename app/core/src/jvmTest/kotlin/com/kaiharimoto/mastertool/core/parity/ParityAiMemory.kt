package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.OperatorWords
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Recall
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.TuneIntensity
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.GuideBudget
import com.kaiharimoto.mastertool.core.ai.memory.GuideRewrite
import com.kaiharimoto.mastertool.core.ai.memory.MemoryBudget
import com.kaiharimoto.mastertool.core.ai.memory.MemoryChange
import com.kaiharimoto.mastertool.core.ai.memory.MemoryDoc
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.memory.MemoryQuery
import com.kaiharimoto.mastertool.core.ai.memory.MemoryReview
import com.kaiharimoto.mastertool.core.ai.memory.MemoryScope
import com.kaiharimoto.mastertool.core.ai.memory.MemoryWrite
import com.kaiharimoto.mastertool.core.ai.memory.Persona
import com.kaiharimoto.mastertool.core.ai.memory.ProfileCoverage
import com.kaiharimoto.mastertool.core.ai.report.SessionReport
import com.kaiharimoto.mastertool.core.duel.ai.AiCue
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.web.WebEntry
import com.kaiharimoto.mastertool.core.web.WebLibrary
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.1b, `ai-memory`: Ai's memory. Its files read and written entry by entry (`AiMemory`), what of them goes in front of
 * the model (`MemoryBudget`), a file read a part at a time and every file searched (`MemoryQuery`), the conversations'
 * own past searched (`Recall`, with `\p{L}` and `\p{N}` over every code point), whose notes are in scope
 * (`MemoryScope`), what changed for the person to keep (`MemoryReview`), the voice (`Persona`), the profile's coverage
 * (`ProfileCoverage`), a Fine Tuning run's room (`GuideBudget`, `GuideRewrite`) and `TuneIntensity`. Every memory file,
 * entry, conversation, deck and web is made up; the voice is the app's own words.
 */
internal object ParityAiMemory {
    fun lanes(): List<ParityLane> = listOf(memory())

    private fun strs(xs: Iterable<String>): JsonArray = buildJsonArray { xs.forEach { add(JsonPrimitive(it)) } }

    private fun opt(x: String?): JsonElement = x?.let { JsonPrimitive(it) } ?: JsonNull

    private fun near(x: Double): JsonObject = buildJsonObject { put("near", java.lang.Long.toHexString(x.toBits()).padStart(16, '0')) }

    private fun doc(d: MemoryDoc): JsonObject = buildJsonObject { put("preamble", strs(d.preamble)); put("entries", strs(d.entries)); put("used", d.used); put("render", d.render()) }

    private fun write(w: MemoryWrite): JsonObject = when (w) {
        is MemoryWrite.Done -> buildJsonObject { put("done", doc(w.doc)); put("message", w.message) }
        is MemoryWrite.Refused -> buildJsonObject { put("refused", w.message) }
    }

    private val files = listOf(
        "",
        "# Notes on Deck A\n\nA note at the top.\n\n- Lines: open with card one\n- Card roles: [[Card Two]] is the starter\n  and it searches\n* Matchups: vs Deck B go second\n\nwords after\n- \n-x\n",
        "- one\n- two\n\t continued by a tab\n   - three\n- four  \n",
        "no entries\n\njust words\n\n\n",
        "- **Goals:** win the event\n- **Game plan**: grind\n- Sources: a video\n- notes: unknown label\n- Plan: x\n- A very long label that runs past: x\n- :empty label\n- Combos:\n",
        "\r\n- crlf one\r\n- crlf two\r\n",
    )

    private val made = MemoryDoc(listOf("# Notes"), listOf("Lines: open with card one", "Card roles: card two starts", "Weak points: floodgates", "Notes on the side"))

    private fun memory(): ParityLane {
        val cases = ArrayList<ParityCase>()
        cases += ParityCase("kinds", buildJsonObject { put("op", "kinds") }, buildJsonArray {
            MemoryKind.entries.forEach { k ->
                add(buildJsonObject {
                    put("name", k.name); put("file", k.file); put("limit", k.limit); put("title", k.title); put("entryLimit", k.entryLimit)
                    put("bounded", k.bounded); put("path", AiMemory.path(k, "deck 1")); put("pathNull", AiMemory.path(k)); put("titled", AiMemory.title(k, "Deck A"))
                    put("room", buildJsonArray { val r = MemoryBudget.room(k); add(ParityJson.double(r.share)); add(JsonPrimitive(r.floor)); add(JsonPrimitive(r.ceiling)) })
                    put("chars", buildJsonArray { listOf(-1, 0, 1, 8_000, 32_000, 128_000, 200_000, 400_000, 1_000_000, Int.MAX_VALUE).forEach { add(JsonPrimitive(MemoryBudget.chars(k, it))) } })
                })
            }
        })
        for ((i, f) in (files + ParityStir.texts("memory", files, listOf("- ", "\n", "\n\n", "# ", "\n- ", "  ", "* ", "\r\n", "<!--", "-->", ": "))).withIndex()) {
            cases += ParityCase("parse $i", buildJsonObject { put("op", "parse"); put("text", f) }, buildJsonObject {
                put("doc", doc(AiMemory.parse(f))); put("hasEntries", AiMemory.hasEntries(f))
            })
        }
        cases += ParityCase("hasEntries null", buildJsonObject { put("op", "hasEntriesNull") }, JsonPrimitive(AiMemory.hasEntries(null)))
        cases += ParityCase("blank", buildJsonObject { put("op", "blank") }, doc(MemoryDoc.blank("Deck A")))
        val adds = listOf(
            Triple("a new note", MemoryKind.DECK.limit, MemoryKind.DECK.entryLimit), Triple("  - spaced\n  over lines  ", MemoryKind.DECK.limit, MemoryKind.DECK.entryLimit),
            Triple("", MemoryKind.DECK.limit, MemoryKind.DECK.entryLimit), Triple("- ", MemoryKind.DECK.limit, MemoryKind.DECK.entryLimit),
            Triple("LINES: OPEN WITH CARD ONE", MemoryKind.DECK.limit, MemoryKind.DECK.entryLimit), Triple("x".repeat(20), MemoryKind.DECK.limit, 10),
            Triple("x".repeat(10), MemoryKind.DECK.limit, 10), Triple("one more", 80, 40), Triple("one more", 120, 60), Triple("\ud83c\udccf".repeat(6), 200, 11),
        )
        for ((t, limit, entry) in adds) {
            cases += ParityCase("add \"$t\" $limit $entry", buildJsonObject { put("op", "add"); put("text", t); put("limit", limit); put("entryLimit", entry) }, write(AiMemory.add(made, t, limit, entry)))
        }
        val replaces = listOf(
            Triple("card one", "Lines: open with card three", 1000), Triple("CARD", "x", 1000), Triple("nothing here", "x", 1000), Triple("- floodgates", "Weak points: nothing", 1000),
            Triple("floodgates", "", 1000), Triple("   ", "x", 1000), Triple("side", "y".repeat(30), 20), Triple("side", "much longer words", 80), Triple("\u0130stanbul", "x", 1000),
        )
        for ((old, new, limit) in replaces) {
            cases += ParityCase("replace \"$old\" \"$new\" $limit", buildJsonObject { put("op", "replace"); put("old", old); put("new", new); put("limit", limit) }, write(AiMemory.replace(made, old, new, limit, limit / 2)))
        }
        for (old in listOf("card two", "o", "absent", "- Weak", "")) {
            cases += ParityCase("remove \"$old\"", buildJsonObject { put("op", "remove"); put("old", old) }, write(AiMemory.remove(made, old)))
        }
        cases += ParityCase("remove from nothing", buildJsonObject { put("op", "removeEmpty") }, write(AiMemory.remove(MemoryDoc(emptyList(), emptyList()), "x")))
        val web = MemoryDoc(listOf("# Web"), listOf("[Deck A] Lines: old", "shared note"))
        cases += ParityCase("fold", buildJsonObject { put("op", "fold") }, doc(AiMemory.fold(web, MemoryDoc(emptyList(), listOf("Lines: old", "LINES: OLD", "new one", "new one")), "Deck A")))
        // The budget: a guide of made-up entries picked within budgets, by words and names.
        val guide = (1..30).map { i ->
            val label = listOf("Goals", "Lines", "Notes", "Card roles", "Sources", "Matchups", "Open questions", "plan", "Unknown thing", "combo")[i % 10]
            "$label: entry $i about ${listOf("searching", "the graveyard", "deck b", "floodgates", "going second")[i % 5]}" + " words".repeat(i % 7)
        } + listOf("[Deck B] a note on deck b", "no label at all, deck c", "Lines: Going Second with Card One", "Lines: a", "b")
        val focuses = listOf(
            MemoryBudget.Focus(), MemoryBudget.Focus("how do we beat the graveyard going second"), MemoryBudget.Focus("", listOf("Deck B", " deck c ", "x")),
            MemoryBudget.Focus("searching searching entry", listOf("deck b")),
        )
        for ((fi, focus) in focuses.withIndex()) {
            for (kind in listOf(MemoryKind.GUIDE, MemoryKind.DECK)) {
                cases += ParityCase("scores $fi $kind", buildJsonObject { put("op", "scores"); put("focus", fi); put("kind", kind.name) },
                    buildJsonArray { MemoryBudget.scores(guide, focus, kind).forEach { add(near(it)) } })
                for (budget in listOf(100_000, 900, 500, 300, 40)) {
                    val shown = MemoryBudget.pick(guide, budget, focus, kind, "guide")
                    cases += ParityCase("pick $fi $kind $budget", buildJsonObject { put("op", "pick"); put("focus", fi); put("kind", kind.name); put("budget", budget) }, buildJsonObject {
                        put("indices", buildJsonArray { shown.indices.forEach { add(JsonPrimitive(it)) } }); put("total", shown.total)
                        put("shownChars", shown.shownChars); put("totalChars", shown.totalChars); put("index", opt(shown.index)); put("complete", shown.complete)
                        put("lines", shown.lines())
                    })
                }
            }
        }
        // Two entries that weigh the same: Lines first of four (4.0 + 1/4) and Card roles third (3.5 + 3/4). One fits.
        val tied = listOf("Lines", "Sources", "Card roles", "Sources").mapIndexed { i, l -> "$l: tied ${i + 1} " + "word ".repeat(20) }
        for (budget in listOf(250, 400)) {
            val shown = MemoryBudget.pick(tied, budget, MemoryBudget.Focus(), MemoryKind.GUIDE, "guide")
            cases += ParityCase("pick tied $budget", buildJsonObject { put("op", "pickTied"); put("budget", budget) }, buildJsonObject {
                put("indices", buildJsonArray { shown.indices.forEach { add(JsonPrimitive(it)) } }); put("shownChars", shown.shownChars)
            })
        }
        for (kind in MemoryKind.entries) {
            cases += ParityCase("indexLine $kind", buildJsonObject { put("op", "indexLine"); put("kind", kind.name) }, strs(listOf(
                MemoryBudget.indexLine(guide.take(12), 40, kind, "deck"), MemoryBudget.indexLine(emptyList(), 0, kind, "web"),
                MemoryBudget.indexLine(listOf("x: one", "[y]: two", "http://a: b", "**Lines:** z"), 4, kind, "agent"),
            )))
        }
        cases += ParityCase("grouped", buildJsonObject { put("op", "grouped") }, strs(listOf(0, 7, 999, 1000, 20000, 1234567, -1, -123, -1234, Int.MAX_VALUE, Int.MIN_VALUE).map { MemoryBudget.grouped(it) }))
        cases += ParityCase("constants", buildJsonObject { put("op", "constants") }, buildJsonObject {
            put("INDEX_MARK", MemoryBudget.INDEX_MARK); put("DEFAULT_WINDOW", MemoryBudget.DEFAULT_WINDOW); put("PAGE", MemoryQuery.PAGE)
            put("NEXT_RUN", GuideBudget.NEXT_RUN); put("DEFAULT_NAME", Persona.DEFAULT_NAME); put("FILE", Persona.FILE)
            put("sections", strs(ProfileCoverage.SECTIONS))
        })
        // Reading a file by a query, a label or a range.
        val queries = listOf("", "graveyard", "the and of", "going second", "Deck B", "searching floodgates going", "it", "x", "\u0130stanbul", "card-one")
        for (q in queries + ParityStir.texts("terms", queries, listOf(" ", "the", "-", "going", "\"", ",", "decks", "s", "ing"))) {
            cases += ParityCase("terms \"$q\"", buildJsonObject { put("op", "terms"); put("text", q) }, buildJsonObject {
                put("terms", strs(MemoryQuery.terms(q))); put("words", strs(Recall.words(q)))
                put("matches", buildJsonArray { MemoryQuery.matches(guide, q).forEach { m -> add(buildJsonArray { add(JsonPrimitive(m.number)); add(JsonPrimitive(m.found)); add(ParityJson.double(m.score)) }) } })
            })
        }
        val labelled = listOf("Lines: a", "**Lines:** b", "lines: c", "Combos: d", "Unknown: e", "[x]: f", "see http://x: g", "no colon here", ": empty", "A label of twenty-five ch: x", "Notes: h", "**Bold**: i", "Goals                      : padded")
        cases += ParityCase("labels", buildJsonObject { put("op", "labels") }, buildJsonObject {
            put("of", buildJsonArray { labelled.forEach { add(opt(MemoryQuery.labelOf(it))) } })
            put("has", buildJsonArray {
                for (e in labelled) for (l in listOf("Lines", "lines:", "combo", "Notes", "Unknown", " ", "Bold")) add(JsonPrimitive(MemoryQuery.hasLabel(e, l)))
            })
        })
        val full = MemoryDoc(listOf("# Guide"), guide)
        val reads = listOf<List<Any?>>(
            listOf(null, null, null, null, MemoryQuery.PAGE), listOf("graveyard", null, null, null, MemoryQuery.PAGE), listOf("graveyard", "Lines", null, null, MemoryQuery.PAGE),
            listOf("nothing matches", null, null, null, MemoryQuery.PAGE), listOf("nothing matches", "Lines", null, null, MemoryQuery.PAGE), listOf(null, "Lines", null, null, MemoryQuery.PAGE),
            listOf(null, "Lines", 10, 2, MemoryQuery.PAGE), listOf(null, "No such", null, null, MemoryQuery.PAGE), listOf(null, null, 5, 3, MemoryQuery.PAGE), listOf(null, null, 40, null, MemoryQuery.PAGE),
            listOf(null, null, -3, 0, MemoryQuery.PAGE), listOf(null, null, null, null, 600), listOf("graveyard", null, null, null, 500), listOf(null, "Lines", null, null, 400),
            listOf("  ", "  ", 2, null, MemoryQuery.PAGE), listOf("going second", null, 20, 1, MemoryQuery.PAGE),
        )
        for ((i, r) in reads.withIndex()) {
            val text = MemoryQuery.read(full, "The guide", r[0] as String?, r[1] as String?, r[2] as Int?, r[3] as Int?, r[4] as Int)
            cases += ParityCase("read $i", buildJsonObject {
                put("op", "read"); put("query", opt(r[0] as String?)); put("label", opt(r[1] as String?)); put("from", (r[2] as Int?)?.let { JsonPrimitive(it) } ?: JsonNull)
                put("count", (r[3] as Int?)?.let { JsonPrimitive(it) } ?: JsonNull); put("page", r[4] as Int)
            }, JsonPrimitive(text))
        }
        cases += ParityCase("read an empty file", buildJsonObject { put("op", "readEmpty") }, JsonPrimitive(MemoryQuery.read(MemoryDoc(listOf("# x"), emptyList()), "Empty")))
        cases += ParityCase("read one long entry", buildJsonObject { put("op", "readLong") }, JsonPrimitive(MemoryQuery.read(MemoryDoc(emptyList(), listOf("w ".repeat(700) + "end", "short")), "Long", page = 900)))
        val searchFiles = linkedMapOf(
            "decks/a.md" to "- graveyard plan one\n- other\n- " + "pad ".repeat(150) + "graveyard far in a long entry " + "tail ".repeat(100),
            "MEMORY.md" to "- graveyard and going second\n- nothing\n",
            "webs/w.md" to "- going second only\n",
            // Two characters long in lower case: what is found stands further on there.
            "decks/b.md" to "- " + "\u0130".repeat(300) + " " + "pad ".repeat(60) + "\u0130lantern lantern " + "tail ".repeat(100),
        )
        for ((q, limit) in listOf("graveyard" to 12, "going second graveyard" to 12, "graveyard" to 1, "zzz" to 5, "" to 5, "lantern" to 5, "\u0130lantern" to 5)) {
            cases += ParityCase("search \"$q\" $limit", buildJsonObject { put("op", "search"); put("query", q); put("limit", limit) }, buildJsonArray {
                MemoryQuery.search(searchFiles, q, limit).forEach { h -> add(buildJsonObject { put("path", h.path); put("number", h.number); put("excerpt", h.excerpt); put("found", h.found) }) }
            })
        }
        recall(cases)
        scope(cases)
        review(cases)
        persona(cases)
        coverage(cases)
        guideWork(cases)
        return ParityLane("ai-memory", "com.kaiharimoto.mastertool.core.ai.memory.*, Recall, TuneIntensity", cases)
    }

    private fun recall(cases: MutableList<ParityCase>) {
        // \p{L} and \p{N} as Kotlin's regular expressions answer them, every code point but the surrogates, as ranges.
        for (cls in listOf("\\p{L}", "\\p{N}")) {
            val re = Regex(cls)
            cases += ParityCase("class $cls", buildJsonObject { put("op", "class"); put("class", cls) }, buildJsonArray {
                var start = -1
                for (cp in 0..0x110000) {
                    val inside = cp < 0x110000 && cp !in 0xD800..0xDFFF && re.matches(String(Character.toChars(cp)))
                    if (inside && start < 0) start = cp
                    if (!inside && start >= 0) { add(buildJsonArray { add(JsonPrimitive(start)); add(JsonPrimitive(cp - 1)) }); start = -1 }
                }
            })
        }
        val words = listOf(
            "", "a", "ab", "Going Second, again!", "it's 2nd", "\ud835\udc00bc d\ud835\udc00", "x\u00bdy 12", "\u00b2nd \u2163 v", "caf\u00e9 \u0130x", "a-b_c d.e", "\u0661\u0662 \uff11\uff12",
            "dup dup DUP", "\u0345e ab\u0307c", "under_score",
        )
        cases += ParityCase("recall words", buildJsonObject { put("op", "recallWords"); put("texts", strs(words)) }, buildJsonArray { words.forEach { add(strs(Recall.words(it))) } })
        val at = listOf(
            "with it" to "it", "flash ash" to "ash", "ashes ash" to "ash", "x\u00bdash" to "ash", "\u00b2ash" to "ash", "ash\ud835\udc00" to "ash", "" to "",
            "\u0301ash" to "ash", "ash_" to "ash", "2ash" to "ash", "ash ash" to "ash ash", "aaa" to "aa",
        )
        cases += ParityCase("recall wordAt", buildJsonObject { put("op", "wordAt"); put("pairs", buildJsonArray { at.forEach { (l, w) -> add(strs(listOf(l, w))) } }) },
            buildJsonArray { at.forEach { (l, w) -> add(JsonPrimitive(Recall.wordAt(l, w))) } })
        val sessions = listOf(
            AiSession("s1", title = "First", turns = listOf(
                ChatTurn(Role.USER, listOf(Part.Text("How do we beat the graveyard deck going second?")), 10),
                ChatTurn(Role.ASSISTANT, listOf(Part.Text("Going second, side in two cards against the graveyard.")), 20),
                ChatTurn(Role.USER, listOf(Part.ToolResult("t1", "card_info", "graveyard " + "x".repeat(400) + " going second end")), 30),
            )),
            AiSession("s2", title = "Second", turns = listOf(
                ChatTurn(Role.ASSISTANT, listOf(Part.Text("the graveyard plan")), 40),
                ChatTurn(Role.USER, listOf(Part.Text("graveyard\nline two\nGOING SECOND")), 40),
                ChatTurn(Role.USER, listOf(Part.ToolResult("t2", "card_info", "nothing", queued = listOf("queued graveyard words"))), 50),
                ChatTurn(Role.USER, listOf(Part.Text("\u0130".repeat(200) + " " + "x".repeat(150) + " a lantern " + "y ".repeat(200))), 60),
            )),
            AiSession("s3", title = "Third", turns = listOf(
                ChatTurn(Role.USER, listOf(Part.Text("Over to you: the kite is up.")), 70, by = AiCue.BY),
                ChatTurn(Role.USER, listOf(Part.Text(OperatorWords.led("look at the kite"))), 80, by = OperatorWords.BY),
                ChatTurn(Role.USER, listOf(Part.Text(OperatorWords.led("an older kite"))), 90),
                ChatTurn(Role.ASSISTANT, listOf(Part.Text("The kite is mine.")), 100),
                ChatTurn(Role.USER, listOf(Part.Text("My kite.")), 110),
                ChatTurn(Role.USER, listOf(Part.ToolResult("t3", "card_info", "a kite", queued = listOf("and a kite of mine"))), 120),
            )),
        )
        for ((q, limit) in listOf("graveyard going second" to 12, "graveyard" to 2, "zzz" to 12, "a" to 12, "GRAVEYARD going" to 12, "lantern" to 12, "kite" to 12)) {
            cases += ParityCase("recall search \"$q\" $limit", buildJsonObject {
                put("op", "recallSearch"); put("sessions", ParityAiSession.sessionJson.encodeToString(ListSerializer(AiSession.serializer()), sessions))
                put("query", q); put("limit", limit)
            }, buildJsonArray {
                Recall.search(sessions, q, limit).forEach { h ->
                    add(buildJsonObject { put("session", h.session); put("title", h.title); put("at", h.at); put("who", h.who.name); put("speaker", h.speaker); put("excerpt", h.excerpt); put("score", h.score) })
                }
            })
        }
    }

    private fun scope(cases: MutableList<ParityCase>) {
        val webs = WebLibrary(listOf(
            DeckWeb("w1", "Web One", entries = listOf(WebEntry("d1"), WebEntry("d2", mine = true))),
            DeckWeb("w2", "Web Two", entries = listOf(WebEntry("d2"))),
        ))
        val asked = listOf(
            listOf("BUILDER", "d1", "Deck One", null), listOf("BUILDER", "d3", "Deck Three", "w1"), listOf("FORMAT", "d3", "Deck Three", "w2"), listOf("SIDING", null, "", "w1"),
            listOf("PREP", "d2", "Deck Two", "gone"), listOf("FORMAT", null, "", null), listOf("BUILDER", null, "x", "w1"), listOf("BUILDER", "d9", "   ", null),
            listOf("format", "d3", "x", "w1"), listOf("BUILDER", "d2", "Deck Two", null),
        )
        for ((i, a) in asked.withIndex()) {
            val s = MemoryScope.of(a[0]!!, a[1], a[2]!!, a[3], webs)
            cases += ParityCase("scope $i", buildJsonObject { put("op", "scope"); put("page", a[0]); put("deck", opt(a[1])); put("name", a[2]); put("web", opt(a[3])) },
                s?.let { buildJsonObject { put("kind", it.kind.name); put("id", it.id); put("name", it.name); put("path", it.path) } } ?: JsonNull)
        }
    }

    private fun review(cases: MutableList<ParityCase>) {
        val skill = "---\nname: My Skill!\ndescription: \"when to use it\"\n---\n\n# Steps\n\n1. one\n  2. two\n"
        val skillNoDesc = "---\nname: \n---\n\n## Heading here\nstep\n"
        val before = linkedMapOf<String, String?>(
            "MEMORY.md" to "# Notes\n\n- one\n- two\n- three\n", "decks/a.md" to "- kept\n", "skills/x/SKILL.md" to skill, "gone.md" to "- old\n", "none.md" to null,
        )
        val after = linkedMapOf<String, String?>(
            "MEMORY.md" to "# Notes\n\n- one\n- three\n- four\n- four\n", "decks/a.md" to "- kept\n", "skills/x/SKILL.md" to skill.replace("2. two", "2. three"),
            "skills/y/SKILL.md" to skillNoDesc, "new.md" to "- fresh\n", "none.md" to null, "A.md" to "- capital\n",
        )
        val changes = MemoryReview.diff(before, after)
        fun change(c: MemoryChange) = buildJsonObject { put("path", c.path); put("added", strs(c.added)); put("removed", strs(c.removed)) }
        cases += ParityCase("review diff", buildJsonObject { put("op", "diff") }, buildJsonObject {
            put("changes", buildJsonArray { changes.forEach { add(change(it)) } }); put("count", MemoryReview.count(changes))
        })
        val c = MemoryChange("MEMORY.md", listOf("four", "five", "one"), listOf("two", "absent"))
        val texts = listOf("# Notes\n\n- one\n- two\n- three\n", null, "", "- two\n", "# Title only\n", "   \n")
        cases += ParityCase("review apply and revert", buildJsonObject { put("op", "applyRevert") }, buildJsonArray {
            texts.forEach { t -> add(buildJsonArray { add(opt(MemoryReview.apply(t, c))); add(opt(MemoryReview.revert(t, c))) }) }
        })
        val merges = listOf(
            Triple("- a\n- b\n", "- a\n- b\n", "# Mine\n\n- a\n- c\n"), Triple("- a\n- b\n", "# Theirs\n\n- a\n- b\n- t\n", "# Mine\n\n- a\n- c\n"),
            Triple("- a\n", "- a\n- t\n", "- a\n"), Triple(null, "- t\n", "- m\n"), Triple("- a\n", null, "- b\n"), Triple("- a\n", "- t\n", ""), Triple("- a\n", null, "- a\n"),
        )
        cases += ParityCase("review merge", buildJsonObject { put("op", "merge") }, strs(merges.map { (b, t, m) -> MemoryReview.merge(b, t, m) }))
    }

    private fun persona(cases: MutableList<ParityCase>) {
        cases += ParityCase("persona default", buildJsonObject { put("op", "personaDefault") }, strs(listOf(Persona.default(), Persona.default("Helper"))))
        val soul = "# Ai\n\nYou are Ai, not AI or Aiko or MAi. Ai's voice; (Ai) and Ai-like. \u00e9Ai and Ai\u00e9, Ai2, 2Ai, \ud835\udc00Ai.\n"
        val renames = listOf("Ai" to "Bot", "Ai" to "Ai", " " to "x", "Ai" to "\$1 and \\ back", "Ai." to "Z", "Ai" to "", "a.c" to "x", "(Ai)" to "y", "ai" to "z")
        cases += ParityCase("persona rename", buildJsonObject { put("op", "rename"); put("soul", soul); put("pairs", buildJsonArray { renames.forEach { (o, n) -> add(strs(listOf(o, n))) } }) },
            strs(renames.map { (o, n) -> Persona.rename(soul, o, n) } + Persona.rename("abc a.c", "a.c", "Q")))
    }

    private fun coverage(cases: MutableList<ParityCase>) {
        val users = listOf(
            null, "", "# What Ai knows about you\n\n- Goals: win\n- Aims: top cut\n- Likes: control\n- Workflow: test daily\n- Play: aggressive\n- Play style: first\n- Skill: good\n- Deck: A\n- Unlabelled note\n- Event: regional\n- Schedule: weekly\n- Tournaments: two\n",
            "- Preferences: x\n- Style: y\n- Dislikes: z\n- Process: w\n",
        )
        for ((i, u) in users.withIndex()) {
            val lines = ProfileCoverage.of(u)
            cases += ParityCase("coverage $i", buildJsonObject { put("op", "coverage"); put("user", opt(u)) }, buildJsonObject {
                put("lines", buildJsonArray { lines.forEach { l -> add(buildJsonArray { add(JsonPrimitive(l.section)); add(JsonPrimitive(l.entries)); add(JsonPrimitive(l.depth.name)) }) } })
                put("thinnest", strs(ProfileCoverage.thinnest(lines))); put("brief", ProfileCoverage.brief(lines))
            })
        }
    }

    private fun guideWork(cases: MutableList<ParityCase>) {
        cases += ParityCase("intensities", buildJsonObject { put("op", "intensities") }, buildJsonObject {
            put("all", buildJsonArray {
                TuneIntensity.entries.forEach { t ->
                    add(buildJsonObject {
                        put("name", t.name); put("id", t.id); put("label", t.label); put("questions", t.questions); put("steps", t.steps); put("effort", t.effort)
                        put("teachTime", t.teachTime); put("studyTime", t.studyTime); put("studies", t.studies); put("guideBudget", t.guideBudget)
                        put("brief", GuideBudget.brief(t))
                    })
                }
            })
            put("of", strs(listOf("quick", "deep", "standard", "QUICK", "", "x").map { TuneIntensity.of(it).name } + TuneIntensity.of(null).name))
        })
        cases += ParityCase("budget words", buildJsonObject { put("op", "budgetWords") }, buildJsonObject {
            put("refusals", buildJsonArray { listOf(Triple(0, 100, 100), Triple(0, 101, 100), Triple(5000, 30000, 20000), Triple(10, 5, 0)).forEach { (a, b, c) -> add(opt(GuideBudget.refusal(a, b, c, "deep"))) } })
            put("filled", GuideBudget.filled(60000, "deep"))
        })
        val reports = listOf(
            null, emptyList(), listOf("Next run: the side deck.", "  next run:  more lines  ", "NEXT RUN:", "Not this one", "Next runner: x", "Next run:.."),
        )
        for ((i, qs) in reports.withIndex()) {
            val report = qs?.let { SessionReport("d", "Deck", 0L, "taught", openQuestions = it) }
            cases += ParityCase("leftOver $i", buildJsonObject { put("op", "leftOver"); put("questions", qs?.let { strs(it) } ?: JsonNull) }, buildJsonObject {
                put("left", strs(GuideBudget.leftOver(report))); put("carry", opt(GuideBudget.carryOver(report)))
            })
        }
        val doc = MemoryDoc(listOf("# Guide"), listOf("Lines: one", "Card roles: two") + (1..60).map { "Notes: padding entry number $it about nothing" })
        val texts = listOf(
            "# Heading\n- Lines: one\n- new\n  continued\nloose line\n\n## Another\n- Card roles: two",
            "", "# only a heading", "- short", "- " + "z".repeat(50) + "\n- ok",
            doc.entries.drop(5).joinToString("\n") { "- $it" } + "\n- brand new",
            "  # indented heading\n- x",
        )
        for ((i, t) in texts.withIndex()) {
            cases += ParityCase("rewrite $i", buildJsonObject { put("op", "rewrite"); put("text", t) }, buildJsonObject {
                put("entries", strs(GuideRewrite.entries(t))); put("write", write(GuideRewrite.rewrite(doc, t, 40)))
                put("wide", write(GuideRewrite.rewrite(doc, t, 100)))
            })
        }
    }
}

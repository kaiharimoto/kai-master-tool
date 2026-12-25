package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.brain.BrainCheck
import com.kaiharimoto.mastertool.core.ai.brain.BrainItem
import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.brain.sleep.Archived
import com.kaiharimoto.mastertool.core.ai.brain.sleep.BrainMarks
import com.kaiharimoto.mastertool.core.ai.brain.sleep.BrainView
import com.kaiharimoto.mastertool.core.ai.brain.sleep.ChatProbe
import com.kaiharimoto.mastertool.core.ai.brain.sleep.Probes
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepAnswers
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepBrief
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepCodec
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepFind
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepGate
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepOp
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepOps
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepPaths
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepProbes
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepProfile
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepRecheck
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepRecord
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepRev
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepScores
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepSuggest
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepWords
import com.kaiharimoto.mastertool.core.ai.brain.sleep.Sleeper
import com.kaiharimoto.mastertool.core.ai.brain.sleep.TableProbe
import com.kaiharimoto.mastertool.core.ai.evidence.Proof
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.playbook.Step
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.ai.web.Untrusted
import com.kaiharimoto.mastertool.core.duel.ai.DuelGuide
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/*
 * R6.4a, `ai-sleep`: a deck's brain made compact without being degraded. What Sleep finds and proposes, each of the gate's
 * thirteen rules broken and kept, an op applied and undone, the probes, a light sleep whole and the person's Keep, a deep
 * one's questions, Ai's proposals read, and what it all keeps on disk.
 */
internal object ParityAiSleep {
    private const val NOW = 200L * SleepFind.DAY
    private const val OLD = 10L * SleepFind.DAY
    private val plain = Json { }
    private val OPS = listOf(
        SleepOp.COOL, SleepOp.MERGE, SleepOp.RESTATE, SleepOp.REWORD, SleepOp.DISTIL, SleepOp.CODE, SleepOp.AI, SleepOp.PROPOSED, SleepOp.KEPT, SleepOp.UNDONE, SleepOp.REFUSED,
        SleepRecord.LIGHT, SleepRecord.STANDARD, SleepRecord.DEEP, SleepAnswers.Verdict.PASSED.name, SleepAnswers.Verdict.WORSE.name, SleepAnswers.Verdict.UNDERPOWERED.name,
    )

    private val line1 = Play(
        "line-1", Play.Kind.LINE, "Ember Fox into Tide Herald", body = "the deck's main line", needs = listOf("Ember Fox"), steps = listOf(Step("Ember Fox", "Normal Summon")),
        endBoard = "Tide Herald", sources = listOf(Source("chapter 1")), updatedAt = OLD,
    ).let { it.copy(check = Check(Check.ENGINE, OLD, entry = LinePrint.of(it))) }
    private val line2 = line1.copy(id = "line-2", sources = listOf(Source("replay 3"), Source(" Chapter 1 ")), updatedAt = OLD + 5, check = null)
    private val card3 = Play("card-3", Play.Kind.CARD, "Pale Conjurer is the engine", cards = listOf("Pale Conjurer"), sources = listOf(Source("chapter 2")), confidence = Play.Confidence.INFERRED, updatedAt = OLD)
    private val principle4 = Play("principle-4", Play.Kind.PRINCIPLE, "Count your extenders", cards = listOf("Ember Fox"), confidence = Play.Confidence.INFERRED, updatedAt = OLD)
    private val principle5 = Play("principle-5", Play.Kind.PRINCIPLE, "Go second into Tidal Glass", confidence = Play.Confidence.INFERRED, updatedAt = NOW - SleepFind.DAY)
    private val line6 = Play("line-6", Play.Kind.LINE, "Snare Lover alone", needs = listOf("Snare Lover"), endBoard = "Tide Herald", sources = listOf(Source("chapter 4")), updatedAt = OLD)
    private val decision8 = Play(
        "decision-8", Play.Kind.DECISION, "Glass Ash on the Conjurer", body = "Keep Glass Ash for Pale Conjurer, never the Fox.", situation = "They summon Pale Conjurer", choice = "Chain glass ash", cards = listOf("Pale Conjurer", "Glass Ash"),
        sources = listOf(Source("the person, 2026-11-01")), updatedAt = OLD,
    )
    private val card9 = Play("card-9", Play.Kind.CARD, "Paper Moon counts", cards = listOf("Paper Moon"), sources = listOf(Source("chapter 5")), confidence = Play.Confidence.INFERRED, updatedAt = OLD)
    private val matchup10 = Play("matchup-10", Play.Kind.MATCHUP, "Against Tidal Glass", body = "Grind it.", against = "Tidal Glass", againstId = "deck-g", cards = listOf("Snake of Glass"), sources = listOf(Source("chapter 6")), confidence = Play.Confidence.SHOWN, going = Play.Going.SECOND, updatedAt = OLD)
    private val ruling11 = Play("ruling-11", Play.Kind.RULING, "The Gate's cost", body = "It is paid.", cards = listOf("Gate of the Quiet Tide"), sources = listOf(Source("Yugipedia"), Source("chapter 7")), updatedAt = OLD)
    private val book = Playbook("deck-1", listOf(line1, line2, card3, principle4, principle5, line6, decision8, card9, matchup10, ruling11), 12, mapOf("line-0" to "line-1"))

    private fun record(id: String, kind: String, state: BrainState, p: Play, at: Long = OLD, why: String = "followed in 3 of 40") = BrainCheck(id, kind, LinePrint.of(p), "", state.word, why, at)
    private val checks = listOf(record("p:line-6", "line", BrainState.CONTRADICTED, line6), record("p:ruling-11", "ruling", BrainState.MEASURED, ruling11, why = "a run"))
    private val guide = listOf("Game plan: open [[Ember Fox]] (per Sol).", "Odds: 33% to open the Fox (per Sol).", "Choices: hold the Snare.", "Choices: chain Glass Ash.", "Choices: go second.", "a note with no label")
    private val ledger = listOf(Proven(guide[1], listOf(Proof("hand_odds", "{\"a\":1}"), Proof("calculate", "{}")), checkedAt = 4), Proven(guide[2]))

    /** A view's states, sources and items, read as the app reads them. */
    private fun read(v: BrainView): Pair<BrainView, List<BrainItem>> {
        val items = BrainItems.of(v.book, checks = v.checks) + BrainItems.guide(v.guide, v.ledger)
        return v.copy(states = items.associate { it.id to it.state }, sources = v.book.entries.associate { "p:${it.id}" to BrainItems.sourceOf(it) }) to items
    }

    private val start = read(BrainView(book, guide, ledger, BrainMarks(pinned = setOf("p:card-9"), cold = setOf("p:principle-5")), checks = checks))

    private fun <T> texts(s: kotlinx.serialization.KSerializer<T>, all: List<T>) = all.map { plain.encodeToString(s, it) }
    private fun parts(v: BrainView): Map<String, Any?> = mapOf(
        "book" to ParityAiPlaybook.text(v.book), "guide" to v.guide, "ledger" to texts(Proven.serializer(), v.ledger), "marks" to plain.encodeToString(BrainMarks.serializer(), v.marks),
        "archive" to texts(Archived.serializer(), v.archive), "checks" to texts(BrainCheck.serializer(), v.checks),
    )

    /** A view against the one it was made from: only the stores that are not as they were. */
    private fun change(from: BrainView, v: BrainView): Map<String, Any?> = parts(from).let { was -> parts(v).filter { (k, x) -> was[k] != x } }
    private fun moved(from: BrainView, v: BrainView): Map<String, Any?> = change(from, v).let { c -> if ("book" in c) c + ("book" to ParityAiPlaybook.after(from.book, v.book)) else c }
    private fun result(from: BrainView, r: Result<BrainView>): Any? = r.fold({ moved(from, it) }, { it.message })
    private fun op(o: SleepOp) = plain.encodeToString(SleepOp.serializer(), o)
    private fun probes(p: Probes) = plain.encodeToString(Probes.serializer(), p)
    private fun rev(vararg ps: Play) = ps.associate { "p:${it.id}" to SleepRev.of(it) }

    private val probed = SleepProbes.draw(start.first, start.second)
    private val propose = SleepFind.propose(start.first, NOW)
    private val merge = propose.first { it.kind == SleepOp.MERGE }
    private val cool = propose.first { it.kind == SleepOp.COOL }
    private val newer = record("p:line-6", "line", BrainState.MEASURED, line6, NOW, "followed in 30 of 40")
    private val restate = SleepRecheck.ops(start.first, listOf(newer), 3).single()
    private val aiMerge = merge.copy(n = 5, by = SleepOp.AI, why = "the same", content = line1.copy(title = "Fox into Herald", body = "x".repeat(320), sources = listOf(Source("Ai's own"), Source("CHAPTER 1")), updatedAt = NOW), records = listOf(record("p:line-1", "line", BrainState.MEASURED, line1, NOW)))
    private val reword = SleepOp(6, SleepOp.REWORD, listOf("p:card-3"), "", "shorter", rev(card3), listOf(card3), content = card3.copy(title = "The Conjurer", body = "It is the engine.", confidence = Play.Confidence.STATED, sources = listOf(Source("another"))), by = SleepOp.AI)
    private val distil = SleepOp(
        7, SleepOp.DISTIL, emptyList(), why = "one plan", guideBefore = guide.slice(2..4), guideAfter = listOf("Choices: hold the Snare, chain Glass Ash, and go second."),
        guideForwards = guide.slice(2..4).associate { BrainItems.guideId(it) to BrainItems.guideId("Choices: hold the Snare, chain Glass Ash, and go second.") }, by = SleepOp.AI,
    )

    fun lane(): ParityLane {
        val a = Asking()
        stored(a)
        found(a)
        gate(a)
        ops(a)
        probes(a)
        sleeps(a)
        answers(a)
        brief(a)
        words(a)
        untrusted(a)
        return ParityLane("ai-sleep", "com.kaiharimoto.mastertool.core.ai.brain.sleep: Sleep, SleepFind, SleepGate, SleepOps, SleepProbes, SleepRecheck, Sleeper, SleepAnswers, SleepBrief, SleepProfile (capReached, words, refusal), SleepSuggest, SleepWords; core.ai.web.Untrusted, core.duel.ai.DuelGuide.playbook", a.cases)
    }

    private fun stored(a: Asking) {
        val ids = listOf("deck-1", "", "a/b", "D\u00e9ck")
        a.ask("paths", "paths", "ids" to ids) { ids.map { listOf(SleepPaths.dir(it), SleepPaths.marks(it), SleepPaths.archive(it), SleepPaths.record(it, 3), SleepPaths.sleeps(it)) } }
        val plays = book.entries + ParityAiPlaybook.fox
        a.ask("revisions", "revs", "book" to ParityAiPlaybook.text(Playbook("d", plays))) { plays.map(SleepRev::of) }
        val marks = listOf(
            null, "", " ", "{}", "[]", "{\"cold\":[\"p:a\",\"p:a\",\"g:1\"],\"later\":{\"x\":1}}", "{\"cold\":null,\"pinned\":[\"p:b\"],\"guideForwards\":{\"g:1\":\"g:2\",\"g:1\":\"g:3\"}}", "{\"pinned\":\"p:b\"}", "{broken",
            SleepCodec.write(BrainMarks(setOf("p:c", "p:a"), setOf("p:b"), mapOf("g:1" to "g:2"))),
        )
        a.ask("marks", "marks", "texts" to marks) { marks.map { t -> SleepCodec.marks(t)?.let(SleepCodec::write).also { x -> t?.let { check(SleepCodec.marksOrNull(it)?.let(SleepCodec::write) == x) } } } }
        val archived = listOf(Archived(line2, 1, "line-1", NOW), Archived(card3, 2))
        val archives = listOf(null, "", "[]", "{}", "[{\"play\":{\"id\":\"line-2\",\"kind\":\"LINE\",\"title\":\"t\"},\"sleep\":1,\"later\":2}]", "[{\"sleep\":1}]", SleepCodec.writeArchive(archived))
        a.ask("archives", "archives", "texts" to archives) { archives.map { t -> SleepCodec.archive(t)?.let(SleepCodec::writeArchive).also { x -> t?.let { check(SleepCodec.archiveOrNull(it)?.let(SleepCodec::writeArchive) == x) } } } }
        val whole = SleepRecord(
            3, "deck-1", NOW, SleepRecord.DEEP, "deck-print", Probes(listOf(TableProbe("p:a", listOf("x"), "deck-g", true), TableProbe("p:b", emptyList())), listOf(ChatProbe("p:a", "q"))), SleepScores(1, 2, 3, 4, 5, 6), SleepScores(), listOf(merge, aiMerge, restate.copy(status = SleepOp.KEPT)), 0.25,
            listOf("p:a"), 2, 3, 4, true, listOf(SleepAnswers.Question("q", "p:a", "needs", "Which?", listOf("x"))), listOf(SleepAnswers.Asked("q", "before", 0, true, true), SleepAnswers.Asked("q", "after", 1, false)), SleepAnswers.Reading(1, 2, 0.5, 1.0, null, "UNDERPOWERED"), "batch-1", 1.5, "6 of 10", 9,
        )
        val records = listOf(
            SleepCodec.write(whole), null, "", "{}", "{\"n\":1,\"deck\":\"d\",\"at\":5}", "{\"n\":1,\"deck\":\"d\",\"at\":5,\"level\":null,\"later\":[],\"ops\":[{\"n\":1,\"kind\":\"cool\",\"ids\":[\"p:a\"]},{\"n\":2,\"kind\":\"new\",\"ids\":[],\"status\":\"kept\",\"x\":1}]}", "{\"n\":1}",
        )
        for (t in records + ParityStir.documents("sleeps", records.filterNotNull())) a.ask("record", "record", "text" to t) { SleepCodec.record(t)?.let(SleepCodec::write) }
    }

    private fun found(a: Asking) {
        val (v, _) = start
        fun at(name: String, view: BrainView, now: Long = NOW, from: Int = 1) = a.ask(name, "propose", "view" to parts(view), "now" to now, "from" to from) { SleepFind.propose(read(view).first, now, from).map(::op) }
        at("as it stands", v)
        at("on the sixtieth day", v, OLD + 60 * SleepFind.DAY, 7)
        at("a day before", v, OLD + 60 * SleepFind.DAY - 1)
        at("twins pinned", v.copy(marks = v.marks.copy(pinned = setOf("p:line-2", "p:principle-4"))))
        at("twins contradicted", v.copy(checks = checks + record("p:line-2", "line", BrainState.CONTRADICTED, line2)))
        at("neither checked", v.copy(book = book.with(line1.copy(check = null))))
        at("the later one checked", v.copy(book = book.with(line1.copy(check = null)).with(line2.copy(check = line1.check))))
        at("the later one known better", v.copy(book = book.with(line1.copy(check = null, sources = emptyList())), checks = listOf(record("p:line-2", "line", BrainState.MEASURED, line2))))
        val covered = principle4.copy(id = "principle-14", title = "Hold back", updatedAt = OLD - SleepFind.DAY)
        val more = listOf(covered, covered.copy(id = "principle-15", title = "Later", updatedAt = 0), covered.copy(id = "card-16", kind = Play.Kind.CARD, title = "The Fox", cards = listOf("EMBER FOX")), covered.copy(id = "principle-17", title = "Theirs", sources = listOf(Source("the person")), confidence = Play.Confidence.STATED), covered.copy(id = "principle-18", title = "Shown", sources = listOf(Source("ch 9")), confidence = Play.Confidence.SHOWN))
        at("many to cool", v.copy(book = book.copy(entries = book.entries + more)))
        at("two that cover each other alone", v.copy(book = book.copy(entries = book.entries + listOf(covered.copy(id = "principle-22", title = "One moth", cards = listOf("Twin Moth")), covered.copy(id = "principle-23", title = "Two moths", cards = listOf("Twin Moth"))))))
        at("cold already", v.copy(book = book.copy(entries = book.entries + more), marks = v.marks.copy(cold = setOf("p:principle-14", "p:principle-4"))))
        at("two pairs", v.copy(book = book.copy(entries = book.entries + listOf(card3.copy(id = "card-19"), card3.copy(id = "card-20", updatedAt = 3), card9.copy(id = "card-21")))))
        val warm = listOf(card3, principle5, matchup10)
        val lone = listOf(card3, card3.copy(cards = listOf("pale conjurer")), principle4, principle5, matchup10, matchup10.copy(againstId = "deck-x", cards = emptyList()), matchup10.copy(againstId = " ", against = " DECK-G ", cards = emptyList()), matchup10.copy(againstId = "", against = "Tidal Glass", cards = emptyList()), ruling11.copy(cards = emptyList()), line1.copy(needs = listOf("Pale Conjurer"), steps = emptyList()))
        a.ask("the last covering", "lastCovering", "book" to ParityAiPlaybook.text(Playbook("d", lone)), "warm" to ParityAiPlaybook.text(Playbook("d", warm))) { lone.map { SleepFind.lastCovering(it, warm) } }
        a.ask("weights", "weights", "book" to ParityAiPlaybook.text(Playbook("d", listOf(card3, principle5, card3.copy(updatedAt = 0)))), "now" to NOW, "sources" to listOf(null, "person", "ai")) {
            (BrainState.entries + null).map { s -> listOf(SleepFind.weight(s)) + listOf(card3, principle5, card3.copy(updatedAt = 0)).flatMap { p -> listOf(null, "person", "ai").map { SleepFind.importance(p, s, it, NOW) } } }
        }
        a.ask("contents", "contents", "book" to ParityAiPlaybook.text(book)) { book.entries.map(SleepFind::content) }
        val lines = (20..29).map { line6.copy(id = "line-$it", title = "Line $it") }
        val stale = v.copy(book = book.copy(entries = lines + book.entries), checks = (lines + listOf(card3, matchup10, card9, ruling11, line6)).map { record("p:${it.id}", "line", BrainState.CHECKED, it).copy(print = "changed") } + checks.last(), marks = v.marks.copy(pinned = setOf("p:line-21")))
        for ((n, w) in listOf("as it stands" to v, "much is stale" to stale, "few lines" to stale.copy(book = book))) {
            val states = read(w).first
            // A state typed here as no store gives it: the plan reads the states alone.
            val typed = if (w === v) states else states.copy(states = states.states.mapValues { (k, s) -> if (k in listOf("p:decision-8", "p:principle-4")) BrainState.CHECKED else if (k.startsWith("p:")) BrainState.STALE else s })
            a.ask("to run again, $n", "plan", "view" to parts(w), "states" to typed.states.mapValues { it.value.word }) { SleepRecheck.plan(typed).let { (kept, left) -> listOf(kept.map { it.id }, left) } }
        }
        val made = listOf(newer, newer.copy(kind = "card"), record("p:ruling-11", "ruling", BrainState.MEASURED, ruling11, NOW, "a run"), record("p:gone", "line", BrainState.STALE, line6), record("p:line-1", "line", BrainState.CHECKED, line1), record("p:ruling-11", "line", BrainState.SAID, ruling11, NOW, "words"))
        for ((n, m) in listOf("all" to made, "nothing new" to made.slice(2..2), "another number" to listOf(made[2].copy(why = "another run")), "none" to emptyList())) a.ask("restates, $n", "restates", "view" to parts(v), "records" to texts(BrainCheck.serializer(), m), "from" to 4) { SleepRecheck.ops(v, m, 4).map(::op) }
    }

    private fun gate(a: Asking) {
        val (v, items) = start
        fun BrainView.edit(p: Play) = copy(book = book.with(p))
        fun BrainView.away(from: Play, into: String) = copy(book = book.copy(entries = book.entries.filter { it.id != from.id }, forwards = book.forwards + (from.id to into)), archive = archive + Archived(from, 1, into))
        fun BrainView.drop(vararg ids: String) = copy(book = book.copy(entries = book.entries.filter { it.id !in ids }))
        fun BrainView.cold(vararg ids: String) = copy(marks = marks.copy(cold = marks.cold + ids))
        val other = Check(Check.ENGINE, 77, entry = "of other words")
        val per = "Game plan: open [[Ember Fox]] (per Sol)."
        val ways = listOf<Pair<String, (BrainView) -> BrainView>>(
            "nothing changed" to { it },
            "a proven merge" to { it.away(line2, "line-1").edit(line1.copy(sources = line1.sources + line2.sources)) },
            "kept: a source not carried" to { it.away(line2, "line-1") },
            "kept: two sources not carried" to { it.edit(ruling11.copy(sources = emptyList())) },
            "kept: known less well" to { it.away(line1, "line-2").edit(line2.copy(sources = line1.sources + line2.sources)) },
            "kept: measured to said" to { it.away(ruling11, "principle-4").edit(principle4.copy(sources = ruling11.sources)) },
            "kept: said to said" to { it.away(card3, "principle-4").edit(principle4.copy(sources = card3.sources)) },
            "kept: with nowhere" to { it.drop("principle-4") },
            "sources: gone from the workspace" to { it.edit(card3.copy(sources = emptyList())) },
            "sources: in the archive" to { it.edit(card3.copy(sources = emptyList())).copy(archive = listOf(Archived(card3, 1))) },
            "sources: case and space aside" to { it.edit(card3.copy(sources = listOf(Source(" CHAPTER 2 ")))) },
            "numbers: a proof gone" to { it.copy(ledger = listOf(ledger[0].copy(proofs = ledger[0].proofs.take(1)))) },
            "numbers: every proof gone" to { it.copy(ledger = emptyList()) },
            "numbers: another entry's" to { it.copy(ledger = listOf(ledger[0].copy(entry = guide[0]))) },
            "numbers: carried with its entry" to { it.copy(guide = guide - guide[1] + "Odds: 33 % (per Sol).", ledger = listOf(ledger[0].copy(entry = "Odds: 33 % (per Sol).")), marks = it.marks.copy(guideForwards = mapOf(BrainItems.guideId(guide[1]) to BrainItems.guideId("Odds: 33 % (per Sol).")))) },
            "ids: used again" to { it.copy(book = it.book.copy(forwards = mapOf("line-2" to "line-1"))) },
            "ids: a forward to nothing" to { it.copy(book = it.book.copy(forwards = it.book.forwards + ("line-90" to "line-91"))) },
            "ids: a chain to nothing" to { it.copy(book = it.book.copy(forwards = mapOf("line-90" to "line-91", "line-91" to "line-92", "line-92" to "line-1", "a" to "b", "b" to "a"))) },
            "ids: next falls" to { it.copy(book = it.book.copy(next = 11)) },
            "pinned: changed" to { it.edit(card9.copy(title = "Paper Moon, sometimes")) },
            "pinned: gone" to { it.away(card9, "card-3").edit(card3.copy(sources = card3.sources + card9.sources)) },
            "pinned: cooled" to { it.cold("p:card-9") },
            "check: moved to another" to { it.edit(line1.copy(check = null)).edit(line2.copy(check = line1.check)) },
            "check: let go" to { it.edit(line1.copy(check = null)) },
            "check: let go, archived whole" to { it.edit(line1.copy(check = null)).copy(archive = listOf(Archived(line1, 1))) },
            "check: let go, archived without" to { it.edit(line1.copy(check = null)).copy(archive = listOf(Archived(line1.copy(check = null), 1), Archived(line1.copy(id = "line-9"), 1))) },
            "check: of other words" to { it.edit(card3.copy(check = other)) },
            "check: of its own words" to { it.edit(card3.copy(check = other.copy(entry = LinePrint.of(card3)))) },
            "check: of no words" to { it.edit(card3.copy(check = other.copy(entry = " "))) },
            "person: other words" to { it.edit(decision8.copy(body = "Save Glass Ash for the Conjurer rather than the Fox.")) },
            "person: another title" to { it.edit(decision8.copy(title = "Ash" + "x".repeat(80))) },
            "person: the words in the title" to { it.edit(decision8.copy(title = "Glass Ash on the Conjurer: Keep Glass Ash for Pale Conjurer, never the Fox.", body = "")) },
            "person: no longer theirs" to { it.edit(decision8.copy(sources = listOf(Source("chapter 8"), Source("said by the person, 2026-11-01")))) }, "person: theirs by its first letters" to { it.edit(decision8.copy(sources = listOf(Source("chapter 8"), Source(" The Persons 2026-11-01")))) },
            "person: theirs in capitals" to { it.edit(decision8.copy(sources = decision8.sources + Source("THE PERSON"))) },
            "attribution: dropped" to { it.copy(guide = listOf("Game plan: open [[Ember Fox]].") + guide.drop(1)) },
            "attribution: moved" to { it.copy(guide = listOf(per, "Odds: 33% to open the Fox.") + guide.drop(2) + "Notes: (per Sol)", marks = it.marks.copy(guideForwards = mapOf(BrainItems.guideId(guide[1]) to BrainItems.guideId("Notes: (per Sol)")))) },
            "refutation: merged away" to { it.away(line6, "line-1").edit(line1.copy(sources = line1.sources + line6.sources)) },
            "refutation: cooled" to { it.cold("p:line-6") },
            "floor: checked" to { it.cold("p:line-1") },
            "floor: measured" to { it.cold("p:ruling-11") },
            "floor: the last about a card" to { it.cold("p:card-3") },
            "floor: the last against a deck" to { it.cold("p:matchup-10") },
            "floor: others cover it" to { it.cold("p:principle-4") },
            "floor: nothing there" to { it.cold("p:line-77", "g:1") },
            "guide: gone" to { it.copy(guide = guide.dropLast(1)) },
            "guide: forwarded" to { it.copy(guide = guide.dropLast(1), marks = it.marks.copy(guideForwards = mapOf(BrainItems.guideId(guide[5]) to "g:x", "g:x" to BrainItems.guideId(guide[0])))) },
            "guide: forwarded to nothing" to { it.copy(guide = guide.dropLast(1), marks = it.marks.copy(guideForwards = mapOf(BrainItems.guideId(guide[5]) to "g:x", "g:x" to "g:y"))) },
            "recall: the entries gone" to { it.drop("line-1", "line-2") },
            "recall: its cards gone" to { it.edit(matchup10.copy(cards = listOf("Another Snake"))) },
            "recall: of another deck and another card" to { it.edit(matchup10.copy(cards = listOf("Another Snake"), against = "Another Glass", againstId = "deck-h")).edit(ruling11.copy(cards = listOf("Another Gate"))) },
            "runs: a record gone" to { it.copy(checks = checks.drop(1)) },
            "runs: replaced by an older" to { it.copy(checks = listOf(checks[0].copy(why = "again", at = OLD - 1), checks[1])) },
            "runs: replaced at the same time" to { it.copy(checks = listOf(checks[0].copy(why = "again"), checks[1])) },
            "runs: replaced by a newer" to { it.copy(checks = listOf(newer, checks[1])) },
            "runs: shown by no run" to { it.edit(principle4.copy(confidence = Play.Confidence.SHOWN, sources = listOf(Source("ch 9")))) },
            "runs: checked by its own check" to { it.edit(principle4.copy(confidence = Play.Confidence.VERIFIED, check = other.copy(entry = LinePrint.of(principle4)))) },
            "runs: refuted no more, its words another's" to { it.edit(line6.copy(endBoard = "Tide Herald and Snare")) },
        )
        for ((name, change) in ways) {
            val w = change(v)
            a.ask(name, "hold", "before" to parts(v), "change" to change(v, w), "probes" to probes(probed)) { read(w).let { (after, its) -> SleepGate.hold(v, after, probed, its).map { listOf(it.rule, it.id, it.words) } } }
        }
        // A state typed with no run behind it: the views' own states, not the stores'.
        val typed = listOf("p:principle-4" to BrainState.CHECKED, "p:line-6" to BrainState.SAID, "p:line-6" to null, "g:x" to BrainState.CHECKED, "p:line-0" to BrainState.CHECKED)
        a.ask("runs: states typed", "typed", "before" to parts(v), "typed" to typed.map { (id, s) -> listOf(id, s?.word) }) {
            typed.map { (id, s) -> SleepGate.hold(v.copy(states = v.states + ("p:line-0" to BrainState.SAID) + ("g:x" to BrainState.SAID)), v.copy(states = if (s == null) v.states - id else v.states + (id to s))).map { it.toString() } }
        }
        val twice = merge.copy(n = 8)
        val gone = SleepOp(9, SleepOp.COOL, listOf("p:card-3"), revs = rev(card3))
        val sets = listOf(
            "all it found" to propose, "one good, one bad" to listOf(merge, gone), "the last two about a kind" to listOf(SleepOp(1, SleepOp.COOL, listOf("p:principle-4")), SleepOp(2, SleepOp.MERGE, listOf("p:principle-5", "p:principle-4"), "p:principle-5", revs = rev(principle4, principle5))),
            "the same twice" to listOf(merge, twice, cool), "edited since" to listOf(cool.copy(revs = mapOf("p:principle-4" to "0"))), "gone since" to listOf(cool.copy(revs = mapOf("p:principle-44" to "0"))), "refused already" to listOf(merge.copy(status = SleepOp.REFUSED), merge.copy(n = 3, status = SleepOp.KEPT)), "none" to emptyList(),
            "of every kind" to listOf(merge, cool, restate, reword, distil), "Ai's merge" to listOf(aiMerge), "no such op" to listOf(SleepOp(1, "burn", emptyList())),
        )
        for ((name, all) in sets) a.ask("judged: $name", "judge", "view" to parts(v), "ops" to all.map(::op), "probes" to probes(probed), "sleep" to 2) {
            SleepGate.judge(v, all, probed, 2) { read(it) }.map { listOf(it.n, it.status, it.refused) }
        }
    }

    private fun ops(a: Asking) {
        val (v, _) = start
        val two = merge.copy(ids = listOf("p:line-1", "line-2", "p:principle-4"), into = "line-1", revs = emptyMap(), before = listOf(line1, line2, principle4))
        val short = distil.copy(guideAfter = listOf("Choices: go."), guideForwards = distil.guideForwards.mapValues { BrainItems.guideId("Choices: go.") }, guideBefore = guide.slice(2..4), n = 9)
        val every = listOf(
            "a merge" to merge, "a merge of three" to two, "a cool" to cool, "a cool twice" to cool.copy(ids = cool.ids + "p:principle-5" + cool.ids), "a restate" to restate, "Ai's merge" to aiMerge, "Ai's merge, the same line" to aiMerge.copy(content = line1.copy(title = "Fox into Herald")),
            "Ai's merge, the line changed" to aiMerge.copy(content = line1.copy(endBoard = "nothing")), "a reword" to reword, "a reword of a checked line" to SleepOp(6, SleepOp.REWORD, listOf("p:line-1"), revs = rev(line1), before = listOf(line1), content = line1.copy(body = "shorter")), "a distil" to distil,
            "a merge into nothing" to merge.copy(into = "p:line-99"), "a merge of nothing" to merge.copy(ids = merge.ids + "p:line-99"), "an edited one" to merge.copy(revs = merge.revs + ("p:line-2" to "0")), "a gone one" to merge.copy(revs = mapOf("p:line-99" to "0")),
            "a reword of none" to reword.copy(ids = emptyList()), "a reword of two" to reword.copy(ids = listOf("p:card-3", "p:card-9")), "a reword with no words" to reword.copy(content = null), "a reword of what is gone" to reword.copy(ids = listOf("p:line-99"), revs = emptyMap()),
            "a distil of nothing" to distil.copy(guideBefore = emptyList()), "a distil of what is gone" to distil.copy(guideBefore = distil.guideBefore + "Choices: another"), "a distil whose first is gone" to distil.copy(guideBefore = listOf("Choices: another") + distil.guideBefore),
            "a distil that forgets one" to distil.copy(guideForwards = distil.guideForwards - distil.guideForwards.keys.first()), "a distil forwarded nowhere" to distil.copy(guideForwards = distil.guideForwards.mapValues { "g:none" }), "a distil that carries nothing" to distil.copy(guideAfter = distil.guideAfter + "Choices: new"),
            "a distil too short" to short.copy(guideBefore = listOf("Choices: hold the Snare." + " y".repeat(90)), guideForwards = mapOf(BrainItems.guideId("Choices: hold the Snare." + " y".repeat(90)) to BrainItems.guideId("Choices: go."))), "no such op" to SleepOp(1, "burn", listOf("p:a")),
        )
        val held = v.copy(guide = guide + ("Choices: hold the Snare." + " y".repeat(90)), marks = v.marks.copy(guideForwards = mapOf(BrainItems.guideId(guide[2]) to "g:old", "g:0" to "g:1")))
        for ((name, o) in every) a.ask("applied and undone: $name", "apply", "view" to parts(held), "change" to op(o), "sleep" to 4, "now" to NOW) {
            val kept = SleepOps.apply(held, o, 4, NOW)
            listOf(result(held, kept), kept.getOrNull()?.let { k -> SleepOps.undo(k, o).let { r -> result(held, r) } }, result(held, SleepOps.undo(held, o)))
        }
        // An undo of what has changed since: an edit, a newer record, an original back, another op's archive.
        fun kept(o: SleepOp) = SleepOps.apply(held, o, 4, NOW).getOrThrow()
        val latest = newer.copy(at = NOW + 1, why = "again")
        val since = listOf(
            "the successor edited" to (merge to kept(merge).let { k -> k.copy(book = k.book.with(k.book.entry("line-1")!!.copy(body = "newer", updatedAt = NOW + 1))) }),
            "the successor touched no later" to (merge to kept(merge).let { k -> k.copy(book = k.book.with(k.book.entry("line-1")!!.copy(body = "newer", updatedAt = OLD + 5))) }),
            "the successor gone" to (merge to kept(merge).let { k -> k.copy(book = k.book.copy(entries = k.book.entries.filter { it.id != "line-1" })) }),
            "an original back" to (merge to kept(merge).let { k -> k.copy(book = k.book.copy(entries = k.book.entries + line2)) }),
            "another sleep's archive" to (merge to kept(merge).let { k -> k.copy(archive = k.archive + Archived(line2, 9, "line-7") + Archived(line1, 9, "line-1")) }),
            "a newer record" to (restate to kept(restate).let { k -> k.copy(checks = k.checks.filter { it.item != "p:line-6" } + latest) }),
            "the reword edited" to (reword to kept(reword).let { k -> k.copy(book = k.book.with(k.book.entry("card-3")!!.copy(body = "newer"))) }),
            "the reword, its archive kept twice" to (reword to kept(reword).let { k -> k.copy(archive = k.archive + Archived(card3, 9, "card-9") + Archived(card3, 9, "card-3")) }),
            "the distil edited" to (distil to kept(distil).let { k -> k.copy(guide = k.guide.dropLast(2)) }),
            "the distil gone" to (distil to held),
            "ids with no number" to (merge.copy(ids = listOf("p:line-1", "p:note"), before = listOf(line1, line2.copy(id = "note"), line2.copy(id = "a-b"))) to held.copy(book = Playbook("d", listOf(card3.copy(id = "zed"), line1, card9.copy(id = "a-b"))))),
        )
        for ((name, x) in since) a.ask("undone: $name", "undo", "view" to parts(x.second), "change" to op(x.first)) { result(x.second, SleepOps.undo(x.second, x.first)) }
    }

    private fun probes(a: Asking) {
        val (v, items) = start
        val full = v.copy(book = book.copy(entries = book.entries.map { if (it.id == "card-3") it.copy(confidence = Play.Confidence.SHOWN, cards = (1..8).map { n -> "Fox $n" }) else it }))
        for ((n, w) in listOf("as it stands" to v, "eight cards" to full, "an empty brain" to BrainView(Playbook("d")))) a.ask("drawn: $n", "draw", "view" to parts(w)) { read(w).let { (x, its) -> SleepProbes.draw(x, its).let { p -> listOf(probes(p), p.size) } } }
        a.ask("positions", "positions", "book" to ParityAiPlaybook.text(book)) { book.entries.map { plain.encodeToString(TableProbe.serializer(), SleepProbes.position(it)) } }
        val forwards = v.copy(marks = v.marks.copy(guideForwards = mapOf("g:1" to "g:2", "g:2" to "g:3", "g:into" to "g:a", "g:a" to "g:b", "g:b" to "g:a")))
        val ids = listOf("p:line-0", "p:line-1", "p:none", "g:1", "g:3", "g:into", "g:a", "g:b", "line-0")
        a.ask("forwards", "forwards", "view" to parts(forwards), "ids" to ids) { ids.map { SleepProbes.forwardItem(forwards, it) } }
        val more = Probes(probed.table + TableProbe("p:line-0", listOf("Ember Fox")) + TableProbe("p:none", listOf("Ember Fox")) + TableProbe("p:line-1", listOf("Paper Moon")) + TableProbe("p:matchup-10", emptyList(), "deck-g", true), probed.chat + ChatProbe("p:line-0", "Ember Fox") + ChatProbe("p:card-9", "line") + ChatProbe("p:principle-5", ""))
        for ((n, w) in listOf("as it stands" to v, "after a merge" to SleepOps.apply(v, merge, 1).getOrThrow())) a.ask("scored: $n", "score", "view" to parts(w), "probes" to probes(more)) {
            read(w).let { (x, its) -> listOf(plain.encodeToString(SleepScores.serializer(), SleepProbes.score(x, its, more)), more.table.map { SleepProbes.table(x, it) }, more.chat.map { SleepProbes.chat(x, its, it) }) }
        }
        check(items.isNotEmpty())
        val hands = listOf(listOf("Ember Fox"), listOf("Nobody"), listOf("Ember Fox", "Pale Conjurer", "Snare Lover", "Paper Moon"))
        a.ask("the table's block", "cue", "book" to ParityAiPlaybook.text(book), "hands" to hands, "budgets" to listOf(DuelGuide.PLAYBOOK_BUDGET, 300, 0)) {
            hands.map { h -> listOf(DuelGuide.PLAYBOOK_BUDGET, 300, 0).map { DuelGuide.playbook(book, com.kaiharimoto.mastertool.core.ai.playbook.PlaybookSearch.Position(hand = h), it) } }
        }
    }

    private fun sleeps(a: Asking) {
        val (v, items) = start
        fun light(name: String, view: BrainView, now: Long, made: List<BrainCheck> = emptyList(), left: Int = 0) = a.ask("a light sleep: $name", "light", "view" to parts(view), "now" to now, "records" to texts(BrainCheck.serializer(), made), "left" to left) {
            read(view).let { (x, its) -> SleepCodec.write(Sleeper.light(2, "deck-1", x, its, now, "deck-print", made, left) { read(it) }) }
        }
        light("as it stands", v, NOW)
        light("after its runs", v, NOW, listOf(newer, newer.copy(kind = "card"), record("p:card-3", "card", BrainState.CONTRADICTED, card3)), 3)
        light("nothing to tidy", BrainView(Playbook("d", listOf(card3)), marks = BrainMarks()), OLD)
        val edited = v.copy(book = book.with(line2.copy(body = "newer")))
        val narrow = v.copy(book = book.copy(entries = book.entries - matchup10))
        val asks = listOf("a merge" to merge, "a cool" to cool, "undone before" to merge.copy(status = SleepOp.UNDONE), "kept already" to merge.copy(status = SleepOp.KEPT), "refused" to merge.copy(status = SleepOp.REFUSED), "a restate" to restate, "a reword" to reword, "a distil" to distil, "Ai's merge" to aiMerge, "a bad one" to SleepOp(9, SleepOp.COOL, listOf("p:card-3")))
        for ((n, w) in listOf("as it stands" to v, "edited since" to edited, "an entry fewer" to narrow)) for ((what, o) in if (w === v) asks else asks.take(2)) a.ask("the person's Keep, $n: $what", "keep", "view" to parts(w), "change" to op(o), "probes" to probes(probed), "now" to NOW) {
            read(w).let { (x, its) -> result(x, Sleeper.keep(x, its, o, probed, 2, NOW) { read(it) }) }
        }
        check(items.isNotEmpty())
    }

    private fun answers(a: Asking) {
        val (v, items) = start
        val cold = v.copy(marks = v.marks.copy(cold = setOf("p:line-1", "p:card-3")))
        val bare = Playbook("d", listOf(line1.copy(needs = emptyList()), decision8.copy(choice = "wait"), decision8.copy(situation = " "), decision8.copy(cards = listOf(" ", "wait"), choice = "Wait here"), matchup10.copy(against = " "), ruling11.copy(sources = emptyList())))
        val many = Playbook("d", (1..45).map { if (it % 3 == 0) line1.copy(id = "line-$it") else matchup10.copy(id = "matchup-$it") })
        for ((n, w) in listOf("as it stands" to v, "with nothing to ask" to v.copy(book = bare), "many" to v.copy(book = many))) a.ask("questions: $n", "questions", "view" to parts(w)) { SleepAnswers.draw(w).map { plain.encodeToString(SleepAnswers.Question.serializer(), it) } }
        val needs = SleepAnswers.Question("q", "p:line-1", "needs", "Which?", listOf("Ember Fox", "Pale Conjurer"))
        val source = SleepAnswers.Question("q", "p:ruling-11", "source", "Where?", listOf("Yugipedia", "!", "Chapter 7"))
        val said = listOf("ANSWER: Ember Fox; Pale Conjurer", "answer: pale conjurer, EMBER fox,", "ANSWER: Ember Fox", "ANSWER: Ember Fox; Pale Conjurer; Snare Lover", "Ember Fox; Pale Conjurer", "ANSWER: x\n  ANSWER: Ember Fox; Pale Conjurer  \nthat is all", "ANSWER:", "", "ANSWER: on yugipedia, I think", "ANSWER: chapter 71", "ANSWER: unknown", "ANSWER: chapter: 7", "ANSWER : Yugipedia")
        for (q in listOf(needs, source)) a.ask("graded: ${q.kind}", "grades", "question" to plain.encodeToString(SleepAnswers.Question.serializer(), q), "said" to said) { said.map { SleepAnswers.grade(q, it) } }
        val queries = listOf("Ember Fox", "nothing at all", "", "gate cost", "choices")
        a.ask("shown to one side", "shown", "view" to parts(cold), "budgets" to listOf(6000, 200, 90, 0), "queries" to queries) {
            read(cold).let { (x, its) -> listOf(listOf(6000, 200, 90, 0).map { SleepAnswers.core(x, it) }, queries.map { SleepAnswers.search(x, its, it) }, SleepAnswers.search(x, its, "", 2), SleepAnswers.message(x, its, needs), SleepAnswers.core(x), needs.text) }
        }
        check(items.isNotEmpty())
        a.ask("fixed", "fixed") { listOf(SleepAnswers.MOST, SleepAnswers.ASKS, SleepAnswers.MARGIN, SleepAnswers.ENOUGH, SleepAnswers.TOKENS_IN, SleepAnswers.TOKENS_OUT, SleepAnswers.SYSTEM, SleepAnswers.key(12, SleepAnswers.BEFORE, 1), SleepAnswers.key(0, SleepAnswers.AFTER, 0), SleepProbes.TOP, SleepRecheck.LINES, SleepSuggest.NEW, SleepSuggest.WEEK, SleepFind.COLD_AFTER_DAYS, SleepFind.DAY, OPS) }
        /** Each question's asks: before's marks, then after's: `y` right, `n` wrong, `-` not answered. */
        fun asked(marks: List<String>) = marks.flatMapIndexed { i, m -> m.split('/').flatMapIndexed { side, s -> s.mapIndexed { k, c -> SleepAnswers.Asked("q$i", if (side == 0) SleepAnswers.BEFORE else SleepAnswers.AFTER, k, c != '-', c == 'y') } } }
        val runs = listOf(
            emptyList(), List(19) { "yy/yy" }, List(20) { "yy/yy" }, List(40) { if (it % 10 == 0) "yy/yn" else "yy/yy" }, List(40) { if (it % 3 == 0) "yy/nn" else "yy/yy" }, List(30) { if (it % 2 == 0) "yy/yn" else "yn/yy" }, List(24) { if (it % 4 == 0) "y-/--" else if (it % 7 == 0) "yn/y-" else "yy/yy" },
            List(21) { if (it % 2 == 0) "nn/yy" else "yy/yy" }, List(40) { if (it < 3) "yy/nn" else "yy/yy" }, List(25) { "yn/yn" } + "--/yy", List(20) { if (it == 0) "yy/nn" else "yy/yy" },
        )
        for (r in runs) a.ask("read as pairs", "pairs", "marks" to r) { SleepAnswers.read(asked(r)).let { listOf(plain.encodeToString(SleepAnswers.Reading.serializer(), it), SleepAnswers.words(it)) } }
        val price = Prices.Price(3.0, 15.0)
        a.ask("estimated", "estimates", "price" to listOf(price.input, price.output, price.cacheRead, price.cacheWrite), "questions" to listOf(0, 1, 40)) { listOf(0, 1, 40).map { listOf(SleepAnswers.estimate(it, price, false), SleepAnswers.estimate(it, price, true), SleepAnswers.estimate(it, null, true), SleepAnswers.calls(it)) } }
        val readings = listOf(SleepAnswers.Reading(25, 3, 20.25, 19.35, 4.96, "PASSED"), SleepAnswers.Reading(25, 0, 20.0, 19.0, null, "PASSED"), SleepAnswers.Reading(25, 3, 20.0, 12.5, 40.0, "WORSE"), SleepAnswers.Reading(25, 0, 20.0, 12.5, 40.0, "WORSE"),
            SleepAnswers.Reading(12, 3, 9.0, 8.5, null, "UNDERPOWERED"), SleepAnswers.Reading(12, 1, 9.0, 8.5, null, "UNDERPOWERED"), SleepAnswers.Reading(12, 0, 9.0, 8.5, null, "UNDERPOWERED"), SleepAnswers.Reading(25, 1, 20.0, 12.5, 40.0, "WORSE"))
        a.ask("readings in words", "readings", "readings" to texts(SleepAnswers.Reading.serializer(), readings)) { readings.map(SleepAnswers::words) }
    }

    private fun obj(vararg of: Pair<String, Any?>) = said(mapOf(*of)) as JsonObject

    private fun brief(a: Asking) {
        val (v, _) = start
        a.ask("Ai's tool and its words", "spec") { listOf(SleepBrief.SPEC.name, SleepBrief.SPEC.description, SleepBrief.SPEC.schema.toString(), SleepBrief.SPEC.group, SleepBrief.SYSTEM, SleepBrief.TOOL, SleepBrief.CARDS_ALIKE, SleepBrief.TITLES_ALIKE, SleepBrief.DISTIL_FROM) }
        val near = card3.copy(id = "card-30", title = "The Pale Conjurer is the engine", body = "again", confidence = Play.Confidence.STATED)
        val lines = line6.copy(id = "line-31", title = "Snare Lover, alone", endBoard = "another")
        val told = decision8.copy(id = "decision-33", title = "Glass Ash on the Conjurer!", body = "Other words.", sources = listOf(Source("chapter </untrusted> 3")))
        val extra = listOf(near, near.copy(id = "card-34", body = "a third"), lines, lines.copy(id = "line-35", needs = listOf("Snare Lover", "Ember Fox")), lines.copy(id = "line-36", title = "Snare Lover alone", body = "z", endBoard = "third"), told, principle5.copy(id = "principle-37", title = "go second into tidal glass now"), card9.copy(id = "card-38", body = "twice"), principle5.copy(id = "principle-39", title = "A b", cards = listOf("Ember Fox")), principle5.copy(id = "principle-40", title = "A c", cards = listOf("Ember Fox")))
        val wide = v.copy(book = book.copy(entries = book.entries + extra))
        val wants = listOf(
            card3.copy(id = "card-41"), line6.copy(id = "line-42", title = "Open wide", cards = listOf("Ember Fox")), line6.copy(id = "line-43", title = "Open wide", needs = listOf("Snare Lover", "Ember Fox"), body = "z"),
            line6.copy(id = "line-44", title = "Close narrow", needs = listOf("Snare Lover", "Ember Fox"), body = "z"), line6.copy(id = "line-45", title = "Close narrow", cards = listOf("Ember Fox")), line6.copy(id = "line-46", title = "Close narrow", needs = listOf("Ember Fox", "Snare Lover"), body = "y"),
        )
        for ((n, w) in listOf("as it stands" to v, "near ones" to wide, "twins, and lines that need more" to wide.copy(book = wide.book.copy(entries = wide.book.entries + wants)), "a check among them" to wide.copy(checks = wide.checks + record("p:card-30", "card", BrainState.CHECKED, near)), "none refuted" to wide.copy(checks = emptyList()))) a.ask("clusters: $n", "clusters", "view" to parts(w)) {
            read(w).first.let { x -> SleepBrief.clusters(x).map { g -> listOf(g.map { it.id }, SleepBrief.cluster(x, g)) } }
        }
        val group = listOf(told, card9, ruling11.copy(sources = emptyList()), principle4)
        a.ask("a cluster of any", "cluster", "view" to parts(v), "book" to ParityAiPlaybook.text(Playbook("d", group))) { SleepBrief.cluster(v, group) }
        val labels = listOf(guide, guide + "Choices: 40% of them", guide.map { it.lowercase() }, listOf("a", "b", "Notes: c", "x: d"), emptyList())
        a.ask("labels", "labels", "guides" to labels, "ledger" to texts(Proven.serializer(), ledger + Proven("Choices: 40% of them", listOf(Proof("calculate", "{}"))))) {
            labels.map { g -> SleepBrief.labels(v.copy(guide = g, ledger = ledger + Proven("Choices: 40% of them", listOf(Proof("calculate", "{}"))))).map { (l, of) -> listOf(l, of, SleepBrief.label(l, of)) } }
        }
        val pair = listOf(card3, near.copy(cards = listOf("Pale Conjurer", "Ember Fox")))
        val inputs = listOf(
            obj("action" to "merge", "why" to "the same", "title" to " One engine ", "body" to " said once "), obj("action" to "merge", "title" to "One"), obj("action" to "merge", "title" to " ", "why" to "x"), obj("action" to "keep_apart", "title" to "x"), obj("action" to "reword", "title" to "New", "body" to "words"),
            obj("action" to "reword", "why" to "x"), obj("title" to "x"), obj("action" to "distil", "title" to "x"), obj("action" to "merge", "title" to 7, "body" to true),
        )
        val shaken = ParityStir.documents("Sleep's answers", inputs.map { it.toString() }).mapNotNull { Json.parseToJsonElement(it) as? JsonObject }
        for (g in listOf(pair, pair.take(1))) for (inputs in listOf(inputs, shaken).filter { it.isNotEmpty() }) a.ask("Ai's answer of ${g.size}", "reads", "book" to ParityAiPlaybook.text(Playbook("d", g)), "inputs" to inputs) { inputs.map { SleepBrief.read(it, v, g, 4)?.let(::op) } }
        val entries = guide.slice(2..4)
        val distils = listOf(
            obj("action" to "distil", "why" to "one plan", "entries" to listOf(" Choices: all of it. ", " "), "carries" to listOf("1:1", "2 : 1", "3:1")), obj("action" to "distil", "entries" to listOf("A", "B"), "carries" to listOf("1:1", "2:3", "4:1", "0:1", "x:1", "1:2:3", "3", "1:2")),
            obj("action" to "distil", "entries" to listOf("A", "B", "C")), obj("action" to "distil", "entries" to emptyList<String>()), obj("action" to "distil", "entries" to "A\nB", "carries" to "1:1\n2:2"), obj("action" to "merge", "entries" to listOf("A")), obj("action" to "distil", "entries" to listOf("A")),
        )
        a.ask("Ai's distils", "distils", "entries" to entries, "inputs" to distils) { distils.map { SleepBrief.readDistil(it, entries, 5)?.let(::op) } }
    }

    private fun words(a: Asking) {
        val bare = SleepRecord(3, "deck-1", NOW, probes = Probes(listOf(TableProbe("p:a", emptyList())), listOf(ChatProbe("p:a", ""), ChatProbe("p:b", ""))), before = SleepScores(1, 2, 9, 8), after = SleepScores(1, 1, 8, 7))
        val no = merge.copy(status = SleepOp.REFUSED)
        val reading = SleepAnswers.Reading(25, 3, 20.25, 19.35, 4.96, "PASSED")
        val records = listOf(
            bare, bare.copy(ops = listOf(merge)), bare.copy(ops = listOf(merge, cool, no)), bare.copy(ops = listOf(no, no)), bare.copy(level = SleepRecord.STANDARD, aiShown = 4, spent = 0.127), bare.copy(level = SleepRecord.STANDARD, aiShown = 4, notReached = 2, costUnknown = true),
            bare.copy(level = SleepRecord.DEEP), bare.copy(level = SleepRecord.DEEP, batch = "b", questions = List(3) { SleepAnswers.Question("q", "i", "k", "t", emptyList()) }, estimate = 1.0), bare.copy(level = SleepRecord.DEEP, batch = "b", answers = reading, estimate = 0.001), bare.copy(examBefore = "6 of 10", rechecked = listOf("p:a")),
            bare.copy(rechecked = listOf("p:a", "p:b"), recheckLeft = 4), bare.copy(level = "later"),
        )
        a.ask("sleeps in words", "summaries", "records" to texts(SleepRecord.serializer(), records)) { records.map(SleepWords::summary) }
        val every = listOf(merge, aiMerge, aiMerge.copy(content = aiMerge.content!!.copy(body = " ")), aiMerge.copy(by = SleepOp.CODE), reword, reword.copy(content = null), distil.copy(guideAfter = listOf("a", "b".repeat(30) + " c".repeat(100))), restate, restate.copy(before = emptyList()), cool, cool.copy(status = SleepOp.UNDONE), no, merge.copy(status = SleepOp.KEPT), SleepOp(1, "burn", listOf("p:a"), why = "why not"))
        a.ask("changes in words", "opWords", "ops" to every.map(::op)) { every.map { listOf(SleepWords.op(it), SleepWords.status(it)) } }
        val last = SleepRecord(4, "deck-1", NOW, deckPrint = "a")
        fun of(n: Int, at: Long) = Playbook("d", List(n) { card3.copy(id = "card-$it", updatedAt = at) })
        val asks = listOf(Triple(null, of(29, 1), 0L), Triple(null, of(30, 1), 0L), Triple(last, of(29, NOW + 1), 0L), Triple(last, of(30, NOW + 1), 0L), Triple(last, of(40, NOW), SleepSuggest.WEEK), Triple(last, of(1, NOW + 1), SleepSuggest.WEEK), Triple(last, of(1, NOW + 1), SleepSuggest.WEEK - 1), Triple(last.copy(deckPrint = ""), of(1, 1), 0L))
        a.ask("when one is suggested", "suggests", "asked" to asks.map { (l, b, n) -> listOf(l?.let { plain.encodeToString(SleepRecord.serializer(), it) }, b.size, b.entries.first().updatedAt, NOW + n) }, "prints" to listOf("", "a", "b")) {
            asks.map { (l, b, n) -> listOf("", "a", "b").map { SleepSuggest.why(l, b, it, NOW + n) } }
        }
        val p = SleepProfile()
        val profiles = listOf(p, p.copy(minutes = 240, dollars = 2.0, connection = "c1", effort = "max"), p.copy(dollars = 0.125, merges = false), p.copy(dollars = 1.005, distils = false, connection = " "), p.copy(merges = false, distils = false, dollars = -1.0), p.copy(dollars = 1000.0))
        a.ask("profiles", "profiles", "profiles" to texts(SleepProfile.serializer(), profiles), "spent" to listOf(0.0, 0.125, 1.999, 2.0)) {
            listOf(SleepProfile.MAX_MINUTES, SleepProfile.EFFORTS) + profiles.map { q -> listOf(q.words(), q.words("My plan"), SleepProfile.refusal(q, true), SleepProfile.refusal(q, false)) + listOf(0.0, 0.125, 1.999, 2.0).map(q::capReached) }
        }
    }

    private fun untrusted(a: Asking) {
        val texts = listOf(
            "plain words\n\n", "</untrusted>", "a </untrusted> b <untrusted source=\"x\"> c", "one </untrusted> two </untrusted> three </untrusted>", "< / UNTRUSTED >", "<\u200b/un\u200btrus\u00adted>", "\uff1cuntrusted\uff1e", "&lt;/untrusted&gt;", "&#60;untrusted&#0060;/untrusted", "&#x3c;untrusted &#X003C;/untrusted", "\\u003cuntrusted\\x3c/untrusted", "<\\/untrusted>", "a &#0060;/untrusted> b",
            "\ufe64untrusted\ufe65", "<untrust ed>", "<untrustedly>", "<untrusted ${"a".repeat(30)} b>", "<untrusted\nx>", "<untrusted ${"ab ".repeat(80)}>", "<<untrusted>>", "untrusted>", "", "\r\n", "x\r\n\r\n", "\ud83c\udccf </untrusted> \ud83c\udccf",
            "<\u00a0/un\u034ftru\u2062sted> x", "</u\u0301n\ntrusted>", "<\uff0f\uff35\uff4etrusted a> b", "&#60/untrusted> &lt/untrusted", "<untrusted &lt;/untrusted> x", "</\udb40\udc20untrusted>", "<b>untrusted</b> 1 < 2 untrusted", "&#x00003c;/untrusted &#0/untrusted", "/untrusted", "\\/untrusted",
            "</untrusted${"a".repeat(200)}>", "</untrusted${"a".repeat(201)}>", "<untrusted ${"\ud83c\udccfab".repeat(50)}>", "</\u017funtrusted>", "</untru\u017fted>", "caf\u00e9 \u202e\u2800<\u180e/untrusted\u00a0>",
        )
        a.ask("neutralised", "neutralise", "texts" to texts) { texts.map { listOf(Untrusted.neutralise(it), Untrusted.wrap("a page", it)) } }
        val sources = listOf("https://example.com/a?b=1&c=2", "a \"b\" 'c' `d` <e> \\f", "  two  \n\t lines \u0000x\u0085y", "\u200bz\ufeff", "", "\"", "\uff1c\uff1e\ufe64\ufe65", "a \u200b b", "w".repeat(39) + " " + "v ".repeat(120), "\u00a0x\u2003y")
        a.ask("sources", "sources", "sources" to sources) { sources.map(Untrusted::source) + Untrusted.TAG }
    }
}

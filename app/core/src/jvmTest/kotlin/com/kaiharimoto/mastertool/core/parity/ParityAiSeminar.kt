package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.seminar.Pause
import com.kaiharimoto.mastertool.core.ai.seminar.Resample16k
import com.kaiharimoto.mastertool.core.ai.seminar.Seminar
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarCodec
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarDuelWatch
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarEvent
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarListening
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarLog
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarPaths
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarRecorder
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarRecovery
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarSearch
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarSource
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarTimeline
import com.kaiharimoto.mastertool.core.ai.seminar.SpeechSegment
import com.kaiharimoto.mastertool.core.ai.seminar.Transcription
import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.CardKind
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelRules
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.Outcome
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.text.DuelWords
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.4b, `seminars`: the person teaching a deck by doing it. What is kept (`SeminarCodec`: kai's stored
 * `ai/seminars/<deck>/<id>.json`, both ways, the first build's shape and a later one's), its files, the log as it happens
 * (`SeminarLog`, `SeminarRecorder`), the duel as it is heard through the person's seat (`SeminarDuelWatch`), the sound
 * (`Resample16k`, `SeminarListening`), one the app closed on (`SeminarRecovery`), and the timeline read and searched. Every
 * word, name, card and duel is made up. The duel's own words are R6.6's: each is handed in with the tables it was said of.
 */
internal object ParityAiSeminar {
    fun lanes(): List<ParityLane> = listOf(seminars())

    private val strs = ParityAiCourse::strs
    private val opt = ParityAiCourse::opt

    private fun speech(s: SpeechSegment): JsonArray = buildJsonArray { add(JsonPrimitive(s.from)); add(JsonPrimitive(s.to)); add(JsonPrimitive(s.text)) }

    private fun speeches(xs: List<SpeechSegment>): JsonArray = buildJsonArray { xs.forEach { add(speech(it)) } }

    private fun refs(r: Map<String, String>): JsonObject = buildJsonObject { r.forEach { (k, v) -> put(k, v) } }

    private fun event(e: SeminarEvent): JsonObject = buildJsonObject { put("at", e.at); put("kind", e.kind); put("words", e.words); put("refs", refs(e.refs)) }

    private fun shorts(xs: ShortArray): JsonArray = buildJsonArray { xs.forEach { add(JsonPrimitive(it.toInt())) } }

    private fun ev(at: Long, kind: String, words: String = "", refs: Map<String, String> = emptyMap()) = SeminarEvent(at, kind, words, refs)

    private fun text(s: Seminar): JsonPrimitive = JsonPrimitive(SeminarCodec.write(s))

    private val stored = listOf(
        "", " ", "{}", "null", "[]", "{\"id\":\" \"}", "{\"id\":\"s1\"}", "{id:s1}", "{\"id\":\"s1\",\"deck\":null,\"events\":null,\"speech\":null}", "{\"id\":\"s1\",\"version\":\"x\"}",
        // The first build to keep one.
        "{\"version\":1,\"id\":\"s1764720000000\",\"title\":\"\",\"deck\":\"d1\",\"deckName\":\"Lanterns\",\"deckPrint\":\"p\",\"startedAt\":1764720000000,\"durationMs\":125000,\"pauses\":[{\"at\":60000,\"forMs\":4000}],\"events\":[{\"at\":5000,\"kind\":\"deck-edit\",\"words\":\"+1 Paper Lantern to Main (now 3)\",\"refs\":{\"card\":\"900000001\",\"section\":\"Main\",\"before\":\"2\",\"after\":\"3\"}},{\"at\":70000,\"kind\":\"mark\",\"words\":\"This matters\",\"refs\":{}}]," +
            "\"speech\":[{\"from\":5000,\"to\":9000,\"text\":\"The third Lantern.\"}],\"transcription\":{\"state\":\"done\",\"upToMs\":125000,\"model\":\"m\",\"language\":\"en\",\"at\":1764720200000},\"dropped\":0}",
        // A later build's: keys and kinds this one does not know, kept or passed over.
        "{\"version\":9,\"id\":\"s2\",\"mood\":1,\"events\":[{\"at\":1,\"kind\":\"sang\",\"words\":\"la\",\"loud\":true,\"refs\":{\"z\":\"1\",\"a\":\"2\"}},{\"kind\":null}],\"speech\":[{\"text\":\"  spaces,\\n lines \\u201cquotes\\u201d \\ud83c\\udccf kept as said  \"},{\"from\":3}],\"transcription\":{\"state\":\"asleep\",\"at\":null},\"pauses\":[{}],\"dropped\":4,\"soundFrom\":120}",
        "{\"id\":\"s3\",\"events\":[{\"refs\":{\"a\":1}}]}", "{\"id\":\"s3\",\"startedAt\":\"5\",\"dropped\":2.5}", "{\"id\":\"s3\",\"speech\":[{\"text\":5}]}",
    )

    private val taught = Seminar(
        id = "s10", deck = "d1", deckName = "Lanterns", durationMs = 4_000_000, events = listOf(
            ev(0, SeminarEvent.PAGE, "Builder"), ev(1_000, SeminarEvent.DECK_OPENED, "Opened Lanterns"), ev(5_000, SeminarEvent.DECK_EDIT, "+1 Paper Lantern to Main (now 3)"), ev(5_000, SeminarEvent.CARD_OPENED, "Moth \"C\""), ev(6_000, SeminarEvent.CARD_SELECTED, "Heron"), ev(7_000, SeminarEvent.GROUPS, "Groups"),
            ev(61_000, SeminarEvent.DUEL_NEW, "A new duel"), ev(62_000, SeminarEvent.OPENING_HAND, "Opening hand: Heron, Owl"), ev(63_000, SeminarEvent.DUEL_MOVE, "Normal Summoned Heron"), ev(64_000, SeminarEvent.DUEL_NOTE, "Ada's note: one\n[00:01] You: \"never said\""), ev(65_000, SeminarEvent.REPLAY, "Its replay"),
            ev(3_600_000, SeminarEvent.MARK, "This matters"), ev(3_700_000, SeminarEvent.PAUSE, "Paused"), ev(3_700_000, SeminarEvent.RESUME, "Went on"), ev(3_800_000, "sang", "\t la\r\n la \u2028x"), ev(-5, SeminarEvent.MARK, ""),
        ),
        speech = listOf(SpeechSegment(5_000, 9_400, "The third lantern, because\nit opens."), SpeechSegment(62_000, 62_900, "Heron first."), SpeechSegment(70_000, 60_000, "Backwards"), SpeechSegment(80_000, 81_000, "  "), SpeechSegment(3_599_000, 3_601_000, "Over the hour, the heron again")),
    )

    private val log: SplitMix get() = SplitMix(41)

    /** A run of things done, drawn: near each other and far, the same card and another, over the page and the deck. */
    private fun doings(r: SplitMix, n: Int): List<JsonObject> {
        var at = 0L
        return (0 until n).map {
            at += listOf(0L, 300L, 1_999L, 2_000L, 2_001L, 5_000L, 5_001L)[r.below(7)]
            when (r.below(4)) {
                0 -> buildJsonObject { put("do", "add"); put("at", at); put("kind", listOf(SeminarEvent.CARD_OPENED, SeminarEvent.CARD_SELECTED, SeminarEvent.PAGE, SeminarEvent.MARK)[r.below(4)]); put("words", "w${r.below(2)}"); put("card", "${r.below(2)}") }
                else -> buildJsonObject { put("do", "edit"); put("at", at); put("card", r.below(5) / 4); put("name", "Heron"); put("section", if (r.below(6) == 0) "Side" else "Main"); put("before", r.below(4)); put("after", r.below(4)) }
            }
        }
    }

    private fun played(l: SeminarLog, doings: List<JsonObject>): List<Boolean> = doings.map { d ->
        fun s(k: String) = (d.getValue(k) as JsonPrimitive).content
        if (s("do") == "add") l.add(SeminarEvent(s("at").toLong(), s("kind"), s("words"), mapOf(SeminarEvent.CARD to s("card"))))
        else l.deckEdit(s("at").toLong(), s("card").toInt(), s("name"), s("section"), s("before").toInt(), s("after").toInt())
    }

    private fun logged(l: SeminarLog, took: List<Boolean>): JsonObject = buildJsonObject { put("events", buildJsonArray { l.events.forEach { add(event(it)) } }); put("dropped", l.dropped); put("took", buildJsonArray { took.forEach { add(JsonPrimitive(it)) } }) }

    // ---- the recorder, driven by hand -----------------------------------------------------------------------------

    private fun deck(vararg main: Int, extra: List<Int> = emptyList(), side: List<Int> = emptyList()) = Deck(main.map(::CardId), extra.map(::CardId), side.map(::CardId))

    private fun ids(d: Deck): JsonArray = buildJsonArray { listOf(d.main, d.extra, d.side).forEach { s -> add(buildJsonArray { s.forEach { add(JsonPrimitive(it.value)) } }) } }

    private fun op(at: Long, name: String, more: kotlinx.serialization.json.JsonObjectBuilder.() -> Unit = {}): JsonObject = buildJsonObject { put("at", at); put("do", name); more() }

    private fun edit(at: Long, a: Deck, b: Deck) = op(at, "deck") { put("before", ids(a)); put("after", ids(b)) }

    private val one = 900_000_001
    private val two = 900_000_002
    private val three = 900_000_003
    private val four = 900_000_004

    private val sessions: List<List<JsonObject>> = listOf(
        listOf(op(5, "mark"), op(5, "pause"), op(5, "resume"), op(9, "deck") { put("before", ids(deck(one))); put("after", ids(deck(two))) }),
        listOf(
            op(1_000, "start"), op(1_500, "start"), op(2_000, "page") { put("words", "Builder") }, op(2_500, "page") { put("words", "Builder") }, op(3_000, "mark"), op(3_000, "mark") { put("words", "Twice") }, op(4_000, "pause"), op(4_500, "pause"), op(5_000, "mark"), op(5_000, "page") { put("words", "Duel") }, edit(5_500, deck(one), deck(two)), op(9_000, "resume"), op(9_500, "resume"), op(9_600, "mark"),
            edit(10_000, deck(one, one), deck(one, one, one)), edit(10_500, deck(one, one, one), deck(one, one)), edit(11_000, deck(one), deck(one, two, two, three)), edit(30_000, deck(one, two), deck(two, one)), edit(31_000, deck(one), deck(one)), edit(40_000, deck(), deck(one, two, three, four)),
            edit(50_000, deck(one, one, side = listOf(two)), deck(one, extra = listOf(three), side = listOf(two, one))), op(60_000, "event") { put("kind", "card-opened"); put("words", "Heron"); put("card", "1") }, op(61_000, "event") { put("kind", "card-opened"); put("words", "Heron"); put("card", "1") }, op(70_000, "sound") { put("from", 340) }, op(80_000, "pause"),
        ),
        // The machine's time put back to before the start.
        listOf(op(1_000, "start"), op(900, "mark"), op(1_200, "mark"), op(1_300, "start"), op(800, "pause")),
        listOf(op(-50, "start"), op(10, "mark"), op(20, "start")),
        listOf(op(0, "start"), op(100, "pause"), op(100, "resume"), op(50, "mark"), op(400, "pause"), op(1_400, "resume"), op(1_500, "mark")),
    )

    private fun nameOf(c: CardId): String? = mapOf(one to "Paper Lantern", two to "Moth \"C\"", three to "Heron")[c.value]

    private fun recorded(ops: List<JsonObject>): JsonObject {
        var now = 0L
        val r = SeminarRecorder("s1", "d1", "Lanterns", "p1") { now }
        fun JsonObject.s(k: String) = (this[k] as? JsonPrimitive)?.content
        fun deckOf(e: JsonElement): Deck = (e as JsonArray).map { s -> (s as JsonArray).map { CardId((it as JsonPrimitive).content.toInt()) } }.let { Deck(it[0], it[1], it[2]) }
        val along = buildJsonArray {
            ops.forEach { o ->
                now = o.s("at")!!.toLong()
                when (o.s("do")) {
                    "start" -> r.start(); "pause" -> r.pause(); "resume" -> r.resume(); "mark" -> o.s("words")?.let { r.mark(it) } ?: r.mark(); "page" -> r.page(o.s("words")!!)
                    "deck" -> r.deck(deckOf(o.getValue("before")), deckOf(o.getValue("after")), ::nameOf); "event" -> r.add(o.s("kind")!!, o.s("words")!!, mapOf(SeminarEvent.CARD to o.s("card")!!)); "sound" -> r.soundFrom = o.s("from")!!.toLong()
                }
                add(buildJsonArray { add(JsonPrimitive(r.running)); add(JsonPrimitive(r.paused)); add(JsonPrimitive(r.elapsed)) })
            }
        }
        return buildJsonObject { put("along", along); put("seminar", text(r.finish(listOf(SpeechSegment(1, 2, " as said "))))); put("bare", text(r.finish())) }
    }

    // ---- the duel ---------------------------------------------------------------------------------------------------

    private val catalog = DuelCatalog { code -> if (code % 5 == 0) null else DuelCardInfo("Heron ${code - 900_000_000}", CardKind.MONSTER) }

    /** A table in a few numbers: enough to know which one a move's words were asked of. */
    private fun mark(s: DuelState): String = s.seats.joinToString("/") { "${it.lp},${it.hand.size},${it.deck.size},${it.gy.size},${it.monsters.count { m -> m != null }},${it.spells.count { m -> m != null }}" } + " ${s.phase.name} ${s.active} ${s.turn}"

    /** Every entry's words from both seats, by the entry, the seat and the tables before and after it. */
    private fun words(games: List<DuelGame>): JsonObject = buildJsonObject {
        games.forEach { g ->
            var s = com.kaiharimoto.mastertool.core.duel.DuelSetup.initial(g.header)
            g.played.forEachIndexed { i, e ->
                val after = (DuelRules.apply(s, e.action, e.seat) as? Outcome.Ok)?.state ?: s
                for (v in listOf(0, 1, 5)) if (i >= g.floor) put("${g.header.id} ${e.i} $v ${mark(s)} > ${mark(after)}", DuelWords.say(s, after, e, v, catalog))
                s = after
            }
        }
    }

    private fun header(id: String, seed: Long, solo: Boolean = false, roll: Boolean = false, named: Boolean = true) = DuelHeader(id = id, seed = SEED + seed, solo = solo, openingRoll = roll, seats = listOf(
        SeatSetup(if (named) "Ada" else "", (1..12).map { 900_000_000 + it }, listOf(900_000_031), deckName = if (named) "Lanterns" else ""), SeatSetup(if (named) "Bo" else " ", (13..24).map { 900_000_000 + it }),
    ))

    /** Every made duel's seed begins so: found in anything a seminar holds, it would be the duel's secret told. */
    private const val SEED = 7_712_039_645_000L

    private class Look(val how: String, val seat: Int, val game: DuelGame?)

    private fun looks(): List<List<Look>> {
        fun hand(g: DuelGame, s: Int, k: Int) = g.state.seats[s].hand[k]
        fun act(g: DuelGame, a: DuelAction, s: Int?) = g.act(a, s).game
        val dealt = DuelGame.start(header("duel-1", 5))
        var g = act(dealt, DuelAction.Phase(DuelPhase.MAIN1), 0)
        g = act(g, DuelAction.Move(hand(g, 0, 0), Place.Zone(0, ZoneKind.MONSTER, 2), CardPosition.FACE_UP_ATK, "normal"), 0)
        g = act(g, DuelAction.Note("this is the extender", seat = 0), 0)
        val a = g
        // The other player's face-down card, their draw and their words: heard as the person's seat sees them.
        g = act(g, DuelAction.Move(hand(g, 1, 0), Place.Zone(1, ZoneKind.SPELL, 0), CardPosition.FACE_DOWN_ATK, "set"), 1)
        g = act(g, DuelAction.Draw(1, 2), 1)
        g = act(g, DuelAction.Move(hand(g, 1, 1), Place.Pile(1, PileKind.DECK, Place.TOP), how = "return"), 1)
        g = act(g, DuelAction.Note("house rule"), null); g = act(g, DuelAction.Note("theirs", seat = 1), 1); g = act(g, DuelAction.Chat(1, "hello"), 1)
        val b = g
        val back = b.undo().undo()
        val other = act(b.undo().undo().undo().undo(), DuelAction.Lp(0, delta = -1000), 0)
        val next = DuelGame.start(header("duel-2", 6, solo = true))
        val blank = DuelGame.start(header("", 7, named = false))
        // A duel that opens with the dice: no hand is seen until who goes first is chosen.
        val waits = DuelGame.start(header("duel-3", 8, roll = true))
        var chosen = waits
        repeat(6) { if (chosen.state.beforeTurnOne) { for (s in 0..1) chosen = chosen.act(DuelAction.OpeningRoll(s), s).game; for (s in 0..1) chosen = chosen.act(DuelAction.GoFirst(s), s).game } }
        val moved = act(chosen, DuelAction.Lp(1, delta = -100), 1)
        return listOf(
            listOf(Look("read", 0, null), Look("read", 0, dealt), Look("read", 0, dealt), Look("read", 0, a), Look("read", 0, b), Look("read", 0, back), Look("read", 0, b), Look("read", 0, other), Look("read", 0, next), Look("read", 0, blank)),
            listOf(Look("read", 1, a), Look("read", 1, b), Look("read", 1, other)), listOf(Look("adopt", 0, dealt), Look("read", 0, a)), listOf(Look("adopt", 0, b), Look("read", 0, b), Look("read", 0, back), Look("read", 0, next)), listOf(Look("adopt", 1, null), Look("read", 1, next), Look("adopt", 0, next)),
            listOf(Look("read", 0, waits), Look("read", 0, chosen), Look("read", 0, moved)), listOf(Look("adopt", 1, waits), Look("read", 1, moved)), listOf(Look("read", 0, a), Look("read", 1, b)), listOf(Look("read", 5, a)), listOf(Look("read", 0, b), Look("read", 0, b.undo())),
        )
    }

    private fun watched(ls: List<Look>): JsonArray {
        var seat = 0
        val w = SeminarDuelWatch { seat }
        return buildJsonArray { ls.forEach { l -> seat = l.seat; add(buildJsonArray { (if (l.how == "adopt") w.adopt(l.game, catalog) else w.read(l.game, catalog)).forEach { s -> add(buildJsonObject { put("kind", s.kind); put("words", s.words); put("refs", refs(s.refs)) }) } }) } }
    }

    private fun seminars(): ParityLane {
        val c = ParityAiCourse.Cases()
        for (t in stored + ParityStir.documents("seminars", stored)) c.ask("kept", { put("text", t) }, opt(SeminarCodec.read(t)?.let(SeminarCodec::write)))
        c.ask("kept", { put("text", JsonNull) }, opt(SeminarCodec.read(null)?.let(SeminarCodec::write)))
        for (d in listOf("d1", "", " ", "A deck/..")) for (i in listOf("s1", "x y")) c.ask("paths", { put("deck", d); put("id", i) }, strs(listOf(SeminarPaths.dir(d), SeminarPaths.path(d, i), SeminarPaths.audioDir(d), SeminarPaths.audio(d, i), SeminarPaths.working(d, i), SeminarPaths.duelsDir(d, i), SeminarPaths.duel(d, i, "duel 1"))))
        for ((n, s) in listOf(1764720000000L to 0, 5L to 2, 5L to -1)) c.ask("id", { put("now", n); put("salt", s) }, JsonPrimitive(SeminarPaths.id(n, s)))
        // The log.
        val r = log
        repeat(14) { val ds = doings(r, 24); val l = SeminarLog(); val took = played(l, ds); c.ask("log", { put("full", false); put("doings", JsonArray(ds)) }, logged(l, took)) }
        // At the very moment a repeat stops being one, and another card opened at once.
        fun opened(at: Long, kind: String, card: Int) = buildJsonObject { put("do", "add"); put("at", at); put("kind", kind); put("words", "w"); put("card", "$card") }
        val close = listOf(SeminarEvent.CARD_OPENED, SeminarEvent.CARD_SELECTED, SeminarEvent.PAGE).flatMapIndexed { i, k -> val t = i * 100_000L; listOf(opened(t, k, 1), opened(t + 2_000, k, 1), opened(t + 2_001, k, 1), opened(t + 2_100, k, 2), opened(t + 2_100, k, 1)) }
        SeminarLog().let { l -> val took = played(l, close); c.ask("log", { put("full", false); put("doings", JsonArray(close)) }, logged(l, took)) }
        // A log one short of full: what is past the bound counted, what coalesces still kept.
        val ends = listOf(doings(SplitMix(3), 6), doings(SplitMix(4), 9))
        for (ds in ends) {
            val l = SeminarLog(List(SeminarLog.MOST - 1) { SeminarEvent(-100_000, "filler") })
            val took = played(l, ds)
            c.ask("log", { put("full", true); put("doings", JsonArray(ds)) }, buildJsonObject { put("events", buildJsonArray { l.events.drop(SeminarLog.MOST - 1).forEach { add(event(it)) } }); put("dropped", l.dropped); put("took", buildJsonArray { took.forEach { add(JsonPrimitive(it)) } }) })
        }
        for ((b, a) in listOf(0 to 1, 3 to 0, 2 to 2, 1 to 3)) c.ask("edited", { put("before", b); put("after", a) }, strs(listOf(SeminarLog.editWords("Heron", "Main", b, a), SeminarLog.triedWords("Heron", "Main", b, a, b))))
        for (ops in sessions) c.ask("recorded", { put("ops", JsonArray(ops)) }, recorded(ops))
        for ((a, b) in listOf(deck() to deck(), deck(one, two, one) to deck(two, one, three), deck(one, extra = listOf(one)) to deck(extra = listOf(one, one), side = listOf(one)))) c.ask("changes", { put("before", ids(a)); put("after", ids(b)) }, buildJsonArray { SeminarRecorder.changes(a, b).forEach { x -> add(strs(listOf("${x.card.value}", x.section.displayName, "${x.before}", "${x.after}"))) } })
        // The duel.
        for (ls in looks()) {
            val games = ls.mapNotNull { it.game }
            c.ask("watch", { put("looks", buildJsonArray { ls.forEach { l -> add(buildJsonObject { put("how", l.how); put("seat", l.seat); put("game", l.game?.let { JsonPrimitive(DuelCodec.encode(it.record())) } ?: JsonNull) }) } }); put("words", words(games)) }, watched(ls))
        }
        // The sound.
        val s = SplitMix(12)
        for (rate in listOf(16_000, 44_100, 48_000, 22_050, 96_000)) {
            val blocks = listOf(0, 1, 5, 40, 2, 97, 64).map { n -> ShortArray(n) { (s.below(65_536) - 32_768).toShort() } }
            val x = Resample16k(rate)
            c.ask("resample", { put("rate", rate); put("blocks", buildJsonArray { blocks.forEach { add(shorts(it)) } }) }, buildJsonArray { blocks.forEach { add(shorts(x.push(it))) }; add(shorts(x.flush())); add(shorts(x.flush())); add(shorts(x.push(blocks[3]))) })
        }
        c.ask("resample", { put("rate", 8_000); put("blocks", JsonArray(emptyList())) }, if (runCatching { Resample16k(8_000) }.isFailure) JsonNull else JsonPrimitive("made"))
        for (n in listOf(0, 1, 1_599, 1_600, 1_601, 4_000)) {
            val sound = IntArray(n) { s.below(2_001) - 1_000 }
            c.ask("levels", { put("n", n); put("samples", buildJsonArray { sound.take(1_700).forEach { add(JsonPrimitive(it)) } }) }, buildJsonArray { SeminarListening.levels(FloatArray(minOf(n, 1_700)) { sound[it] / 1000f }).forEach { add(ParityJson.double(it)) } })
        }
        fun quiet(n: Int, dips: Map<Int, Int>) = DoubleArray(n) { (dips[it] ?: 9) / 100.0 }
        for ((n, dips) in listOf(0 to emptyMap(), 5 to emptyMap(), 150 to emptyMap(), 199 to mapOf(100 to 1), 200 to emptyMap(), 201 to emptyMap(), 230 to mapOf(205 to 1), 279 to mapOf(278 to 1), 280 to mapOf(200 to 2, 260 to 2), 281 to mapOf(280 to 0), 400 to mapOf(199 to 0, 200 to 3, 279 to 4), 400 to mapOf(250 to 1, 270 to 1, 300 to 0), 400 to emptyMap<Int, Int>())) for (e in listOf(false, true)) {
            c.ask("cut", { put("n", n); put("dips", buildJsonArray { dips.forEach { (k, v) -> add(ParityAiCourse.ints(listOf(k, v))) } }); put("ended", e) }, JsonPrimitive(SeminarListening.cut(quiet(n, dips), e)))
        }
        for (l in listOf(emptyList(), listOf(0), listOf(4), listOf(5, 0), listOf(4, 4))) c.ask("heard", { put("levels", ParityAiCourse.ints(l)) }, JsonPrimitive(SeminarListening.heard(DoubleArray(l.size) { l[it] / 1000.0 })))
        val raw = listOf(Triple(0L, 150L, " Heron first. "), Triple(150L, 90L, "backwards"), Triple(-20L, 5_000L, "past both ends"), Triple(200L, 300L, "[BLANK]"), Triple(200L, 300L, "(music)"), Triple(200L, 300L, "*hums*"), Triple(200L, 300L, "[one] and (two)"), Triple(200L, 300L, "  "), Triple(200L, 300L, "*"), Triple(200L, 300L, "(half]"), Triple(9_000L, 9_100L, "after the end"))
        c.ask("place", { put("start", 20_000); put("end", 45_000); put("raw", buildJsonArray { raw.forEach { (a, b, t) -> add(buildJsonArray { add(JsonPrimitive(a)); add(JsonPrimitive(b)); add(JsonPrimitive(t)) }) } }) }, speeches(SeminarListening.place(20_000, 45_000, raw.map { (a, b, t) -> SeminarListening.Raw(a, b, t) })))
        val kept = listOf(SpeechSegment(0, 5, "a"), SpeechSegment(10, 15, "b"), SpeechSegment(8, 9, "c"), SpeechSegment(10, 11, "d"))
        val more = listOf(SpeechSegment(12, 13, "e"), SpeechSegment(10, 20, "f"), SpeechSegment(3, 4, "g"))
        for (at in listOf(0L, 9L, 10L, 11L, 99L)) for ((a, b) in listOf(kept to more, kept to emptyList(), emptyList<SpeechSegment>() to more)) c.ask("merge", { put("kept", speeches(a)); put("added", speeches(b)); put("at", at) }, buildJsonArray { add(speeches(SeminarListening.merge(a, at, b))); add(speeches(SeminarListening.withTail(a, b, at))) })
        // One the app closed on.
        val short = taught.copy(durationMs = 100, speech = emptyList(), events = taught.events.take(2), title = "short")
        val said = short.copy(speech = taught.speech, transcription = Transcription(Transcription.PARTIAL, 9, "m", "en", 3), durationMs = 90, title = "said")
        val closed = short.copy(events = short.events + SeminarEvent(100, SeminarEvent.PAUSE, SeminarRecovery.CLOSED))
        for (w in listOf(short, taught, said, closed, short.copy(events = emptyList()), short.copy(events = listOf(SeminarEvent(1, SeminarEvent.MARK, SeminarRecovery.CLOSED))))) for (y in listOf(null, short.copy(title = "same", transcription = Transcription(Transcription.DONE)), taught, said)) {
            val p = SeminarRecovery.promote(w, y)
            c.ask("recovered", { put("working", text(w)); put("synced", y?.let { text(it) } ?: JsonNull) }, buildJsonObject { put("kept", text(p)); put("was", SeminarRecovery.interrupted(w)); put("is", SeminarRecovery.interrupted(p)) })
        }
        // The timeline.
        for ((a, b) in listOf(0L to Long.MAX_VALUE, -9L to 5_000L, 5_000L to 5_001L, 62_000L to 70_000L, 9L to 9L)) c.ask("timeline", { put("seminar", text(taught)); put("from", a); put("to", b) }, buildJsonObject { put("lines", buildJsonArray { SeminarTimeline.lines(taught, a, b).forEach { l -> add(buildJsonArray { add(JsonPrimitive(l.at)); add(JsonPrimitive(l.text)) }) } }); put("render", SeminarTimeline.render(taught, a, b)) })
        val firstTwo = SeminarTimeline.lines(taught, 0, Long.MAX_VALUE).take(2).sumOf { it.text.length } + 1
        for (m in listOf(40, 60, 61, 62, 150, 400, firstTwo - 1, firstTwo, firstTwo + 1, SeminarTimeline.CHUNK)) c.ask("chunks", { put("seminar", text(taught)); put("most", m) }, buildJsonArray { SeminarTimeline.chunks(taught, m).forEach { x -> add(buildJsonArray { add(JsonPrimitive(x.from)); add(JsonPrimitive(x.to)); add(JsonPrimitive(x.text)) }) } })
        c.ask("chunks", { put("seminar", text(Seminar(id = "e"))); put("most", 100) }, buildJsonArray { SeminarTimeline.chunks(Seminar(id = "e"), 100).forEach { add(JsonPrimitive(it.text)) } })
        for (m in listOf(-1L, 0L, 999L, 59_999L, 61_000L, 3_599_999L, 3_600_000L, 36_061_000L)) c.ask("moment", { put("ms", m) }, strs(listOf(SeminarTimeline.clock(m), SeminarTimeline.moment(m), SeminarTimeline.span(m, m + 1_000), SeminarTimeline.span(m, m), SeminarTimeline.span(m, 0))))
        for (t in listOf("", "a\nb", "\n\na\r\n\t b\u2029", " a  b ", "a\u0085b")) c.ask("flat", { put("text", t) }, JsonPrimitive(SeminarTimeline.flat(t)))
        for (k in SeminarEvent.KINDS + listOf("", "sang")) c.ask("area", { put("kind", k) }, JsonPrimitive(SeminarTimeline.area(ev(0, k))))
        // Searched, and cited.
        val shelf = listOf(taught, taught.copy(id = "s2", deck = "d2", events = taught.events.take(5), speech = taught.speech.take(2)), Seminar(id = "s1", deck = "d1", speech = listOf(SpeechSegment(1, 2, "Heron, heron; HERONS!"))))
        for (q in listOf("", "?!", "heron", "HERON first", "lantern main", "her", "eron", "zebra", "you", "00 heron")) for (m in listOf(SeminarSearch.MOST, 2)) c.ask("search", { put("seminars", buildJsonArray { shelf.forEach { add(text(it)) } }); put("query", q); put("most", m) }, buildJsonArray { SeminarSearch.search(shelf, q, m).forEach { h -> add(strs(listOf(h.source, h.seminar, h.deck, "${h.at}", h.text, "${h.score}"))) } })
        for (t in listOf("", "One two ONE", "\u00c9t\u00e9 \u0130x", "a-b_c1 \u0661", "\ud83c\udccfx")) c.ask("words", { put("text", t) }, strs(SeminarSearch.words(t)))
        for (x in listOf("seminar:s1@01:02", "seminar:s1@1:02:03", "seminar:a@b@00:05", "seminar:@01:02", "seminar:s1", "seminar:s1@5", "seminar:s1@1:2:3:4", "seminar:s1@x:02", "seminar:s1@", "s1@01:02", "Seminar:s1@01:02", "seminar:s1@-1:02", "seminar:s1@01:02 ", SeminarSource.of("s9", 3_661_000))) c.ask("source", { put("source", x) }, SeminarSource.parse(x)?.let { (i, ms) -> strs(listOf(i, "$ms", SeminarSource.of(i, ms))) } ?: JsonNull)
        c.ask("constants", {}, strs(SeminarEvent.KINDS + listOf(SeminarEvent.WHERE, SeminarPaths.FOLDER, SeminarPaths.AUDIO, SeminarPaths.WORKING, SeminarSource.PREFIX, SeminarLog.PEAK, SeminarRecovery.CLOSED, Transcription.NONE, Transcription.PARTIAL, Transcription.DONE, "${Seminar.VERSION}", "${SeminarLog.MOST}", "${SeminarLog.BURST_MS}", "${SeminarLog.REPEAT_MS}", "${SeminarRecorder.MANY}", "${SeminarSearch.MOST}", "${SeminarTimeline.CHUNK}",
            "${Resample16k.RATE}", "${SeminarListening.RATE}", "${SeminarListening.FRAME_MS}", "${SeminarListening.MIN_MS}", "${SeminarListening.MAX_MS}", "${SeminarListening.SILENT}")))
        return ParityLane("seminars", "core/ai/seminar: the person teaching a deck by doing it, kept, recorded, heard, recovered, read and searched", c.all)
    }
}

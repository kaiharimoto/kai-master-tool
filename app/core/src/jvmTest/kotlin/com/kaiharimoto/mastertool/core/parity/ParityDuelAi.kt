package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookSearch
import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.CardKind
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelEntry
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelRecord
import com.kaiharimoto.mastertool.core.duel.DuelSight
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.DuelTally
import com.kaiharimoto.mastertool.core.duel.HouseRuling
import com.kaiharimoto.mastertool.core.duel.HouseRulingBook
import com.kaiharimoto.mastertool.core.duel.HouseRulingCodec
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.Shortcuts
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.ai.AiCue
import com.kaiharimoto.mastertool.core.duel.ai.AiTable
import com.kaiharimoto.mastertool.core.duel.ai.Combo
import com.kaiharimoto.mastertool.core.duel.ai.ComboRecorder
import com.kaiharimoto.mastertool.core.duel.ai.ComboRunner
import com.kaiharimoto.mastertool.core.duel.ai.DuelBrief
import com.kaiharimoto.mastertool.core.duel.ai.DuelGuide
import com.kaiharimoto.mastertool.core.duel.ai.DuelMoves
import com.kaiharimoto.mastertool.core.duel.ai.DuelPosition
import com.kaiharimoto.mastertool.core.duel.ai.DuelTriggers
import com.kaiharimoto.mastertool.core.duel.ai.Happening
import com.kaiharimoto.mastertool.core.duel.ai.Secrets
import com.kaiharimoto.mastertool.core.duel.ai.Trigger
import com.kaiharimoto.mastertool.core.duel.ai.Watch
import com.kaiharimoto.mastertool.core.duel.effects.Chooser
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.FxTag
import com.kaiharimoto.mastertool.core.duel.effects.catalog
import com.kaiharimoto.mastertool.core.duel.net.DuelHost
import com.kaiharimoto.mastertool.core.duel.net.Line
import com.kaiharimoto.mastertool.core.duel.net.Windows
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/*
 * R6.6b, what Ai reads and may do at a duel (docs/rust/REMAINING.md): the table in words, the moves on offer, the names
 * that may not be said, the watches, combos recorded and redacted, and a table that asks the other seat. Tables and
 * their made-up pool from `ParityTables`; whole logs from its actions and from `ParityDuel.walk`.
 *
 * Every table and every log is asked beside its twin, whose cards the seat never saw are dealt otherwise: what the twin
 * answers otherwise is written under `twin`, and an empty one is the rule kept that nothing hidden is ever told.
 */
internal object ParityDuelAi {
    fun lanes(): List<ParityLane> = listOf(brief(), moves(), secrets(), triggers(), combos(), table())

    private val T = ParityTables
    private val W = ParityDuelText
    private val json = DuelCodec.json

    private val JsonElement.string: String get() = jsonPrimitive.content
    private fun JsonObject.int(key: String): Int = getValue(key).jsonPrimitive.int
    private fun JsonObject.intOr(key: String): Int? = get(key)?.jsonPrimitive?.intOrNull
    private fun JsonObject.text(key: String): String = getValue(key).jsonPrimitive.content
    private fun words(e: JsonElement?): List<String> = e?.jsonArray?.map { it.string }.orEmpty()

    /** The pool with every fact a brief prints of some of its cards. */
    val rich: Map<Int, DuelCardInfo> = T.pool + listOf(
        T.WYRM to T.pool.getValue(T.WYRM).copy(level = 8, attribute = "LIGHT", race = "Dragon", typeLine = "Normal Monster"),
        T.MAGE to T.pool.getValue(T.MAGE).copy(level = 7, attribute = "DARK", race = "Spellcaster", typeLine = " Monster"),
        T.ENGINE to T.pool.getValue(T.ENGINE).copy(level = 12, xyz = true, attribute = "LIGHT", race = "Machine", typeLine = "XYZ Effect Monster"),
        T.ANGLER to T.pool.getValue(T.ANGLER).copy(linkRating = 4, level = 1, attribute = "DARK", race = "Cyberse", typeLine = "Link Monster Card"),
        T.SCALE to T.pool.getValue(T.SCALE).copy(level = 4, scale = 1, typeLine = "Pendulum Normal Monster"),
        T.GATE to T.pool.getValue(T.GATE).copy(level = 6, scale = 8, attribute = "WIND"),
        T.BLOOM to T.pool.getValue(T.BLOOM).copy(level = 3, typeLine = " ", def = null),
        T.FENNEL to DuelCardInfo("Battle Fennel", CardKind.MONSTER),
        T.LANTERN to DuelCardInfo("Dice Lantern", CardKind.MONSTER, typeLine = "Monster"),
        T.PLUMS to DuelCardInfo("Pot of Plums", CardKind.SPELL),
        T.HERALD to T.pool.getValue(T.HERALD).copy(link = true, def = 100),
    )
    val catalog = DuelCatalog { rich[it] }

    // ---- a log ----------------------------------------------------------------------------------------------------

    fun person(seat: Int? = null) = Provenance(Provenance.PERSON, eyes = "both", aiSeat = seat)
    fun ai(seat: Int?, engine: String? = null) = Provenance(Provenance.AI, aiSeat = seat, aiKnows = "self", engine = engine)
    private val table = Provenance(Provenance.TABLE)

    /** Whose move an action is, as a table reads it off the action. */
    private fun mover(s: DuelState, a: DuelAction): Int? = when (a) {
        is DuelAction.Move -> s.cards[a.uid]?.owner
        is DuelAction.Position -> s.cards[a.uid]?.controller
        is DuelAction.Counter -> s.cards[a.uid]?.controller
        is DuelAction.Draw -> a.seat
        is DuelAction.Token -> a.seat
        is DuelAction.Lp -> a.seat
        is DuelAction.Reveal -> a.seat
        is DuelAction.ChainAdd -> a.seat
        is DuelAction.Attack -> a.seat
        is DuelAction.Lock -> a.seat
        else -> s.active
    }

    /** A table's own actions as the log of a duel, each move its mover's, the makers dealt round. */
    fun game(t: ParityTables.Table, vararg more: DuelAction): DuelGame {
        var g = DuelGame.of(DuelRecord(t.header))
        val makers = listOf(null, person(), ai(1), ai(0), ai(null), table, ai(1, "search-v0"))
        (t.setup + more).forEachIndexed { k, a ->
            val by = makers[k % makers.size]
            val r = g.act(listOf(a), if (k % 9 == 8) null else mover(g.state, a), at = 1_000L + k, by = by)
            check(r.ok) { "${t.name}: $a: ${r.problem}" }
            g = r.game
        }
        return g
    }

    fun recordText(g: DuelGame) = DuelCodec.encode(g.record())
    fun read(text: String): DuelGame = DuelGame.of(checkNotNull(DuelCodec.decode(text)))

    /** The uids [seat] has seen after any entry of [g], shown to it for a moment, or a token's. */
    private fun everSeen(g: DuelGame, seat: Int): Set<Int> = (0..g.entries.size).flatMap { n ->
        val s = g.stateAt(n)
        val shown = (g.entries.getOrNull(n)?.action as? DuelAction.Reveal)?.takeIf { it.to == null || it.to == seat }?.uids.orEmpty()
        s.cards.keys.filter { s.cards.getValue(it).token || DuelSight.sees(s, it, seat) } + shown
    }.toSet()

    /**
     * The same log with the cards [seat] never saw dealt the other way about, each seat's among its own Deck or Extra Deck;
     * without [own], the other seat's alone: a combo's step names a card of one's own Deck, which a player knows by its list.
     */
    fun twin(g: DuelGame, seat: Int, own: Boolean): DuelRecord {
        val seen = everSeen(g, seat)
        val first = DuelGame.of(DuelRecord(g.header)).state.cards
        val hidden = first.keys.filter { it !in seen && (own || first.getValue(it).owner != seat) }
        fun main(uid: Int) = (uid - 1) % DuelState.SEAT_UIDS < g.header.seats[(uid - 1) / DuelState.SEAT_UIDS].main.size
        val next = hidden.groupBy { (it - 1) / DuelState.SEAT_UIDS to main(it) }.values
            .flatMap { some -> some.zip(some.map { first.getValue(it).code }.reversed()) }.toMap()
        val seats = g.header.seats.mapIndexed { i, st ->
            val all = (st.main + st.extra).mapIndexed { n, code -> next[1 + i * DuelState.SEAT_UIDS + n] ?: code }
            st.copy(main = all.take(st.main.size), extra = all.drop(st.main.size))
        }
        return g.record().copy(header = g.header.copy(seats = seats))
    }

    /** One thing asked of a log: [op] of every line in [lines], for [seat]. */
    private class Ask(val op: String, val seat: Int, val lines: List<JsonElement>, val more: JsonObject = JsonObject(emptyMap()), val ask: (DuelGame, JsonObject) -> JsonElement)

    private fun atLog(name: String, text: String, asks: List<Ask>, twins: Boolean = true, own: Boolean = true): ParityCase {
        val g = read(text)
        val others = asks.map { it.seat }.distinct().associateWith { if (twins) DuelCodec.encode(twin(g, it, own)) else null }
        return ParityCase(
            name,
            buildJsonObject {
                put("op", "log"); put("record", text); put("catalog", T.catalogJson(rich))
                if (twins) put("twins", JsonObject(others.entries.associate { (k, v) -> k.toString() to JsonPrimitive(v) }))
                put("asks", buildJsonArray {
                    asks.forEach { a -> add(buildJsonObject { put("op", a.op); put("seat", a.seat); put("lines", JsonArray(a.lines)); a.more.forEach { (k, v) -> put(k, v) } }) }
                })
            },
            buildJsonArray {
                asks.forEach { a ->
                    val answers = a.lines.map { l -> T.or { a.ask(g, l.jsonObject) } }
                    add(buildJsonObject {
                        put("answers", JsonArray(answers))
                        others[a.seat]?.let { t ->
                            val other = read(t)
                            put("twin", buildJsonObject {
                                a.lines.forEachIndexed { i, l -> val said = T.or { a.ask(other, l.jsonObject) }; if (said != answers[i]) put(i.toString(), said) }
                            })
                        }
                    })
                }
            },
        )
    }

    private fun line(build: kotlinx.serialization.json.JsonObjectBuilder.() -> Unit): JsonObject = buildJsonObject(build)
    private fun lines(list: List<Line>): JsonArray = buildJsonArray { list.forEach { l -> add("${l.i} ${l.seat} ${l.chat} ${l.turn} ${l.at} ${l.text}") } }

    /** Every table the words are asked on, by name. */
    val tables: List<ParityTables.Table> = listOf(
        T.bare, T.main, T.battle, T.leak, T.leakBattle, T.leakTheirs, T.crowd, T.chain, T.bareLink, T.proposal, T.proposalEnd, T.solo, T.full,
        T.opening, T.rolled, T.chosen, T.tied, T.tiedAgain, T.stranger, T.over, T.hands, T.scaled, T.worked, T.workedChain, T.workedBattle, T.odd, T.standby, T.emptied,
    )

    /** A table where the log names what the seat may see and no more: a chain on hidden cards, arrows, an attack, a lock. */
    val told = T.leakBattle.plus(
        "laid to leak, a chain and arrows",
        DuelAction.Attack(0, T.uid(0, 5), T.uid(1, 0)), DuelAction.Attack(0, T.uid(0, 5), null),
        DuelAction.Lock(1, "No more made-up Traps"),
        DuelAction.ChainAdd(1, T.uid(1, 8)), DuelAction.ChainAdd(0, T.uid(0, 2), " a note of my own ", listOf(T.uid(1, 4))), DuelAction.Negate(0, 1),
        DuelAction.Thinking(1), DuelAction.Target(0, T.uid(0, 5), listOf(T.uid(1, 0), T.uid(1, 5))),
    )

    // ---- duel-brief -------------------------------------------------------------------------------------------------

    private val book = HouseRulingBook(
        listOf(
            HouseRuling("a", "Draw for the turn in the Draw Phase."),
            HouseRuling("b", "It misses its timing here.", T.MAGE, "Dusk Mage", 7L),
            HouseRuling("c", "Never answered.", T.BLADES, "Blades of Baffling Light"),
            HouseRuling("d", "A made-up ruling with no name.", T.WYRM),
        ),
    )

    private fun position(p: PlaybookSearch.Position): JsonElement = buildJsonObject {
        put("hand", T.words(p.hand)); put("mine", T.words(p.mine)); put("theirs", T.words(p.theirs))
        put("first", p.first?.let { JsonPrimitive(it) } ?: JsonNull); put("against", W.text(p.against))
    }

    private fun told(s: DuelState, g: DuelGame?, l: JsonObject, secret: Long): JsonElement {
        val viewer = l.intOr("viewer")
        val seat = l.intOr("seat")
        return JsonPrimitive(
            DuelBrief.describe(
                s, viewer, catalog, secret, seat,
                tally = g?.let { DuelTally.of(it, catalog, viewer) },
                rulings = if ("rulings" in l) book else HouseRulingBook(),
                history = g?.let { DuelBrief.turnLines(it, viewer, catalog, cap = l.int("cap")) }.orEmpty(),
            ),
        )
    }

    private fun views(seat: Int): List<JsonObject> = listOf(line { put("viewer", seat); put("seat", seat); put("rulings", 1) }, line { put("viewer", seat) })

    private fun brief(): ParityLane = ParityLane(
        "duel-brief",
        "DuelBrief.describe, priority, facts, since, aisOwn, turnLines; DuelPosition.of; AiCue.primary; AiTable.refusal; DuelGuide.block, entries, cut; HouseRulingBook.about",
        buildList {
            for (t in tables + told) {
                add(W.atTable("the table in words: ${t.name}", t, (0..1).flatMap { seat ->
                    listOf(
                        ParityDuelText.Ask("brief", seat, views(seat)) { s, l -> told(s, null, l.jsonObject, t.secret) },
                        ParityDuelText.Ask("position", seat, listOf(line { put("viewer", seat) }, line { put("viewer", seat); put("against", "other") })) { s, l ->
                            position(DuelPosition.of(s, seat, l.jsonObject.intOr("viewer"), catalog, l.jsonObject["against"]?.string))
                        },
                    )
                }, twin = true, pool = rich))
                add(W.atTable("the whole table in words: ${t.name}", t, listOf(
                    ParityDuelText.Ask("brief", 0, listOf(line { put("rulings", 1) }, line { put("seat", 1) })) { s, l -> told(s, null, l.jsonObject, t.secret) },
                    ParityDuelText.Ask("position", 1, listOf(line {})) { s, _ -> position(DuelPosition.of(s, 1, null, catalog)) },
                ), pool = rich))
            }
            for ((name, text) in logs) add(atLog("the turn so far: $name", text, (0..1).flatMap { seat ->
                val n = read(text).cursor
                listOf(
                    Ask("brief", seat, listOf(line { put("viewer", seat); put("seat", seat); put("cap", 40) }, line { put("viewer", seat); put("seat", seat); put("cap", 3) })) { g, l -> told(g.state, g, l, g.header.seed) },
                    Ask("since", seat, listOf(0, n / 2, n - 1, n).distinct().filter { it >= 0 }.flatMap { from -> (0..1).map { a -> line { put("from", from); put("ai", a) } } }) { g, l ->
                        lines(DuelBrief.since(g, l.int("from"), l.int("ai"), seat, catalog))
                    },
                )
            }))
            for ((name, text) in logs.take(4)) add(atLog("everything read of a log: $name", text, listOf(
                Ask("whole", 0, listOf(line { put("cap", 40) })) { g, l -> told(g.state, g, l, g.header.seed) },
                Ask("own", 0, listOf(line { put("ai", 0) }, line { put("ai", 1) })) { g, l -> JsonArray(g.entries.map { JsonPrimitive(if (DuelBrief.aisOwn(it, l.int("ai"))) 1 else 0) }) },
            ), twins = false))
            add(ParityCase("the numbers and words other code reads by name", buildJsonObject { put("op", "constants") }, buildJsonArray {
                add(T.ints(listOf(DuelGuide.GUIDE_BUDGET, DuelGuide.ENTRY_CAP, DuelGuide.COMBO_BUDGET, DuelGuide.COMBO_CAP))); add(T.ints(listOf(DuelMoves.CAP, 40)))
                add(T.words(listOf(Watch.BY_OPPONENT, Watch.BY_SELF, Watch.BY_ANY, Watch.UNTIL_DUEL, Watch.UNTIL_TURN))); add(T.words(listOf(Windows.OFF, Windows.ACTIVATIONS, Windows.SUMMONS, Windows.ALWAYS, Windows.FULL)))
                add(T.words(listOf(Provenance.PERSON, Provenance.AI, Provenance.GUEST, Provenance.TABLE))); add(T.words(AiTable.TABLE_TOOLS)); add(T.words(AiTable.COMBO_ON_TABLE)); add(T.words(listOf(HouseRulingCodec.PATH)))
            }))
            add(ParityCase("the cue the log leads with", buildJsonObject { put("op", "cue") }, JsonArray(cues().map { JsonPrimitive(it) })))
            val tools = AiTable.TABLE_TOOLS.toList() + listOf("duel_combo", "duel_records", "duel_ruling", "", "card_info")
            add(ParityCase("what Ai may touch at a networked table", buildJsonObject { put("op", "refusal"); put("tools", T.words(tools)) }, JsonArray(tools.flatMap { tool ->
                listOf(null, "record", "run", "list").flatMap { a -> listOf(true, false).map { net -> W.text(AiTable.refusal(tool, a, net)) } }
            })))
            for ((i, c) in guides.withIndex()) add(ParityCase("a guide at the table ${i + 1}", buildJsonObject {
                put("op", "guide"); put("deck", c.deck); put("guide", c.guide); put("combos", JsonArray(c.combos.map { JsonPrimitive(comboText(it)) })); put("theirs", c.theirs)
                put("budgets", T.ints(listOf(c.budget, c.combo)))
            }, buildJsonObject {
                put("block", DuelGuide.block(c.deck, c.guide, c.combos, c.theirs, c.budget, c.combo)); put("entries", T.words(DuelGuide.entries(c.guide)))
            }))
            for (text in ParityStir.texts("duel-guide", guides.map { it.guide }, listOf("- ", "\n- ", "\n", " - ", "\r\n", "-"))) add(ParityCase("a guide of any shape: ${ParityJson.sha256(text.encodeToByteArray()).take(12)}", buildJsonObject {
                put("op", "guide"); put("deck", ""); put("guide", text); put("combos", JsonArray(emptyList())); put("theirs", false); put("budgets", T.ints(listOf(200, 100)))
            }, buildJsonObject { put("block", DuelGuide.block("", text, emptyList(), false, 200, 100)); put("entries", T.words(DuelGuide.entries(text))) }))
            val cuts = listOf("a word or two, ", "one, two; three: four", "onelongwordwithnospaceatall", "ab cdefghijklmnop", "  padded  ", "", "a, b, c, d, e, f", "ab\ud83c\udccf cards")
            add(ParityCase("words cut to a length", buildJsonObject { put("op", "cut"); put("texts", T.words(cuts)); put("caps", T.ints(listOf(1, 2, 8, 12, 40))) }, JsonArray(cuts.flatMap { c ->
                listOf(1, 2, 8, 12, 40).map { cap -> JsonPrimitive(DuelGuide.cut(c, cap)) }
            })))
        },
    )

    private fun cues(): List<String> = buildList {
        for (flags in 0 until 16) for (top in listOf(null, 0, 1)) for (seat in 0..1) {
            add(AiCue.primary(flags and 1 != 0, flags and 2 != 0, flags and 4 != 0, top, seat, flags and 8 != 0).name)
        }
    }

    private class Guided(val deck: String, val guide: String, val combos: List<Combo> = emptyList(), val theirs: Boolean = false, val budget: Int = DuelGuide.GUIDE_BUDGET, val combo: Int = DuelGuide.COMBO_BUDGET)

    private fun comboText(c: Combo) = json.encodeToString(Combo.serializer(), c)

    private val someCombos = listOf(
        Combo("c1", "Two for the price", needs = listOf("Dusk Mage", "Pot of Plums"), steps = listOf("summon Dusk Mage", "activate Pot of Plums")),
        Combo("c2", "Nothing needed", steps = listOf("end")),
        Combo("c3", "A long one", needs = listOf(" "), steps = List(60) { "ss Plain Moth to m${it % 5 + 1}" }),
    )
    private val someGuide = "What this deck does.\n\n- **Start**: Dusk Mage first [stale].\n  It searches.\n- Second entry\n\n-not an entry\n- \n- Third, with a tail;  \nand more\r\n- Last"
    private val guides = listOf(
        Guided("Plums", someGuide, someCombos), Guided(" ", someGuide, someCombos, theirs = true), Guided("Plums", ""), Guided("Plums", "", someCombos), Guided("Plums", someGuide),
        Guided("Plums", someGuide, someCombos, budget = 60, combo = 90), Guided("Plums", someGuide, someCombos, budget = 1, combo = 1), Guided("Plums", someGuide, someCombos.take(2), budget = 95, combo = 40),
        Guided("Plums", "- " + "a long entry of many words, ".repeat(80) + "\n- short"), Guided("Plums", "- one\n- two", theirs = true, budget = 8), Guided("Plums", "- one\n- two", budget = 12), Guided("Plums", "- one\n- two", budget = 11),
        Guided("", "\n\n \n"), Guided("Plums", "- a\n- b\n- c\n- d", budget = 5),
    )

    // ---- the logs ---------------------------------------------------------------------------------------------------

    private fun names(solo: Boolean) = if (solo) listOf("Player", "Player") else listOf("North", "South")

    /** A duel dealt from the pool and walked at random, its moves dealt round between its makers. */
    private fun walked(seed: Long, steps: Int = 40, solo: Boolean = false, opening: Boolean = false): String {
        val h = T.header(solo = solo, north = names(solo)[0], south = names(solo)[1], opening = opening, hand = 5).copy(seed = seed, id = "walk-$seed")
        var g = DuelGame.start(h, 0L)
        val makers = listOf(person(), ai(1), table, ai(0), null, ai(1, "search-v0"))
        ParityDuel.walk(g.state, seed, steps).forEachIndexed { k, (a, by) ->
            val r = runCatching { g.act(listOf(a), by, at = k * 10L, join = k % 5 == 4, by = makers[(k + seed.toInt()) % makers.size]) }.getOrNull()
            if (r != null && r.ok) g = r.game
        }
        return recordText(g)
    }

    private var kept: Pair<IntRange?, List<Pair<String, String>>>? = null
    val logs: List<Pair<String, String>> get() = (kept?.takeIf { it.first == ParityStir.many } ?: (ParityStir.many to made()).also { kept = it }).second

    private fun made(): List<Pair<String, String>> {
        return listOf(
            "a table laid to leak" to recordText(game(told)),
            "the turn after it" to recordText(game(T.leakTheirs, DuelAction.Position(T.uid(1, 5), CardPosition.FACE_UP_ATK), DuelAction.Attack(1, T.uid(1, 5), T.uid(0, 0)), DuelAction.Chat(1, "Is that Dusk Mage?"), DuelAction.Note("a note nobody signed"))),
            "every kind on a chain" to recordText(game(T.workedChain, DuelAction.ChainResolve, DuelAction.ChainResolve)),
            "a crowded table" to recordText(game(T.crowd, DuelAction.EndTurn, DuelAction.Draw(1), DuelAction.Phase(DuelPhase.MAIN1), DuelAction.Move(T.uid(1, 3), T.zone(1, ZoneKind.MONSTER, 3), CardPosition.FACE_UP_ATK, "tribute"))),
            "the roll" to recordText(game(T.chosen, DuelAction.GoFirst(1, false), DuelAction.Draw(0, 5))),
        ) + (1L..6L).map { "walked at random $it" to walked(it, 60) } + (7L..8L).map { "walked at random $it" to walked(it, 90, opening = it == 8L) } + ("one player's, walked" to walked(9L, 40, solo = true)) +
            ParityStir.made("duel-ai-walk", 4) { i, _ -> listOf("walked by a stir $i" to walked(1_000L + i, 40 + i % 5 * 20, solo = i % 11 == 0, opening = i % 7 == 0)) }
    }

    // ---- duel-moves -------------------------------------------------------------------------------------------------

    private fun groups(list: List<DuelMoves.Group>): JsonElement = buildJsonArray {
        list.forEach { g -> add(buildJsonObject { put("title", g.title); g.card?.let { put("card", it) }; put("moves", T.words(g.moves.map { "${it.line} | ${it.what}" })) }) }
    }

    /** A law of a made-up table: no phase moves, no card goes to the GY. */
    private fun lawful(list: List<DuelAction>): Boolean = list.none { it is DuelAction.Phase || (it is DuelAction.Move && (it.to as? Place.Pile)?.kind == PileKind.GY) }

    private fun menu(s: DuelState, seat: Int, l: JsonObject, secret: Long): JsonElement {
        val all = DuelMoves.menu(s, seat, catalog, secret, l.intOr("only"), allow = { "law" !in l || lawful(it) })
        return l.intOr("cap")?.let { JsonPrimitive(DuelMoves.words(all, it)) } ?: groups(all)
    }

    private fun moves(): ParityLane = ParityLane(
        "duel-moves",
        "DuelMoves.menu, words, word",
        buildList {
            for (t in tables + told) add(W.atTable("every move: ${t.name}", t, (0..1).map { seat ->
                ParityDuelText.Ask("menu", seat, listOf(line {}, line { put("law", 1); put("cap", DuelMoves.CAP) })) { s, l -> menu(s, seat, l.jsonObject, t.secret) }
            }, twin = true, pool = rich))
            for (t in listOf(T.main, T.leak, T.leakBattle, T.crowd, T.hands, T.worked, T.solo)) {
                val uids = listOf(T.uid(0, 0), T.uid(0, 2), T.uid(0, 3), T.uid(0, 5), T.uid(0, 8), T.uid(0, 11), T.uid(0, 12), T.uid(0, T.EXTRA), T.uid(0, T.EXTRA + 1), T.uid(0, T.EXTRA + 2), T.uid(1, 0), T.uid(1, 4), T.uid(1, 5), T.uid(1, 7), DuelState.TOKEN_UIDS, 7)
                add(W.atTable("one card's moves: ${t.name}", t, (0..1).map { seat ->
                    ParityDuelText.Ask("menu", seat, uids.map { u -> line { put("only", u) } }) { s, l -> menu(s, seat, l.jsonObject, t.secret) }
                }, twin = true, pool = rich))
            }
            add(W.atTable("the menu cut", T.crowd, listOf(ParityDuelText.Ask("menu", 0, listOf(0, 1, 5, 6, 30, 1000).map { c -> line { put("cap", c) } }) { s, l -> menu(s, 0, l.jsonObject, T.crowd.secret) }), pool = rich))
            for (seat in 0..1) add(written(seat))
            add(ParityCase("a verb as it is typed", buildJsonObject { put("op", "word") }, JsonArray(com.kaiharimoto.mastertool.core.duel.DuelVerb.entries.map { W.text(DuelMoves.word(it)) })))
        },
    )

    /** The reference table of the engine's own made-up cards, whose effects are written: the menu offers each Shortcut. */
    private fun written(seat: Int): ParityCase {
        val (g, _) = FxRef.full()
        val sc = Shortcuts.written(FxRef.book, FxRef.facts).at(g)
        val cat = FxRef.facts.catalog()
        val chained = runCatching {
            val u = g.state.cards.keys.first { sc.options(g.state, 0, it).any { o -> o.legal } }
            val r = sc.use(g.state, 0, u, sc.options(g.state, 0, u).first { it.legal }.effect, Chooser.FIRST)
            r.commit(g, 0, person(), 0L).game
        }.getOrThrow()
        val bare = chained.act(listOf(DuelAction.ChainAdd(1, null, "a made-up answer")), 1, by = person()).game
        val stages = listOf(g to sc, bare to Shortcuts.written(FxRef.book, FxRef.facts).at(bare), chained to Shortcuts.written(FxRef.book, FxRef.facts).at(chained), g to Shortcuts.written(FxRef.book, FxRef.facts).at(g, networked = true), bare to Shortcuts.written(FxRef.book, FxRef.facts).at(bare, networked = true), chained to Shortcuts.written(FxRef.book, FxRef.facts).at(chained, networked = true))
        return ParityCase("moves with their effects written, seat $seat", buildJsonObject { put("op", "written"); put("seat", seat); put("records", T.words(listOf(g, bare, chained).map(::recordText))) }, JsonArray(stages.map { (game, s) ->
            groups(DuelMoves.menu(game.state, seat, cat, 3L, null, s))
        }))
    }

    // ---- duel-secrets -----------------------------------------------------------------------------------------------

    /** Names a player shortens, some of them another card's head, one name inside another. */
    private val SHORTS: Map<Int, DuelCardInfo> = listOf(
        "Ashen Bloom & Merry Thaw", "Ashen Bloom", "Divine Engine AA-ZED - Far Thunder", "Marrow of the Deep", "Dragon of the Lantern", "Quill, the Patient Reader", "Quill",
        "Vane of the Four Winds", "\u00c9clair & Sorbet", "Wu & Li", "Lantern - Dimmed", "Lantern - Lit", "Old Fen, Keeper", "Ox", "Plain Sheep", "The Tale of the Reed", "Reed's Tale & Song", "\u0130stanbul Lamp",
    ).mapIndexed { i, n -> 900_000_350 + i to DuelCardInfo(n, CardKind.MONSTER, atk = i) }.toMap()

    private const val BORROWED = 900_000_349
    private val shorts = ParityTables.Table(
        "names a player shortens",
        DuelHeader(id = "made-up", seed = 3L, seats = listOf(SeatSetup("North", main = SHORTS.keys.toList()), SeatSetup("South", main = SHORTS.keys.toList().reversed() + BORROWED)), handSize = 0),
        listOf(
            DuelAction.Draw(0, 14), DuelAction.Draw(1, 4), DuelAction.Token(0, T.zone(0, ZoneKind.MONSTER, 4), CardPosition.FACE_DOWN_DEF, 0, "Plain Sheep"),
            DuelAction.Move(T.uid(0, 9), T.zone(0, ZoneKind.MONSTER, 0), CardPosition.FACE_UP_ATK, "normal"), DuelAction.Move(T.uid(0, 5), T.zone(0, ZoneKind.MONSTER, 1), CardPosition.FACE_DOWN_DEF, "set"),
            DuelAction.Move(T.uid(1, 2), T.zone(0, ZoneKind.MONSTER, 2), CardPosition.FACE_DOWN_DEF, "take"), DuelAction.Move(T.uid(1, SHORTS.size), T.zone(0, ZoneKind.MONSTER, 3), CardPosition.FACE_DOWN_DEF, "take"),
        ),
    )

    private val said = listOf(
        "I set Mirror Fens and pass", "mirror fens, MIRROR FENS; Mirror Fenss, xMirror Fens", "[[Mirror Fens]] or [[Pot of Plums]", "Blue-Iced White Wyrm beats Dusk Mage", "Battle Fennel-Battle Fennel", "nothing to hide", "", "[[[[Dusk Mage]]]]",
        "Ashen Bloom & Merry Thaw, then Ashen Bloom, then ashen bloom.", "Divine Engine AA-ZED or the whole Divine Engine AA-ZED - Far Thunder", "Marrow and Dragon and Vane of the Four Winds", "Quill reads; Quill, the Patient Reader reads", "\u00c9CLAIR, \u00e9clair & sorbet and Eclair",
        "Old Fen comes; Wu & Li comes; Lantern comes", "2Dusk Mage Dusk Mage2 Dusk Mage's", "Reed's Tale is The Tale", "\u0130stanbul Lamp, istanbul lamp, i\u0307stanbul lamp", "Fluffbit]] and [[Fluffbit", "Snare-Eyed Ashen\nMirror Fens", "\ud83c\udccfMirror Fens\ud83c\udccf",
    )

    private fun secrets(): ParityLane = ParityLane(
        "duel-secrets",
        "Secrets.names, redact, Redactor, Redactor.arriving, seen, over, shortNames, head, options, answer, COMMON",
        buildList {
            for (t in listOf(T.main, T.leak, T.leakTheirs, T.crowd, T.solo, T.chain, T.stranger, shorts)) {
                val cards = if (t === shorts) SHORTS + (BORROWED to DuelCardInfo("Borrowed Reed", CardKind.MONSTER)) else rich
                val cat = DuelCatalog { cards[it] }
                val choices = listOf("Set Mirror Fens", "Set Pot of Plums", "Set Dusk Mage", "Set Battle Fennel", "Pass", "Pass", "Set a card", "Set a card (2)")
                add(W.atTable("what may not be said: ${t.name}", t, (0..1).flatMap { other ->
                    listOf(
                        ParityDuelText.Ask("names", other, (0..1).map { a -> line { put("ai", a) } }) { s, l -> T.words(Secrets.names(s, other, l.jsonObject.int("ai"), cat)) },
                        ParityDuelText.Ask("redact", other, said.map { JsonPrimitive(it) }) { s, l ->
                            val r = Secrets.redact(l.string, s, other, 1 - other, cat)
                            check(r == Secrets.redactor(s, other, 1 - other, cat).redact(l.string))
                            buildJsonObject { put("text", r.text); if (r.changed) put("hidden", T.words(r.hidden)) }
                        },
                        ParityDuelText.Ask("options", other, listOf(T.strings(choices))) { s, l ->
                            val o = Secrets.options(words(l), s, other, 1 - other, cat)
                            buildJsonObject {
                                put("shown", T.words(o.shown)); put("stood", T.words(o.stoodFor.map { (k, v) -> "$k = $v" }))
                                put("answers", T.words(listOf(o.shown.joinToString("; "), o.shown[0], "something else", "Set a card (2); no", "").map { Secrets.answer(it, o) }))
                            }
                        },
                    )
                }, pool = cards))
            }
            // Two cards of one head, one hidden in each seat: the head is cut from either's words, as if the other held none.
            val headed = rich + (T.VESPER to DuelCardInfo("Harbour Choir - Vesper", CardKind.MONSTER)) + (T.EMBLEM to DuelCardInfo("Harbour Choir - Emblem", CardKind.MONSTER))
            add(W.atTable("one head in two hands", T.leak, (0..1).flatMap { other ->
                listOf(
                    ParityDuelText.Ask("names", other, listOf(line { put("ai", 1 - other) })) { s, l -> T.words(Secrets.names(s, other, l.jsonObject.int("ai"), DuelCatalog { headed[it] })) },
                    ParityDuelText.Ask("redact", other, listOf(JsonPrimitive("The Harbour Choir sings, Harbour Choir - Vesper first, Harbour Choir - Emblem last"))) { s, l -> Secrets.redact(l.string, s, other, 1 - other, DuelCatalog { headed[it] }).let { r -> buildJsonObject { put("text", r.text); if (r.changed) put("hidden", T.words(r.hidden)) } } },
                )
            }, pool = headed))
            // A copy of the one's hidden card where the other sees it, in their hand, Set, in their Deck, and open to both.
            val copied = T.leak
            for ((name, moves) in listOf(
                "drawn" to listOf(DuelAction.Draw(0, 9)), "Set" to listOf(DuelAction.Draw(0, 6), DuelAction.Move(T.uid(0, 1), T.zone(0, ZoneKind.MONSTER, 4), CardPosition.FACE_DOWN_DEF, "set")),
                "in the GY" to (0..9).map { DuelAction.Move(T.uid(0, it), Place.Pile(0, PileKind.GY)) },
            )) add(W.atTable("what a copy of the other seat's says: $name", copied.plus("laid to leak, $name", *moves.toTypedArray()), (0..1).flatMap { other ->
                listOf(
                    ParityDuelText.Ask("names", other, (0..1).map { a -> line { put("ai", a) } }) { s, l -> T.words(Secrets.names(s, other, l.jsonObject.int("ai"), catalog)) },
                    ParityDuelText.Ask("redact", other, said.map { JsonPrimitive(it) }) { s, l -> Secrets.redact(l.string, s, other, 1 - other, catalog).let { r -> buildJsonObject { put("text", r.text); if (r.changed) put("hidden", T.words(r.hidden)) } } },
                )
            }, pool = rich))
            val names = SHORTS.values.map { it.name } + rich.values.map { it.name } + listOf(" - x", "a - ", " , b", "One, Two & Three of the Four", "ONE OF THE Two", "Hero - Alone", "Heroic - Alone")
            add(ParityCase("a name's short form", buildJsonObject { put("op", "head"); put("names", T.words(names)) }, JsonArray(names.map { W.text(Secrets.head(it)) })))
            val sets = listOf(
                Triple(names, emptyList(), names), Triple(names, listOf("quill", "the old fen sleeps", "xvane", "marrow"), names.take(6)), Triple(names.take(8), names.map { it.lowercase() }, emptyList()),
                Triple(listOf("Hero - A", "Dragon, B", "Heroic - C", "A B - C", "Abcd - E", "Abcde - F", "Ab1cd - G"), emptyList(), listOf("Heroic - D")),
            )
            sets.forEachIndexed { i, (secret, seen, every) ->
                add(ParityCase("short forms that say which card ${i + 1}", buildJsonObject { put("op", "short"); put("secret", T.words(secret)); put("seen", T.words(seen)); put("every", T.words(every)) }, T.words(Secrets.shortNames(secret, seen.toSet(), every))))
            }
            add(ParityCase("the common words", buildJsonObject { put("op", "common") }, T.words(Secrets.COMMON)))
            val pools = names.filter { it.length >= 3 }
            // A text as it comes, a letter at a time.
            for (text in listOf("I hold [[Mirror Fens]] and two Dusk Mages, then Pot", "One, Two & Three of the Four; dusk mage's", "Remirror fens, MIRROR FENS. Mirror fensway")) add(ParityCase("words as they come: $text", buildJsonObject {
                put("op", "arriving"); put("names", T.words(pools.sortedByDescending { it.length })); put("over", T.words(emptyList())); put("text", text)
            }, T.words((0..text.length).map { Secrets.Redactor(pools.sortedByDescending { n -> n.length }).arriving(text.take(it)) })))
            // Cards everyone reads whose names hold a hidden one, or are several of it.
            val hidden = listOf("Old Marsh Fox Queen", "Marsh Fox", "Reed")
            val open = listOf("Marsh Fox", "REED", "Marsh Foxes", "Marsh Fox Queen", "Fox", "Queen of the MARSH FOX", "Reedy Pool", "The Reeds of Marsh Fox", "marsh fox queen's Guard", "Marsh Foxy")
            add(ParityCase("cards everyone reads that hold a hidden name", buildJsonObject { put("op", "over"); put("names", T.words(hidden)); put("seen", T.words(open)) }, T.words(Secrets.over(hidden, open))))
            val told = listOf(
                "two Marsh Foxes", "Two MARSH FOXE and a Reede; reeds", "[[Marsh Fox Queen]] and [[Marsh Fox]]: old marsh fox queen.", "Marsh Fox Queens, marsh fox queenly, Marsh Fox Queen Marsh Fox",
                "The Reeds of Marsh Fox, The Reeds of Marsh Foxes and the Reeds", "Marsh Fox Queen's Guard; Queen of the Marsh Fox Queen", "Reed", "a card Marsh Fox Queen a card",
            )
            for (text in told) for ((over, how) in listOf(Secrets.over(hidden, open) to "passed over", listOf("Marsh Fox Queen") to "one passed over", emptyList<String>() to "none passed over")) {
                val r = Secrets.Redactor(hidden, over)
                add(ParityCase("$text, $how", buildJsonObject { put("op", "once"); put("names", T.words(hidden)); put("over", T.words(over)); put("text", text) }, r.once(text).let { o -> buildJsonObject { put("text", o.text); put("hidden", T.words(o.hidden)) } }))
                add(ParityCase("$text, $how, as it comes", buildJsonObject { put("op", "arriving"); put("names", T.words(hidden)); put("over", T.words(over)); put("text", text) }, T.words((0..text.length).map { r.arriving(text.take(it)) })))
            }
            for (text in ParityStir.texts("duel-secrets", said, pools + listOf("[[", "]]", "a card"))) add(ParityCase("words with names in them: ${ParityJson.sha256(text.encodeToByteArray()).take(12)}", buildJsonObject {
                put("op", "once"); put("names", T.words(pools)); put("over", T.words(emptyList())); put("text", text)
            }, Secrets.Redactor(pools).once(text).let { r -> buildJsonObject { put("text", r.text); put("hidden", T.words(r.hidden)) } }))
        },
    )

    // ---- duel-triggers ----------------------------------------------------------------------------------------------

    private fun watchText(w: Watch) = json.encodeToString(Watch.serializer(), w)
    private fun happening(h: Happening): String = "${h.kind.key} ${h.seat} ${h.uid} ${h.name} ${h.phase.name} | ${h.words}"

    private val watches = listOf(
        Watch(1, listOf("summon")), Watch(2, listOf("special_summon", "activate"), card = "wyrm"), Watch(3, listOf("phase_enter"), phase = "battle phase", by = "any"), Watch(4, listOf("set", "banish", "send"), by = "self"), Watch(5, listOf("summon", "set"), atLeast = 3, by = "any", note = "enough"),
        Watch(6, listOf("draw", "search"), by = "any", once = true), Watch(7, listOf("attack"), card = "mage", until = "turn", turn = 1, own = true), Watch(8, listOf("activate"), card = " ", phase = "main1", by = "any"), Watch(9, listOf("nothing"), by = "any"), Watch(10, listOf("normal_summon"), by = "somebody", card = "MOTH"),
        Watch(11, listOf("activate", "set", "send"), card = "fens", by = "any"), Watch(14, listOf("summon"), atLeast = 1, by = "any"), Watch(15, listOf("summon"), atLeast = 2, by = "any"), Watch(16, listOf("summon"), atLeast = 4, by = "any"), Watch(17, listOf("normal_summon"), atLeast = 2, by = "any"), Watch(18, listOf("special_summon"), atLeast = 3, by = "any"), Watch(12, listOf("phase_leave"), phase = "nowhere", by = "any"), Watch(13, listOf("summon"), by = "any", card = "Sheep"),
    )

    private fun triggers(): ParityLane = ParityLane(
        "duel-triggers",
        "Trigger.of, DuelTriggers.phaseOf, make, known, alive, happenings, of, summonsThisTurn, hits, fires, describe, kindsWords; Watch",
        buildList {
            val kinds = Trigger.entries.map { it.key } + listOf("summons", "Summoned", "normal", "special", "Activation", "activations", "chain", "effect", "enter", "enter phase", "phase", "leave", "leave-phase", "end phase", "phase_end", "attacks", "battle", "add", "add to hand", "searches", "gy", "send-gy", "sent", "mill", "banished", "sets", "draws", " SPECIAL SUMMON ", "", "sum mon", "win")
            add(ParityCase("a kind as it may be written", buildJsonObject { put("op", "kinds"); put("kinds", T.words(kinds)) }, JsonArray(kinds.map { W.text(Trigger.of(it)?.key) })))
            val phases = listOf("draw", "DP", "standby", "sp", "main 1", "Main Phase", "m1", "mp1", "main", "battle", "Battle Phase", "bp", "main2", "main_2", "mp2", "m2", "End Phase", "ep", "end", "phase", "", " ", "mainphase1", "sideways")
            add(ParityCase("a phase as it may be written", buildJsonObject { put("op", "phases"); put("phases", T.words(phases)) }, JsonArray(phases.map { W.text(DuelTriggers.phaseOf(it)?.name) })))
            val asked = watches + listOf(
                Watch(0, emptyList()), Watch(3, listOf("summon", "win", "lose")), Watch(4, listOf("Summons", "summon", "gy"), by = " ANY ", card = "  Wyrm ", phase = " bp ", atLeast = -3, note = "  why  ", until = " TURN ", turn = 4, own = true),
                Watch(5, listOf("draw"), by = "me"), Watch(6, listOf("draw"), phase = "later"), Watch(7, listOf("draw"), until = "forever"), Watch(8, listOf("draw"), by = " ", until = "", note = "n".repeat(400)), Watch(9, listOf("win"), by = "me"),
            )
            add(ParityCase("a watch made", buildJsonObject { put("op", "make"); put("asked", T.words(asked.map(::watchText))) }, JsonArray(asked.map { w ->
                val (made, why) = DuelTriggers.make(w.on, w.by, w.card, w.phase, w.atLeast, w.note, w.once, w.until, w.turn, w.id, w.own)
                JsonPrimitive(made?.let(::watchText) ?: "no: $why")
            })))
            val turned = asked + watches.mapIndexed { i, w -> w.copy(until = "turn", turn = i % 4, own = i % 2 == 0) }
            add(ParityCase("the watches still standing", buildJsonObject { put("op", "alive"); put("watches", T.words(turned.map(::watchText))) }, JsonArray((0..4).map { t -> T.ints(DuelTriggers.alive(turned, t).map { turned.indexOf(it) }) })))
            add(ParityCase("a watch in words", buildJsonObject { put("op", "say"); put("watches", T.words(turned.map(::watchText))) }, buildJsonObject {
                put("each", T.words(turned.map(DuelTriggers::describe))); put("kinds", DuelTriggers.kindsWords(turned)); put("some", DuelTriggers.kindsWords(turned.drop(3).take(2))); put("known", DuelTriggers.known())
            }))
            for ((name, text) in logs + ("moves of every kind" to recordText(everyKind()))) add(atLog("what happened: $name", text, (0..1).map { w ->
                Ask("happened", w, listOf(line {}, line { put("actor", 1) }), buildJsonObject { put("watches", T.words(watches.map(::watchText))) }) { g, l ->
                    val from = g.floor
                    val all = DuelTriggers.happenings(g.stateAt(from), g.played.drop(from), catalog, w, l.intOr("actor"))
                    val n = DuelTriggers.summonsThisTurn(g, catalog)
                    buildJsonObject {
                        put("all", T.words(all.map(::happening)))
                        put("hits", T.words(DuelTriggers.hits(watches, all, w) { n.getOrElse(it) { 0 } }.map { "${it.watch.id}: ${happening(it.happening)}" }))
                        put("summons", T.ints(n.toList()))
                    }
                }
            }))
        },
    )

    /** One of each thing a watch may name, and the near misses. */
    private fun everyKind(): DuelGame {
        val u = T::uid
        val atk = CardPosition.FACE_UP_ATK
        val set = CardPosition.FACE_DOWN_DEF
        return game(
            T.hands,
            DuelAction.Move(u(0, 0), T.zone(0, ZoneKind.MONSTER, 0), atk), DuelAction.Move(u(0, 4), T.zone(0, ZoneKind.MONSTER, 1), atk, "tribute"), DuelAction.Move(u(0, 8), T.zone(0, ZoneKind.MONSTER, 2), set, "set"),
            DuelAction.Position(u(0, 8), atk), DuelAction.Position(u(0, 8), CardPosition.FACE_UP_DEF), DuelAction.Position(u(0, 8), set), DuelAction.Move(u(0, 12), T.zone(0, ZoneKind.MONSTER, 3), atk, "special"),
            DuelAction.Move(u(0, T.EXTRA), T.zone(0, ZoneKind.EMZ, 0), atk, "special"), DuelAction.Move(u(0, 0), Place.Under(u(0, T.EXTRA)), how = "attach"), DuelAction.Move(u(0, 0), T.zone(0, ZoneKind.MONSTER, 0), atk, "special"),
            DuelAction.Move(u(0, 0), T.zone(0, ZoneKind.SPELL, 4), atk, "place"), DuelAction.Move(u(0, 0), T.zone(0, ZoneKind.MONSTER, 0), atk, "move"), DuelAction.Move(u(0, 2), T.zone(0, ZoneKind.SPELL, 0), CardPosition.FACE_DOWN_ATK, "set"),
            DuelAction.Move(u(0, 3), T.zone(0, ZoneKind.SPELL, 1), atk, "activate"), DuelAction.Move(u(0, 11), T.zone(0, ZoneKind.FIELD, 0), CardPosition.FACE_DOWN_ATK, "set"), DuelAction.Move(u(0, 9), Place.Pile(0, PileKind.HAND), how = "search"),
            DuelAction.Move(u(0, 9), Place.Pile(0, PileKind.GY), how = "send"), DuelAction.Move(u(0, 9), Place.Pile(0, PileKind.GY, 0), how = "send"), DuelAction.Move(u(0, 9), Place.Pile(0, PileKind.HAND)), DuelAction.Move(u(0, 9), Place.Pile(0, PileKind.BANISHED), CardPosition.FACE_DOWN_ATK, "banish"),
            DuelAction.Move(u(0, 9), Place.Pile(0, PileKind.BANISHED), atk, "banish"), DuelAction.Move(u(0, 9), T.zone(0, ZoneKind.MONSTER, 4), atk, "normal"), DuelAction.Move(u(0, 3), Place.Pile(0, PileKind.GY), how = "resolve"), DuelAction.Move(u(0, 11), Place.Pile(0, PileKind.GY), how = "negate"), DuelAction.Lp(0, 0), DuelAction.Lp(1, -100), DuelAction.Lp(1, set = 7000),
            DuelAction.Move(u(0, 0), Place.Pile(0, PileKind.DECK, 0)), DuelAction.Move(u(0, 0), Place.Pile(0, PileKind.GY), how = "mill"), DuelAction.Move(u(1, 6), Place.Pile(1, PileKind.GY), how = "discard"), DuelAction.Move(u(1, 3), Place.Pile(1, PileKind.HAND)),
            DuelAction.ChainAdd(1, u(1, 6)), DuelAction.ChainAdd(0, null, "Dusk Mage's effect"), DuelAction.ChainAdd(1, null, " "), DuelAction.ChainAdd(1, u(1, 8), "a hidden one"), DuelAction.ChainClear,
            DuelAction.Token(1, T.zone(1, ZoneKind.MONSTER, 0), name = "Sheep"), DuelAction.Token(1, T.zone(1, ZoneKind.MONSTER, 1), name = " "), DuelAction.Phase(DuelPhase.MAIN1), DuelAction.Phase(DuelPhase.BATTLE),
            DuelAction.Attack(0, u(0, 9), null), DuelAction.EndTurn, DuelAction.Draw(1), DuelAction.Phase(DuelPhase.END), DuelAction.EndTurn, DuelAction.Move(u(0, 4), Place.Pile(0, PileKind.HAND)), DuelAction.Move(u(0, 4), T.zone(0, ZoneKind.MONSTER, 0), atk, "normal"),
            DuelAction.Counter(u(0, 4), 2, "Lap"), DuelAction.Counter(u(0, 4), -1, "Lap"), DuelAction.Counter(u(0, 4), 0, "Lap"), DuelAction.Move(u(0, T.EXTRA + 1), T.zone(0, ZoneKind.EMZ, 1), atk, "special"), DuelAction.Move(u(0, T.EXTRA + 1), Place.Pile(0, PileKind.EXTRA), atk, "return"),
        )
    }

    // ---- duel-combos ------------------------------------------------------------------------------------------------

    private fun tag(uid: Int, part: String, effect: String = "e1", link: Int? = null) = FxTag(uid, effect, part, link)

    /** A log with groups a Shortcut made, as its tags say, among moves made by hand. */
    private fun tagged(): DuelGame {
        val u = T::uid
        var g = DuelGame.of(DuelRecord(T.header()))
        fun act(vararg a: Pair<DuelAction, FxTag?>, seat: Int? = 0) { val r = g.act(a.map { it.first }, seat, by = ai(1), fx = a.map { it.second }); check(r.ok) { r.problem.toString() }; g = r.game }
        val gy = Place.Pile(0, PileKind.GY)
        act(DuelAction.Draw(0, 6) to null, DuelAction.Draw(1, 5) to null, DuelAction.Phase(DuelPhase.MAIN1) to null)
        act(DuelAction.Move(u(0, 4), gy, how = "discard") to tag(u(0, 0), FxTag.COST), DuelAction.Move(u(0, 0), T.zone(0, ZoneKind.MONSTER, 0), CardPosition.FACE_UP_ATK, "special") to tag(u(0, 0), FxTag.ACTIVATE), DuelAction.ChainAdd(0, u(0, 0), targets = listOf(u(1, 2), u(1, 2))) to tag(u(0, 0), FxTag.ACTIVATE))
        act(DuelAction.ChainResolve to tag(u(0, 0), FxTag.RESOLVE), DuelAction.Move(u(0, 9), T.zone(0, ZoneKind.MONSTER, 1), CardPosition.FACE_UP_DEF, "special") to tag(u(0, 0), FxTag.RESOLVE))
        act(DuelAction.Move(u(0, 2), T.zone(0, ZoneKind.SPELL, 2), CardPosition.FACE_UP_ATK, "activate") to tag(u(0, 2), FxTag.ACTIVATE, "e2"), DuelAction.Move(u(0, 3), gy, how = "send") to tag(u(0, 2), FxTag.COST), DuelAction.Move(u(0, 3), gy, how = "send") to tag(u(0, 2), FxTag.COST), DuelAction.Token(0, T.zone(0, ZoneKind.MONSTER, 3), CardPosition.FACE_UP_DEF, name = "Sheep") to tag(u(0, 2), FxTag.COST),
            DuelAction.Target(0, u(0, 2), listOf(u(1, 1), u(0, 9))) to tag(u(0, 2), FxTag.ACTIVATE), DuelAction.Target(0, u(0, 2), listOf(u(0, 5)), on = false) to tag(u(0, 2), FxTag.ACTIVATE), DuelAction.ChainAdd(0, u(0, 2)) to null, DuelAction.Chat(0, "words between") to null)
        act(DuelAction.ChainAdd(1, u(1, 3)) to null, seat = 1)
        act(DuelAction.ChainResolve to tag(u(1, 3), FxTag.RESOLVE), DuelAction.ChainResolve to tag(u(0, 2), FxTag.RESOLVE))
        act(DuelAction.Move(u(1, 0), T.zone(1, ZoneKind.MONSTER, 0), CardPosition.FACE_DOWN_DEF, "set") to null, seat = 1)
        act(DuelAction.Move(u(1, 1), Place.Pile(1, PileKind.BANISHED), CardPosition.FACE_DOWN_ATK, "banish") to tag(u(1, 0), FxTag.COST), DuelAction.Move(u(1, 0), T.zone(1, ZoneKind.MONSTER, 1), CardPosition.FACE_UP_DEF, "move") to tag(u(1, 0), FxTag.COST), seat = 1)
        act(DuelAction.Move(u(0, 0), T.zone(0, ZoneKind.EMZ, 1), null, "move") to tag(u(0, 0), FxTag.PROC), DuelAction.Phase(DuelPhase.BATTLE) to tag(0, FxTag.RULE, FxTag.RULE))
        return g
    }

    /** Cards brought to the field with each word a summon has, and none: out of a hand, a Deck, a GY and an Extra Deck, face-up and Set. */
    private fun unsaid(): DuelGame {
        val g = game(T.hands)
        val s = g.state
        val zones = listOf(T.zone(0, ZoneKind.MONSTER, 1), T.zone(0, ZoneKind.EMZ, 0), T.zone(0, ZoneKind.SPELL, 2))
        val gy = Place.Pile(0, PileKind.GY); val hand = Place.Pile(0, PileKind.HAND)
        var at = g
        for (u in s.seats[0].deck.distinctBy { s.cards.getValue(it).code } + s.seats[0].extra.take(2)) for (from in listOf(hand, gy, null)) for ((k, how) in listOf(null, "normal", "tribute", "special").withIndex()) {
            val moves = listOfNotNull(from?.let { DuelAction.Move(u, it) }, DuelAction.Move(u, zones[k % zones.size], if (k == 3 && from == gy) CardPosition.FACE_DOWN_DEF else CardPosition.FACE_UP_ATK, how), DuelAction.Move(u, Place.Pile(0, if (s.cards.getValue(u).extraDeck) PileKind.EXTRA else PileKind.DECK, 0)))
            for (m in moves) at = at.act(listOf(m), 0, 9L).game
        }
        return at
    }

    /** Two copies of each side's, one beside the other on the field, turned over in the banished pile, and both sides' zones named (B1234, B1235). */
    private fun sideBySide(): DuelGame {
        var g = game(T.hands)
        val s = g.state
        fun act(a: DuelAction, by: Int = 0) { g = g.act(listOf(a), by, 9L).game }
        val up = CardPosition.FACE_UP_ATK; val down = CardPosition.FACE_DOWN_DEF
        for (seat in 0..1) {
            val (a, b) = (s.seats[seat].hand + s.seats[seat].deck).groupBy { s.cards.getValue(it).code }.values.first { it.size > 1 }
            val m = { n: Int -> T.zone(seat, ZoneKind.MONSTER, n) }
            val out = Place.Pile(seat, PileKind.BANISHED)
            act(DuelAction.Move(a, m(0), up, "special")); act(DuelAction.Move(a, m(1), how = "move"))
            act(DuelAction.Move(b, m(3), up, "special")); act(DuelAction.Move(b, m(4), how = "move")); act(DuelAction.ChainAdd(0, b)); act(DuelAction.ChainClear)
            act(DuelAction.Position(b, down)); act(DuelAction.Position(b, up)); act(DuelAction.Move(b, T.zone(seat, ZoneKind.EMZ, seat), how = "move")); act(DuelAction.Move(b, T.zone(seat, ZoneKind.SPELL, 2), how = "move"))
            act(DuelAction.Move(b, out, up, "banish")); act(DuelAction.Move(b, out, down, "flip")); act(DuelAction.Move(b, out, up, "flip"))
            act(DuelAction.Move(a, out, up, "banish")); act(DuelAction.Move(a, out, down, "flip")); act(DuelAction.Move(b, out, down, "flip")); act(DuelAction.Move(b, out, down, "flip"))
            act(DuelAction.Move(a, out, up, "flip")); act(DuelAction.Move(a, m(2), up, "special")); act(DuelAction.Lp(seat, -300)); act(DuelAction.Lp(seat, set = 6000), 1)
        }
        return g
    }

    private fun combos(): ParityLane = ParityLane(
        "duel-combos",
        "ComboRecorder.steps, knew, command, needs; ComboRunner.redacted, reach",
        buildList {
            for ((name, text) in logs + listOf("groups a Shortcut made" to recordText(tagged()), "moves of every kind" to recordText(everyKind()), "summons that say no kind" to recordText(unsaid()), "copies side by side, and turned over in a pile" to recordText(sideBySide()))) {
                val n = read(text).cursor
                val spans = listOf(0 to n, n / 3 to n, n / 2 to n / 2 + 5).filter { it.first <= it.second && it.second <= n }.distinct()
                val asks = spans.map { (a, b) -> line { put("from", a); put("to", b) } }
                fun record(g: DuelGame, l: JsonObject, seat: Int?): JsonElement {
                    val start = g.stateAt(l.int("from"))
                    val span = g.entries.subList(l.int("from"), l.int("to"))
                    return buildJsonObject {
                        put("steps", T.words(ComboRecorder.steps(start, span, catalog, seat, 5L))); put("needs", T.words(ComboRecorder.needs(start, seat ?: 0, span, catalog)))
                    }
                }
                add(atLog("a line recorded: $name", text, (0..1).map { seat -> Ask("record", seat, asks) { g, l -> record(g, l, seat) } }, own = false))
                add(atLog("a line recorded with full knowledge: $name", text, listOf(Ask("recordAll", 0, asks.take(1)) { g, l -> record(g, l, null) }), twins = false))
            }
            val runs = listOf(
                listOf("say I hold Battle Fennel", "s Battle Fennel", "say Battle Fennel is out, Pot of Plums is not"), listOf("note set Mirror Fens", "lock no Pot of Plums", "set Pot of Plums", "say Pot of Plums is set"), listOf("link h1", "say Dusk Mage"), listOf("a s1 say Mirror Fens"),
                listOf("chat Mirror Fens; chat Dusk Mage"), listOf("g om1"), listOf("t om2"), listOf("flip os1"), listOf("reveal oh1"), listOf("ss os1"), listOf("oh1 to hand"), listOf("draw", "g h1", "t oh2"), listOf("nonsense"), listOf("flip om1", "g om1"), listOf("flip om1", "flip om1", "t om1"), listOf("e h1", "flip om1", "g om1"), listOf("end", "say it is your turn, Battle Fennel"),
                // A card drawn is in sight only once it is drawn.
                listOf("draw", "g h2"), listOf("draw", "g h4"), listOf("draw", "g h5"), listOf("draw", "g h6"), listOf("draw", "g h8"),
                *(1..8).map { listOf("om1 to hand", "t oh$it") }.toTypedArray(),
                // Put in a Pendulum Zone it goes on no chain, so its link is a link, whoever's stands last (B1079).
                listOf("link h1", "Scale Piper to hand", "activate Scale Piper from hand to s1", "link Scale Piper"), listOf("link h1", "activate Scale Piper from hand to s1", "link Scale Piper"),
            )
            for (t in listOf(T.main, T.leak, T.leakBattle, T.crowd, T.solo, T.chain)) add(W.atTable("a run cleared of what it may not say: ${t.name}", t, (0..1).map { seat ->
                ParityDuelText.Ask("run", seat, runs.map { T.strings(it) }) { s, l ->
                    val run = ComboRunner.plan(s, seat, words(l), catalog, t.secret)
                    val shown = ComboRunner.redacted(s, seat, run, catalog)
                    buildJsonObject {
                        put("ok", run.ok); put("steps", JsonArray(shown.steps.map { (text, actions) -> buildJsonObject { put("text", text); put("do", T.actions(actions)) } }))
                        put("reach", W.text(ComboRunner.reach(s, seat, run)))
                    }
                }
            }, pool = rich))
            val said = listOf(DuelAction.ChainAdd(1, null, "Fluffbit answers"), DuelAction.ChainAdd(1, null, " "), DuelAction.ChainAdd(1, T.uid(1, 1), "from the hand"))
            add(W.atTable("a link's words cleared", T.leak, listOf(ParityDuelText.Ask("said", 1, listOf(T.strings(said.map(W::actionText)))) { s, l ->
                val run = com.kaiharimoto.mastertool.core.duel.ai.ComboRun(words(l).map { "Fluffbit" to listOf(json.decodeFromString(DuelAction.serializer(), it)) })
                JsonArray(ComboRunner.redacted(s, 1, run, catalog).steps.map { (text, actions) -> buildJsonObject { put("text", text); put("do", T.actions(actions)) } })
            }), pool = rich))
        },
    )

    // ---- duel-table -------------------------------------------------------------------------------------------------

    private class Hosted(val seat: Int, val actions: List<DuelAction>, val windows: List<String?>, val force: Boolean = false, val by: Provenance? = null, val fx: List<FxTag?> = emptyList(), val engine: Boolean = false)

    private fun hosted(name: String, start: DuelGame, steps: List<Hosted>): ParityCase {
        var g = start
        val answers = steps.mapIndexed { k, h ->
            val from = g.cursor
            T.or {
                val r = DuelHost.act(g, h.seat, h.actions, h.windows.withIndex().mapNotNull { (i, w) -> w?.let { i to it } }.toMap(), h.force, 50L + k, h.by, h.fx, h.engine)
                g = r.game
                buildJsonObject {
                    put("problem", W.text(r.problem)); put("window", r.game.state.window?.let { JsonPrimitive("${it.opener} ${it.responder} ${it.entry} ${it.what}") } ?: JsonNull)
                    put("lines", JsonArray((listOf(null, 0, 1)).map { v -> lines(DuelHost.lines(r.game, from, v, catalog)) }))
                }
            }
        }
        return ParityCase(name, buildJsonObject {
            put("op", "host"); put("record", recordText(start)); put("catalog", T.catalogJson(rich))
            put("steps", buildJsonArray {
                steps.forEach { h ->
                    add(buildJsonObject {
                        put("seat", h.seat); put("do", T.strings(h.actions.map(W::actionText))); put("windows", JsonArray(h.windows.map(W::text))); if (h.force) put("force", true); if (h.engine) put("engine", true)
                        h.by?.let { put("by", json.encodeToString(Provenance.serializer(), it)) }
                        if (h.fx.isNotEmpty()) put("fx", JsonArray(h.fx.map { f -> W.text(f?.let { json.encodeToString(FxTag.serializer(), it) }) }))
                    })
                }
            })
        }, buildJsonObject { put("answers", JsonArray(answers)); put("record", ParityJson.sha256(recordText(g).encodeToByteArray())) })
    }

    private fun table(): ParityLane = ParityLane(
        "duel-table",
        "DuelHost.act, lines; Windows.opens; HouseRulingBook, HouseRulingCodec",
        buildList {
            val u = T::uid
            val settings = listOf(Windows.OFF, Windows.ACTIVATIONS, Windows.SUMMONS, Windows.ALWAYS, Windows.FULL, "sometimes")
            val moves: List<List<DuelAction>> = listOf(
                emptyList(), listOf(DuelAction.Answer(1, false)), listOf(DuelAction.Answer(1, true), DuelAction.Chat(1, "x")), listOf(DuelAction.Answer(1, true), DuelAction.Draw(1)), listOf(DuelAction.Chat(0, "x")), listOf(DuelAction.ChainAdd(0, 1)), listOf(DuelAction.Move(1, T.zone(0, ZoneKind.MONSTER), how = "normal")), listOf(DuelAction.Move(1, T.zone(0, ZoneKind.MONSTER), how = "special")), listOf(DuelAction.Move(1, T.zone(0, ZoneKind.MONSTER), how = "tribute")),
                listOf(DuelAction.Move(1, T.zone(0, ZoneKind.MONSTER), how = "set")), listOf(DuelAction.Move(1, T.zone(0, ZoneKind.MONSTER))), listOf(DuelAction.Token(0, T.zone(0, ZoneKind.MONSTER))), listOf(DuelAction.Attack(0, 1, null)), listOf(DuelAction.Phase(DuelPhase.BATTLE)), listOf(DuelAction.EndTurn), listOf(DuelAction.Chat(0, "x"), DuelAction.Draw(0)), listOf(DuelAction.Move(1, T.zone(0, ZoneKind.MONSTER), how = "normal"), DuelAction.Draw(0)), listOf(DuelAction.Attack(0, 1, null), DuelAction.Lp(1, -100)),
            )
            add(ParityCase("which moves ask the other player", buildJsonObject { put("op", "windows"); put("settings", T.words(settings)); put("moves", JsonArray(moves.map { T.strings(it.map(W::actionText)) })) }, JsonArray(settings.map { s -> T.ints(moves.map { if (Windows.opens(it, s)) 1 else 0 }) })))
            val all = listOf<String?>(Windows.ACTIVATIONS, Windows.FULL)
            val set = CardPosition.FACE_DOWN_ATK
            add(hosted("words said with a move that asks", game(T.main), listOf(Hosted(0, listOf(DuelAction.Chat(0, "x"), DuelAction.Move(u(0, 0), T.zone(0, ZoneKind.MONSTER, 4), how = "normal")), listOf(null, Windows.ALWAYS)))))
            val every = listOf<String?>(Windows.ALWAYS, Windows.ALWAYS)
            add(hosted("every move waits, and an answer is none", game(T.hands), listOf(
                Hosted(0, listOf(DuelAction.Draw(0)), every), Hosted(1, listOf(DuelAction.Answer(1, false)), every), Hosted(0, listOf(DuelAction.Draw(0)), every), Hosted(1, listOf(DuelAction.Answer(1, true)), every),
                Hosted(1, listOf(DuelAction.ChainAdd(1, u(1, 6))), every), Hosted(0, listOf(DuelAction.Answer(0, false)), every), Hosted(1, listOf(DuelAction.ChainResolve), every),
            )))
            add(hosted("a table that asks", game(T.hands), listOf(
                Hosted(0, listOf(DuelAction.Move(u(0, 0), T.zone(0, ZoneKind.MONSTER, 0), CardPosition.FACE_UP_ATK, "normal")), all, by = ai(0)), Hosted(0, listOf(DuelAction.Phase(DuelPhase.BATTLE)), all), Hosted(0, listOf(DuelAction.Chat(0, "well?")), all),
                Hosted(1, listOf(DuelAction.Answer(1, false)), all), Hosted(0, listOf(DuelAction.Move(u(0, 2), T.zone(0, ZoneKind.SPELL, 0), CardPosition.FACE_UP_ATK, "activate"), DuelAction.ChainAdd(0, u(0, 2))), all, by = person()),
                Hosted(0, listOf(DuelAction.Target(0, u(0, 2), listOf(u(1, 6)))), all), Hosted(0, listOf(DuelAction.Target(0, u(0, 2), listOf(u(1, 6)))), all, force = true), Hosted(1, listOf(DuelAction.ChainAdd(1, u(1, 6))), all), Hosted(0, listOf(DuelAction.Answer(0, true)), all),
                Hosted(0, listOf(DuelAction.ChainResolve), listOf(null, null)), Hosted(0, listOf(DuelAction.ChainResolve, DuelAction.ChainResolve, DuelAction.ChainResolve), all), Hosted(1, listOf(DuelAction.Move(u(1, 8), T.zone(1, ZoneKind.SPELL, 1), set, "set")), listOf("always", null)),
                Hosted(0, listOf(DuelAction.Move(u(0, 3), T.zone(0, ZoneKind.SPELL, 1), set, "set")), listOf("always", "off")), Hosted(0, emptyList(), all), Hosted(5, listOf(DuelAction.EndTurn), all), Hosted(0, listOf(DuelAction.Move(99, T.zone(0, ZoneKind.SPELL, 1))), all),
                Hosted(0, listOf(DuelAction.Draw(0)), all, fx = listOf(tag(u(0, 0), FxTag.RESOLVE))), Hosted(0, listOf(DuelAction.Draw(0)), all, fx = listOf(null)), Hosted(0, listOf(DuelAction.Draw(0)), all, fx = listOf(tag(u(0, 0), FxTag.RESOLVE)), engine = true),
            )))
            add(hosted("one player's table never asks", game(T.solo), listOf(Hosted(0, listOf(DuelAction.ChainAdd(0, u(0, 7))), listOf("full", "full")), Hosted(1, listOf(DuelAction.EndTurn), listOf("always", "always")))))
            for ((name, text) in logs.drop(5).take(8) + logs.drop(14)) {
                val g = read(text)
                val h = DuelGame.start(g.header, 0L)
                val settingsRound = settings.take(5)
                add(hosted("asked all the way: $name", h, g.entries.drop(h.cursor).take(45).mapIndexed { k, e ->
                    Hosted(e.seat ?: 0, listOf(e.action), listOf(settingsRound[k % 5], settingsRound[(k / 3) % 5]), force = k % 7 == 6, by = e.by?.copy(view = null))
                }))
            }
            val books = listOf(HouseRulingCodec.encode(book), "", "{}", "[]", """{"rulings":[{"id":"a","text":"t"}],"more":1}""", """{rulings:[{id:x,text:y,code:"7"}]}""", """{"rulings":[{"id":"a"}]}""", """{"rulings":[{"id":"a","text":"t","code":null,"card":null,"at":9}]}""") +
                ParityStir.documents("house-rulings", listOf(HouseRulingCodec.encode(book)))
            books.forEach { text ->
                val b = HouseRulingCodec.decode(text)
                val more = b.add(HouseRuling("z", "added", T.MAGE)).remove("a")
                add(ParityCase("house rulings: ${ParityJson.sha256(text.encodeToByteArray()).take(12)}", buildJsonObject { put("op", "rulings"); put("text", text) }, buildJsonObject {
                    put("again", HouseRulingCodec.encode(b)); put("changed", HouseRulingCodec.encode(more)); put("about", T.words(b.about(setOf(T.MAGE, 7)).map { it.id })); put("code", T.words(more.forCode(T.MAGE).map { it.id }))
                }))
            }
        },
    )

    private fun ParityTables.strings(list: List<String>): JsonArray = words(list)
}

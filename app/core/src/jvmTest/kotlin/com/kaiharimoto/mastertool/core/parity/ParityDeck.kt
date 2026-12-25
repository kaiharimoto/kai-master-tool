package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Step
import com.kaiharimoto.mastertool.core.deck.BanSource
import com.kaiharimoto.mastertool.core.deck.CardFailures
import com.kaiharimoto.mastertool.core.deck.CardMarks
import com.kaiharimoto.mastertool.core.deck.CornerMark
import com.kaiharimoto.mastertool.core.deck.DeckCounts
import com.kaiharimoto.mastertool.core.deck.DeckDependents
import com.kaiharimoto.mastertool.core.deck.DeckEdit
import com.kaiharimoto.mastertool.core.deck.DeckEditor
import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGrouping
import com.kaiharimoto.mastertool.core.deck.DeckHistory
import com.kaiharimoto.mastertool.core.deck.DeckIssue
import com.kaiharimoto.mastertool.core.deck.DeckRules
import com.kaiharimoto.mastertool.core.deck.DeckSorter
import com.kaiharimoto.mastertool.core.deck.DeckStatistics
import com.kaiharimoto.mastertool.core.deck.DeckValidation
import com.kaiharimoto.mastertool.core.deck.GroupMarks
import com.kaiharimoto.mastertool.core.deck.IssueSeverity
import com.kaiharimoto.mastertool.core.deck.SortMode
import com.kaiharimoto.mastertool.core.duel.ai.Combo
import com.kaiharimoto.mastertool.core.duel.mapper.StarterTable
import com.kaiharimoto.mastertool.core.model.Attribute
import com.kaiharimoto.mastertool.core.model.BanStatus
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.model.Format
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/**
 * The deck's editing (R3, `core/deck/`): every edit `DeckEditor` makes or refuses, each undo step in words
 * (`DeckHistory`), the counts over the deck (`DeckCounts`), a section's copies stacked (`DeckGrouping`), what a cut
 * breaks (`DeckDependents`), a section sorted (`DeckSorter`) and counted (`DeckStatistics`), the corner marks
 * (`CardFailures`, `CardMarks`) and the groups' two letters (`GroupMarks`). Four lanes: `deck-editor`, `deck-history`,
 * `deck-sort` and `deck-marks`.
 *
 * **Every card is made up**, passcodes from 900000001 up. The pool is one JSON text ([POOL]) that the Rust runner
 * carries a copy of, and the `pool` case of `deck-editor` holds the two copies to each other, card by card. A deck is
 * written as text, `main|extra|side`, each a list of passcodes less [BASE] (`1,101,2|6|13`), so a case stays one line.
 *
 * A long sweep is answered as its line count and the SHA-256 of its lines, each line written as the lane says.
 */
internal object ParityDeck {
    // Four lanes, not one a Kotlin file: every lane costs each run of the negative controls a copy of the whole folder.
    fun lanes(): List<ParityLane> = listOf(deckEditor(), deckHistory(), deckSort(), deckMarks())

    private const val BASE = 900000000

    /** The day the rules are checked on, when they name none. */
    private const val TODAY = "2026-12-14"

    // ---------------------------------------------------------------------------------------------------------
    // The pool: made-up cards, each a shape an edit, a sort, a count or a mark reads.
    // ---------------------------------------------------------------------------------------------------------

    /** The made-up pool, as JSON, in the keys `ParitySearch` reads; keys left out are the card's defaults. */
    private const val POOL = """[
{"id":900000001,"name":"Made-up Ash Sprite","type":"Tuner Effect Monster","frame":"effect","race":"Zombie","attr":"FIRE","atk":0,"def":1800,"level":3,"archetype":"Made-up Ash","tcgBan":"LIMITED","alts":[900000001,900000101],"tcg":"2020-03-01","ocg":"2019-12-01","formats":["TCG","OCG"],"points":10},
{"id":900000002,"name":"Made-up Ash Lantern","type":"Effect Monster","frame":"effect","race":"Zombie","attr":"FIRE","atk":1200,"def":1000,"level":4,"archetype":"Made-up Ash","ocgBan":"LIMITED","tcg":"2021-05-01","ocg":"2021-01-15","formats":["TCG","OCG"],"points":0},
{"id":900000003,"name":"Made-up Gloam Sentinel","type":"Effect Monster","frame":"effect","race":"Rock","attr":"EARTH","atk":2000,"def":2500,"level":6,"tcgBan":"FORBIDDEN","ocgBan":"SEMI_LIMITED","tcg":"2018-01-01","ocg":"2017-06-01","formats":["TCG","OCG"],"points":100},
{"id":900000004,"name":"Made-up Bow Sovereign","type":"Link Effect Monster","frame":"link","race":"Fairy","attr":"LIGHT","atk":2400,"link":3,"tcg":"2019-04-01","ocg":"2019-01-01","formats":["TCG","OCG"],"points":30},
{"id":900000005,"name":"Made-up Pale Conjurer","type":"Pendulum Effect Monster","frame":"effect_pendulum","race":"Spellcaster","attr":"DARK","atk":1500,"def":800,"level":4,"scale":8,"tcg":"2016-01-01","ocg":"2015-10-01","formats":["TCG","OCG"],"points":5},
{"id":900000006,"name":"Made-up Tide Lord","type":"XYZ Effect Monster","frame":"xyz","race":"Sea Serpent","attr":"WATER","atk":2500,"def":2000,"level":4,"alts":[900000006,900000106],"tcgBan":"SEMI_LIMITED","tcg":"2017-01-01","ocg":"2016-08-01","formats":["TCG","OCG"]},
{"id":900000007,"name":"Made-up Skyfold Wyrm","type":"Synchro Tuner Effect Monster","frame":"synchro","race":"Dragon","attr":"WIND","atk":3000,"def":2500,"level":8,"tcg":"2027-02-01","ocg":"2026-09-01","formats":["TCG","OCG"],"points":40},
{"id":900000008,"name":"Made-up Orchard","type":"Pendulum Effect Fusion Monster","frame":"fusion_pendulum","race":"Plant","attr":"EARTH","atk":2800,"def":2000,"level":8,"scale":1,"tcg":"2019-09-01","ocg":"2019-06-01","formats":["TCG","OCG"]},
{"id":900000009,"name":"Made-up Hollow Rite","type":"Ritual Effect Monster","frame":"ritual","race":"Fiend","attr":"DARK","atk":2700,"def":1500,"level":7,"archetype":"Made-up Hollow","tcg":"2015-01-01","ocg":"2014-11-01","formats":["TCG","OCG"]},
{"id":900000010,"name":"Made-up Hill Herald","type":"Normal Monster","frame":"normal","race":"Warrior","attr":"EARTH","atk":1900,"def":1200,"level":4,"tcg":"2002-01-01","ocg":"2001-01-01","formats":["TCG","OCG"],"points":0},
{"id":900000011,"name":"Made-up Quiet Pot","type":"Spell Card","frame":"spell","race":"Normal","archetype":"Made-up Hollow","tcgBan":"SEMI_LIMITED","ocgBan":"LIMITED","tcg":"2020-01-01","ocg":"2019-09-01","formats":["TCG","OCG"],"points":20},
{"id":900000012,"name":"Made-up Recall","type":"Spell Card","frame":"spell","race":"Quick-Play","tcg":"2019-01-01","ocg":"2018-10-01","formats":["TCG","OCG"]},
{"id":900000013,"name":"Made-up Sealed Gate","type":"Trap Card","frame":"trap","race":"Continuous","ocgBan":"FORBIDDEN","tcg":"2009-01-01","ocg":"2008-01-01","formats":["TCG","OCG"]},
{"id":900000014,"name":"Made-up Severance","type":"Trap Card","frame":"trap","race":"Counter","tcg":"2009-02-01","ocg":"2008-02-01","formats":["TCG","OCG"]},
{"id":900000015,"name":"Made-up Hollow Token","type":"Token","frame":"token","race":"Fiend","attr":"DARK","atk":0,"def":0,"level":1,"archetype":"Made-up Hollow"},
{"id":900000016,"name":"Made-up Skill","type":"Skill Card","frame":"skill","race":"Made-up Duelist"},
{"id":900000017,"name":"Made-up Coming Tide","type":"Effect Monster","frame":"effect","race":"Aqua","attr":"WATER","atk":1500,"def":1500,"level":4,"ocg":"2026-08-01","formats":["OCG"],"absent":["TCG"],"points":0},
{"id":900000018,"name":"Made-up Nearly Here","type":"Effect Monster","frame":"effect","race":"Aqua","attr":"WATER","atk":1500,"def":1400,"level":4,"tcg":"2026-12-20","ocg":"2026-06-01","formats":["TCG","OCG"]},
{"id":900000019,"name":"Made-up Relic","type":"Spell Card","frame":"spell","race":"Normal"},
{"id":900000020,"name":"Made-up Speaker","type":"Link Effect Monster","frame":"link","race":"Cyberse","attr":"DARK","atk":2300,"link":4,"alts":[900000020,900000120],"tcg":"2018-06-01","ocg":"2018-03-01","formats":["TCG","OCG"],"points":20},
{"id":900000021,"name":"Made-up Twin","type":"Effect Monster","frame":"effect","race":"Warrior","attr":"LIGHT","atk":1600,"def":1000,"level":4,"tcg":"2010-01-01","ocg":"2009-01-01","formats":["TCG","OCG"]},
{"id":900000022,"name":"Made-up Twin","type":"Effect Monster","frame":"effect","race":"Warrior","attr":"LIGHT","atk":1600,"def":1000,"level":4,"tcg":"2010-01-01","ocg":"2009-01-01","formats":["TCG","OCG"]},
{"id":900000023,"name":"Made-up twin","type":"Effect Monster","frame":"effect","race":"Warrior","attr":"LIGHT","atk":1700,"def":1000,"level":4,"tcg":"2010-02-01","ocg":"2009-02-01","formats":["TCG","OCG"]},
{"id":900000024,"name":"Made-up \ue000 Mark","type":"Effect Monster","frame":"effect","race":"Fairy","attr":"LIGHT","atk":800,"def":2000,"level":3,"tcg":"2023-01-01","ocg":"2022-09-01","formats":["TCG","OCG"]},
{"id":900000025,"name":"Made-up \ud83d\ude00 Star","type":"Effect Monster","frame":"effect","race":"Fairy","attr":"LIGHT","atk":800,"def":2000,"level":3,"tcg":"2023-01-01","ocg":"2022-09-01","formats":["TCG","OCG"]},
{"id":900000026,"name":"Made-up Abyss","type":"Effect Monster","frame":"effect","race":"Fiend","attr":"DARK","atk":1,"def":1,"level":-2147483648},
{"id":900000027,"name":"Made-up Shadow","type":"Effect Monster","frame":"effect","race":"Fiend","level":-1},
{"id":900000028,"name":"Made-up Nameless","type":"Effect Monster","frame":"effect","attr":"EARTH","atk":-1,"def":0},
{"id":900000029,"name":"Made-up Zero","type":"Effect Monster","frame":"effect","race":"Fiend","attr":"DARK","atk":0,"def":0,"level":0},
{"id":900000030,"name":"Made-up \u00c9lan","type":"Effect Monster","frame":"effect","race":"Dragon","attr":"LIGHT","atk":2100,"def":1700,"level":6,"archetype":"Made-up Ash","tcg":"2022-01-01","ocg":"2021-09-01","formats":["TCG","OCG"]},
{"id":900000031,"name":"Made-up \u039f\u0394\u039f\u03a3","type":"Quick-Play Spell Card","frame":"spell","race":"Quick-Play","tcg":"2022-02-01","ocg":"2021-10-01","formats":["TCG","OCG"]},
{"id":900000032,"name":"  Made-up Padded\u001c","type":"Trap Card","frame":"trap","race":"Normal","tcgBan":"LIMITED","tcg":"2022-03-01","ocg":"2021-11-01","formats":["TCG","OCG"]}
]"""

    private fun JsonObject.int(key: String): Int? = this[key]?.takeUnless { it is JsonNull }?.jsonPrimitive?.int
    private fun JsonObject.text(key: String): String? = this[key]?.takeUnless { it is JsonNull }?.jsonPrimitive?.content
    private fun JsonObject.texts(key: String): List<String> = this[key]?.jsonArray?.map { it.jsonPrimitive.content } ?: emptyList()
    private fun JsonObject.ints(key: String): List<Int> = this[key]?.jsonArray?.map { it.jsonPrimitive.int } ?: emptyList()

    private fun cardOf(o: JsonObject) = Card(
        id = CardId(o.int("id")!!), name = o.text("name")!!, type = o.text("type")!!, frameType = o.text("frame")!!,
        description = o.text("text") ?: "", race = o.text("race"), attribute = o.text("attr")?.let(Attribute::valueOf) ?: Attribute.UNKNOWN,
        atk = o.int("atk"), def = o.int("def"), level = o.int("level"), linkValue = o.int("link"), linkMarkers = o.texts("arrows"),
        pendulumScale = o.int("scale"), archetype = o.text("archetype"),
        tcgBanStatus = o.text("tcgBan")?.let(BanStatus::valueOf) ?: BanStatus.UNLIMITED,
        ocgBanStatus = o.text("ocgBan")?.let(BanStatus::valueOf) ?: BanStatus.UNLIMITED,
        alternateIds = o.ints("alts").map(::CardId), tcgDate = o.text("tcg"), ocgDate = o.text("ocg"), formats = o.texts("formats"),
        genesysPoints = o.int("points"), absentFrom = o.texts("absent").toSet(),
    )

    private val pool: List<Card> by lazy { Json.parseToJsonElement(POOL).jsonArray.map { cardOf(it.jsonObject) } }

    /** Every printing to its card, as the pool's index answers: an alternate artwork reads as its card. */
    private val byId: Map<Int, Card> by lazy { pool.flatMap { c -> c.passcodes.map { it.value to c } }.toMap() }

    private val lookup: (CardId) -> Card? = { byId[it.value] }

    private fun card(n: Int): Card = byId.getValue(BASE + n)

    /** One line a card: every field Kotlin read from the pool's text, so the runner's copy can be held to it. */
    private fun cardLine(c: Card): String = listOf(
        c.id.value, c.name, c.type, c.frameType, c.description, c.race, c.attribute.name, c.atk, c.def, c.level, c.linkValue,
        c.linkMarkers.joinToString(","), c.pendulumScale, c.archetype, c.tcgBanStatus.name, c.ocgBanStatus.name,
        c.alternateIds.joinToString(",") { it.value.toString() }, c.tcgDate, c.ocgDate, c.formats.joinToString(","), c.genesysPoints,
        c.absentFrom.joinToString(","),
    ).joinToString("\t") { it?.toString() ?: "~" }

    // ---------------------------------------------------------------------------------------------------------
    // Decks as text, lists and rules by name, and the sweeps' answers.
    // ---------------------------------------------------------------------------------------------------------

    private fun ids(list: List<Int>): List<CardId> = list.map { CardId(BASE + it) }

    private fun deck(main: List<Int>, extra: List<Int> = emptyList(), side: List<Int> = emptyList()) = Deck(ids(main), ids(extra), ids(side))

    private fun many(n: Int, times: Int): List<Int> = List(times) { n }

    private fun local(id: CardId): Int = id.value - BASE

    private fun listText(list: List<CardId>): String = list.joinToString(",") { local(it).toString() }

    /** A deck as one text: each section's passcodes less [BASE], a comma between, the sections `main|extra|side`. */
    private fun deckText(d: Deck): String = listOf(d.main, d.extra, d.side).joinToString("|", transform = ::listText)

    private fun strings(xs: List<String>): JsonArray = buildJsonArray { xs.forEach { add(it) } }

    private fun numbers(xs: List<Int>): JsonArray = buildJsonArray { xs.forEach { add(it) } }

    private fun localIds(cards: List<Card>): JsonArray = numbers(cards.map { local(it.id) })

    private fun digest(lines: List<String>): JsonObject = buildJsonObject {
        put("lines", lines.size)
        put("sha256", ParityJson.sha256(lines.joinToString("\n").encodeToByteArray()))
    }

    /** A made-up dated list: the first card Forbidden, the Pot Limited, the Herald Semi-Limited, the rest Unlimited. */
    private val listed = object : BanSource {
        override fun statusOf(card: Card): BanStatus = when (card.id.value) {
            BASE + 1 -> BanStatus.FORBIDDEN
            BASE + 11 -> BanStatus.LIMITED
            BASE + 10 -> BanStatus.SEMI_LIMITED
            else -> BanStatus.UNLIMITED
        }

        override val label: String = "Made-up Lists (TCG)"
    }

    /** A list by its name: `pool` is none given, so the pool's own status in the format. */
    private fun limits(name: String): BanSource? = when (name) {
        "pool" -> null
        "none" -> BanSource.NONE
        "listed" -> listed
        "current OCG" -> BanSource.current(Format.OCG)
        else -> error("no list $name")
    }

    private fun rules(name: String): DeckRules = when (name) {
        "TCG" -> DeckRules()
        "OCG" -> DeckRules(format = Format.OCG)
        "TCG then" -> DeckRules(asOf = "2019-06-01")
        "listed" -> DeckRules(asOf = "2021-01-01", limits = listed, listName = "Made-up Lists (TCG)")
        "Genesys" -> DeckRules(genesysCap = 100)
        "Genesys OCG" -> DeckRules(format = Format.OCG, genesysCap = 100)
        "Genesys small" -> DeckRules(genesysCap = 10, asOf = "2024-01-01")
        else -> error("no rules $name")
    }

    private fun pairs(xs: List<Pair<String, String>>): JsonArray = buildJsonArray { xs.forEach { (a, b) -> add(strings(listOf(a, b))) } }

    // ---------------------------------------------------------------------------------------------------------
    // DeckEditor (core/deck/DeckEditor.kt): every edit, made or refused.
    // ---------------------------------------------------------------------------------------------------------

    private val editorDecks: List<Pair<String, Deck>> by lazy {
        listOf(
            "empty" to Deck(),
            // The Sprite four times across the deck, once by its other printing: over its limit of one already.
            "small" to deck(main = listOf(1, 101, 2, 2, 3, 10, 11, 999, 1), extra = listOf(6, 4, 106), side = listOf(1, 13, 15, 8)),
            "full" to deck(main = many(10, 20) + many(12, 20) + many(14, 20), extra = many(6, 5) + many(20, 5) + many(8, 5), side = many(11, 5) + many(13, 5) + many(2, 5)),
            // Sixty-one in the Main Deck, two of them a Fusion: room below none, and a card where it may not be.
            "over" to deck(main = listOf(8, 8) + many(10, 30) + many(21, 29), extra = listOf(4, 7)),
            "printings" to deck(main = listOf(101, 101, 1, 5, 106), extra = listOf(6, 106, 120, 20), side = listOf(101)),
        )
    }

    /** The positions a sweep tries in a section of [size]: every one round a small section, the ends and the middle of a long one. */
    private fun spots(size: Int): List<Int> =
        if (size <= 10) (-1..size + 1).toList() else listOf(-1, 0, 1, 2, size / 2, size - 2, size - 1, size, size + 1)

    private val extremes = listOf(Int.MIN_VALUE, Int.MAX_VALUE)

    private val addSections = listOf("default", "MAIN", "EXTRA", "SIDE")

    private val rulePairs = listOf("TCG" to "pool", "OCG" to "pool", "TCG" to "none", "TCG" to "listed", "OCG" to "current OCG")

    private val atRules = listOf("TCG" to "pool", "OCG" to "listed")

    private val countRules = listOf("TCG" to "pool", "OCG" to "pool", "TCG" to "none", "TCG" to "listed")

    private val counts = listOf(Int.MIN_VALUE, -1, 0, 1, 2, 3, 4, 14, 15, 16, 59, 60, 61, Int.MAX_VALUE)

    private val removeIds = (1..32).toList() + listOf(101, 106, 120, 999)

    private val moveCards = listOf(1, 2, 6, 8, 10, 13, 15, 20)

    private fun editLine(e: DeckEdit): String = when (e) {
        is DeckEdit.Applied -> "ok " + deckText(e.deck)
        is DeckEdit.Rejected -> "no ${e.reason.name} ${e.card?.let { local(it.id).toString() } ?: "-"}"
    }

    private fun editJson(e: DeckEdit): JsonObject = when (e) {
        is DeckEdit.Applied -> buildJsonObject { put("applied", deckText(e.deck)) }
        is DeckEdit.Rejected -> buildJsonObject { put("rejected", e.reason.name); put("card", e.card?.let { JsonPrimitive(local(it.id)) } ?: JsonNull) }
    }

    private fun indices(deck: Deck, wide: Boolean): JsonObject = buildJsonObject {
        DeckSection.entries.forEach { s -> put(s.name, numbers(spots(deck[s].size) + if (wide) extremes else emptyList())) }
    }

    private fun at(deck: Deck, s: DeckSection, wide: Boolean): List<Int> = spots(deck[s].size) + if (wide) extremes else emptyList()

    private fun editSweeps(label: String, deck: Deck): List<ParityCase> {
        val sections = DeckSection.entries
        val sectionNames = strings(sections.map { it.name })
        fun sweep(op: String, fill: JsonObjectBuilder.() -> Unit, lines: List<String>) =
            ParityCase("$label: $op", buildJsonObject { put("op", op); put("deck", deckText(deck)); fill() }, digest(lines))
        return listOf(
            sweep("add", { put("cards", localIds(pool)); put("sections", strings(addSections)); put("rules", pairs(rulePairs)) }, buildList {
                for (c in pool) for (s in addSections) for ((f, l) in rulePairs) {
                    val format = Format.valueOf(f)
                    add(editLine(if (s == "default") DeckEditor.add(deck, c, format = format, limits = limits(l)) else DeckEditor.add(deck, c, DeckSection.valueOf(s), format, limits(l))))
                }
            }),
            sweep("addAt", { put("cards", localIds(pool)); put("sections", sectionNames); put("indices", indices(deck, true)); put("rules", pairs(atRules)) }, buildList {
                for (c in pool) for (s in sections) for (i in at(deck, s, true)) for ((f, l) in atRules) {
                    add(editLine(DeckEditor.addAt(deck, c, s, i, Format.valueOf(f), limits(l))))
                }
            }),
            sweep("remove", { put("ids", numbers(removeIds)); put("sections", sectionNames) }, buildList {
                for (n in removeIds) for (s in sections) add(editLine(DeckEditor.remove(deck, CardId(BASE + n), s)))
            }),
            sweep("removeAt", { put("sections", sectionNames); put("indices", indices(deck, true)) }, buildList {
                for (s in sections) for (i in at(deck, s, true)) add(editLine(DeckEditor.removeAt(deck, s, i)))
            }),
            sweep("move", { put("cards", localIds(pool)); put("sections", sectionNames) }, buildList {
                for (c in pool) for (from in sections) for (to in sections) add(editLine(DeckEditor.move(deck, c, from, to)))
            }),
            sweep("reorder", { put("sections", sectionNames); put("indices", indices(deck, true)) }, buildList {
                for (s in sections) for (from in at(deck, s, true)) for (to in at(deck, s, true)) add(editLine(DeckEditor.reorder(deck, s, from, to)))
            }),
            sweep("reorderTo", { put("sections", sectionNames); put("indices", indices(deck, true)) }, buildList {
                for (s in sections) for (from in at(deck, s, true)) for (to in at(deck, s, true)) add(editLine(DeckEditor.reorderTo(deck, s, from, to)))
            }),
            sweep("moveAt", { put("cards", numbers(moveCards)); put("sections", sectionNames); put("from", indices(deck, false)); put("indices", indices(deck, true)) }, buildList {
                for (n in moveCards) for (from in sections) for (fromIndex in at(deck, from, false)) for (to in sections) for (before in at(deck, to, true)) {
                    add(editLine(DeckEditor.moveAt(deck, card(n), from, fromIndex, to, before)))
                }
            }),
            sweep("setCount", { put("cards", localIds(pool)); put("sections", sectionNames); put("counts", numbers(counts)); put("rules", pairs(countRules)) }, buildList {
                for (c in pool) for (s in sections) for (n in counts) for ((f, l) in countRules) {
                    add(editLine(DeckEditor.setCount(deck, c, s, n, Format.valueOf(f), limits(l))))
                }
            }),
            sweep("removeAll", { put("ids", numbers(removeIds)) }, removeIds.map { editLine(DeckEditor.removeAll(deck, CardId(BASE + it))) }),
            sweep("remaining", { put("cards", localIds(pool)); put("rules", pairs(rulePairs)) }, buildList {
                for (c in pool) for ((f, l) in rulePairs) add(DeckEditor.remainingCopies(deck, c, Format.valueOf(f), limits(l)).toString())
            }),
        )
    }

    /** One edit, named and answered whole: the sweeps' answers are hashes, these are read. */
    private class Edit(val name: String, val deck: Deck, val edit: String, val input: JsonObjectBuilder.() -> Unit, val run: (Deck) -> DeckEdit)

    private val edits: List<Edit> by lazy {
        val small = editorDecks[1].second
        val full = editorDecks[2].second
        val over = editorDecks[3].second
        val printings = editorDecks[4].second
        listOf(
            Edit("a first card", Deck(), "add", { put("card", 10); put("section", "default") }) { DeckEditor.add(it, card(10)) },
            Edit("a copy past the limit", small, "add", { put("card", 1); put("section", "default") }) { DeckEditor.add(it, card(1)) },
            Edit("a token", Deck(), "add", { put("card", 15); put("section", "SIDE") }) { DeckEditor.add(it, card(15), DeckSection.SIDE) },
            Edit("an Xyz in the Main Deck", Deck(), "add", { put("card", 6); put("section", "MAIN") }) { DeckEditor.add(it, card(6), DeckSection.MAIN) },
            Edit("a sixty-first card", full, "add", { put("card", 10); put("section", "MAIN") }) { DeckEditor.add(it, card(10), DeckSection.MAIN) },
            Edit("a drop before the start", small, "addAt", { put("card", 2); put("section", "MAIN"); put("index", -5) }) { DeckEditor.addAt(it, card(2), DeckSection.MAIN, -5) },
            Edit("the last of a printing", small, "remove", { put("id", 101); put("section", "MAIN") }) { DeckEditor.remove(it, CardId(BASE + 101), DeckSection.MAIN) },
            Edit("a move to the side", small, "move", { put("card", 2); put("from", "MAIN"); put("to", "SIDE") }) { DeckEditor.move(it, card(2), DeckSection.MAIN, DeckSection.SIDE) },
            Edit("a move of a card not there", small, "move", { put("card", 12); put("from", "MAIN"); put("to", "SIDE") }) { DeckEditor.move(it, card(12), DeckSection.MAIN, DeckSection.SIDE) },
            Edit("a drop to the end", small, "reorderTo", { put("section", "MAIN"); put("from", 0); put("before", 9) }) { DeckEditor.reorderTo(it, DeckSection.MAIN, 0, 9) },
            Edit("a move to a slot", small, "moveAt", { put("card", 1); put("from", "MAIN"); put("fromIndex", 0); put("to", "SIDE"); put("before", 1) }) {
                DeckEditor.moveAt(it, card(1), DeckSection.MAIN, 0, DeckSection.SIDE, 1)
            },
            Edit("every printing counted down", printings, "setCount", { put("card", 1); put("section", "MAIN"); put("count", 0) }) { DeckEditor.setCount(it, card(1), DeckSection.MAIN, 0) },
            Edit("a stepper held by the copies elsewhere", printings, "setCount", { put("card", 6); put("section", "EXTRA"); put("count", 3) }) { DeckEditor.setCount(it, card(6), DeckSection.EXTRA, 3) },
            Edit("a printing counted up", printings, "setCount", { put("card", 20); put("section", "EXTRA"); put("count", 3) }) { DeckEditor.setCount(it, card(20), DeckSection.EXTRA, 3) },
            Edit("a stepper past an over-full section", over, "setCount", { put("card", 21); put("section", "MAIN"); put("count", 3) }) { DeckEditor.setCount(it, card(21), DeckSection.MAIN, 3) },
            Edit("one printing removed everywhere", printings, "removeAll", { put("id", 101) }) { DeckEditor.removeAll(it, CardId(BASE + 101)) },
        )
    }

    private fun deckEditor(): ParityLane = ParityLane(
        "deck-editor",
        "com.kaiharimoto.mastertool.core.deck.DeckEditor: copyLimit, sectionAccepts, add, addAt, remove, removeAt, move, reorder, reorderTo, moveAt, setCount, removeAll, remainingCopies, isForbidden",
        buildList {
            add(ParityCase("pool", buildJsonObject { put("op", "pool") }, buildJsonObject {
                put("cards", pool.size); put("sha256", ParityJson.sha256(pool.joinToString("\n", transform = ::cardLine).encodeToByteArray()))
            }))
            // What does not depend on the deck: each card's limit, whether it is forbidden, and the sections it may stand in.
            add(ParityCase("limits", buildJsonObject { put("op", "limits"); put("cards", localIds(pool)); put("rules", pairs(rulePairs)) }, digest(buildList {
                for (c in pool) for ((f, l) in rulePairs) {
                    val format = Format.valueOf(f)
                    val accepts = DeckSection.entries.joinToString(" ") { DeckEditor.sectionAccepts(c, it).toString() }
                    add("${DeckEditor.copyLimit(c, format, limits(l))} ${DeckEditor.isForbidden(c, format, limits(l))} $accepts")
                }
            })))
            for (e in edits) {
                add(ParityCase(e.name, buildJsonObject { put("op", "edit"); put("edit", e.edit); put("deck", deckText(e.deck)); e.input(this) }, editJson(e.run(e.deck))))
            }
            for ((label, deck) in editorDecks) addAll(editSweeps(label, deck))
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // DeckHistory, DeckCounts, DeckGrouping and DeckDependents: the history's words, the counts' line, the stacks and
    // what a cut breaks.
    // ---------------------------------------------------------------------------------------------------------

    private val names: (CardId) -> String? = { lookup(it)?.name }

    /** Every answer `describe` gives for one pair, by its three flags: the deck opened, and the groups and goals changed. */
    private fun described(before: Deck, after: Deck): List<String> = listOf(
        DeckHistory.describe(before, after, groupsChanged = false, deckChanged = true, name = names),
        DeckHistory.describe(before, after, groupsChanged = false, deckChanged = false, goalsChanged = false, name = names),
        DeckHistory.describe(before, after, groupsChanged = true, deckChanged = false, goalsChanged = false, name = names),
        DeckHistory.describe(before, after, groupsChanged = false, deckChanged = false, goalsChanged = true, name = names),
        DeckHistory.describe(before, after, groupsChanged = true, deckChanged = false, goalsChanged = true, name = names),
    )

    private val historyPairs: List<Triple<String, Deck, Deck>> by lazy {
        listOf(
            Triple("nothing", deck(listOf(1, 2)), deck(listOf(1, 2))),
            Triple("one in", Deck(), deck(listOf(10))),
            Triple("two of one in", deck(listOf(10)), deck(listOf(10, 10, 10))),
            Triple("one in the extra deck", Deck(), deck(emptyList(), extra = listOf(6))),
            Triple("one out of the side deck", deck(emptyList(), side = listOf(13, 14)), deck(emptyList(), side = listOf(14))),
            Triple("a move", deck(listOf(2, 2)), deck(listOf(2), side = listOf(2))),
            Triple("two moved", deck(listOf(2, 2, 3)), deck(listOf(3), side = listOf(2, 2))),
            // Two out of the Main Deck and one into the Side Deck: one move and one out, not a move of both.
            Triple("one moved and one out", deck(listOf(2, 2)), deck(emptyList(), side = listOf(2))),
            Triple("a move and an add", deck(listOf(2, 2)), deck(listOf(2, 10), side = listOf(2))),
            Triple("reordered", deck(listOf(1, 2)), deck(listOf(2, 1))),
            Triple("two sections reordered", deck(listOf(1), extra = listOf(6, 4), side = listOf(13, 14)), deck(listOf(1), extra = listOf(4, 6), side = listOf(14, 13))),
            Triple("a printing swapped", deck(listOf(1)), deck(listOf(101))),
            Triple("an unknown card", Deck(), deck(listOf(999))),
            Triple("two ways", deck(listOf(2), side = listOf(3)), deck(listOf(3), side = listOf(2))),
            Triple("out of the extra deck to the side", deck(emptyList(), extra = listOf(6)), deck(emptyList(), side = listOf(6))),
            Triple("to the main deck", deck(emptyList(), side = listOf(11)), deck(listOf(11))),
            Triple("three different", Deck(), deck(listOf(10, 11, 12))),
            // Named in the order they stood in before, whatever order they stand in after.
            Triple("two more, and turned about", deck(listOf(10, 11)), deck(listOf(11, 11, 10, 10))),
            Triple("split two ways", deck(listOf(2, 2)), deck(emptyList(), extra = listOf(2), side = listOf(2))),
            Triple("out and in", deck(listOf(10, 11)), deck(listOf(12))),
            Triple("the last card out", deck(listOf(10)), Deck()),
            Triple("a nameless move", deck(listOf(999, 999)), deck(listOf(999), side = listOf(999))),
            Triple("moves of two cards", deck(listOf(2, 3), side = listOf(10)), deck(listOf(10), side = listOf(2, 3))),
        )
    }

    /** Pairs of decks a few random edits apart, from each of the editor's decks. */
    private val randomPairs: List<Pair<Deck, Deck>> by lazy {
        val random = SplitMix(1717)
        val sections = DeckSection.entries
        buildList {
            for ((label, base) in editorDecks) {
                repeat(if (label == "full" || label == "over") 12 else 40) {
                    var d = base
                    repeat(random.between(1, 3)) {
                        val c = pool[random.below(pool.size)]
                        val s = sections[random.below(3)]
                        val other = sections[random.below(3)]
                        val size = d[s].size
                        val e = when (random.below(8)) {
                            0 -> DeckEditor.add(d, c, format = Format.TCG, limits = BanSource.NONE)
                            1 -> DeckEditor.addAt(d, c, s, random.between(-1, size + 1), limits = BanSource.NONE)
                            2 -> if (size > 0) DeckEditor.remove(d, d[s][random.below(size)], s) else DeckEditor.add(d, c, s)
                            3 -> if (size > 0) DeckEditor.move(d, byId[d[s][random.below(size)].value] ?: c, s, other) else DeckEditor.move(d, c, s, other)
                            4 -> DeckEditor.reorderTo(d, s, random.between(0, size), random.between(0, size))
                            5 -> if (size > 0) { val i = random.below(size); DeckEditor.moveAt(d, byId[d[s][i].value] ?: c, s, i, other, random.between(0, d[other].size)) } else DeckEditor.add(d, c)
                            6 -> DeckEditor.setCount(d, c, s, random.between(0, 4), limits = BanSource.NONE)
                            else -> DeckEditor.removeAll(d, c.id)
                        }
                        if (e is DeckEdit.Applied) d = e.deck
                    }
                    add(base to d)
                }
            }
        }
    }

    /** One section before and after, each a list's text, for `addedAt`. */
    private val addedPairs: List<Pair<List<CardId>, List<CardId>>> by lazy {
        val hand = listOf(
            emptyList<Int>() to listOf(10), listOf(1, 2) to listOf(1, 10, 2), listOf(1, 2) to listOf(1, 2, 10), listOf(1) to listOf(1),
            listOf(1, 2) to listOf(10), listOf(1, 2) to listOf(2, 1, 3), listOf(1, 1) to listOf(1, 1, 1), listOf(2, 2) to listOf(1, 2, 2),
            emptyList<Int>() to emptyList(), listOf(1, 2, 3) to listOf(1, 2), listOf(1, 2) to listOf(3, 4, 5),
        ).map { (a, b) -> ids(a) to ids(b) }
        hand + randomPairs.flatMap { (a, b) -> DeckSection.entries.map { a[it] to b[it] } } +
            editorDecks.take(2).flatMap { (_, d) -> listOf(10, 6).flatMap { n -> (-1..d.main.size + 1).mapNotNull { i -> (DeckEditor.addAt(d, card(n), DeckSection.MAIN, i, limits = BanSource.NONE) as? DeckEdit.Applied)?.let { d.main to it.deck.main } } } }
    }

    private val countTriples = listOf(Triple(40, 15, 15), Triple(0, 0, 0), Triple(60, 0, 3), Triple(123456, 7, 8), Triple(1, 10, 100))

    private val stackLists = listOf(emptyList(), listOf(1), listOf(1, 1, 1), listOf(1, 101, 1, 2, 101, 999, 2, 1), listOf(10, 11, 12, 10, 12, 12))

    private val gonePairs: List<Triple<String, Deck, Deck>> by lazy {
        listOf(
            Triple("two gone", deck(listOf(1, 2, 2), extra = listOf(6)), deck(listOf(2))),
            Triple("a printing kept", deck(listOf(1, 101)), deck(listOf(101))),
            Triple("the side deck does not count", deck(listOf(3), side = listOf(3)), deck(emptyList(), side = listOf(3))),
            Triple("an unknown card", deck(listOf(999, 10)), deck(listOf(10))),
            Triple("in the order they stood", deck(listOf(10, 2, 1), extra = listOf(6)), Deck()),
            Triple("moved within", deck(listOf(8)), deck(emptyList(), extra = listOf(8))),
            Triple("every card gone", deck(listOf(30, 31, 32, 21, 23, 22, 25), extra = listOf(20)), Deck()),
        )
    }

    private val combos = listOf(
        Combo(id = "c1", name = "Made-up Opening", needs = listOf("Made-up Ash Sprite", " made-up hill herald "), steps = listOf("Normal Summon Made-up Ash Lantern", "attack")),
        Combo(id = "c2", name = "Made-up Second", steps = listOf("Use MADE-UP TIDE LORD to detach")),
        Combo(id = "c3", name = "Made-up Third", needs = listOf("Made-up Ash")),
        Combo(id = "c4", name = "Made-up Fourth", needs = listOf("Made-up Twin"), steps = listOf("Made-up Twinkle summon")),
        Combo(id = "c5", name = "Made-up Fifth", needs = listOf("\u001cMade-up Padded"), steps = listOf("then MADE-UP \u00c9LAN")),
        Combo(id = "c0", name = "Made-up Inside", steps = listOf("Summon Made-up Twinkle, premade-up twin")),
        Combo(id = "c6", name = "Made-up Sixth", steps = listOf("activate MADE-UP \u039f\u0394\u039f\u03a3 now")),
    ) + (7..12).map { Combo(id = "c$it", name = "Made-up Line $it", needs = listOf("Made-up Speaker")) }

    private val plays = listOf(
        Play(id = "p1", kind = Play.Kind.LINE, title = "Made-up Play One", cards = listOf("Made-up Ash Sprite"), needs = listOf(" Made-up Hill Herald"), steps = listOf(Step("Made-up Tide Lord", "detach"))),
        Play(id = "p2", kind = Play.Kind.DECISION, title = "Made-up Play Two", cards = listOf(" ", "MADE-UP twin")),
        Play(id = "p3", kind = Play.Kind.CARD, title = "Made-up Play Three", steps = listOf(Step("  made-up \u00c9LAN\u001c", "summon"), Step("Made-up Speaker", "link"))),
    ) + (4..11).map { Play(id = "p$it", kind = Play.Kind.LINE, title = "Made-up Play $it", needs = listOf("Made-up Speaker")) }

    private val starters = listOf(
        StarterTable.Row(cards = listOf(BASE + 1, BASE + 2), ends = listOf("board A", "board B")),
        StarterTable.Row(cards = listOf(BASE + 101), ends = listOf("board B", "board C")),
        StarterTable.Row(cards = listOf(BASE + 6), ends = emptyList()),
        StarterTable.Row(cards = listOf(BASE + 106, 7), ends = listOf("board D", "board D")),
        StarterTable.Row(cards = listOf(BASE + 120), ends = listOf("board E")),
    )

    private fun comboJson(c: Combo) = buildJsonObject { put("name", c.name); put("needs", strings(c.needs)); put("steps", strings(c.steps)) }

    private fun playJson(p: Play) = buildJsonObject {
        put("title", p.title); put("cards", strings(p.cards)); put("needs", strings(p.needs)); put("steps", strings(p.steps.map { it.card }))
    }

    private fun starterJson(r: StarterTable.Row) = buildJsonObject { put("cards", numbers(r.cards)); put("ends", strings(r.ends)) }

    private fun usesJson(): JsonObjectBuilder.() -> Unit = {
        put("combos", buildJsonArray { combos.forEach { add(comboJson(it)) } })
        put("plays", buildJsonArray { plays.forEach { add(playJson(it)) } })
        put("starters", buildJsonArray { starters.forEach { add(starterJson(it)) } })
    }

    private fun ofJson(d: DeckDependents.Of) = buildJsonObject {
        put("card", local(d.card.id)); put("combos", strings(d.combos)); put("plays", strings(d.plays)); put("boards", d.boards); put("any", d.any)
        put("words", DeckDependents.words(d))
    }

    private fun deckHistory(): ParityLane = ParityLane(
        "deck-history",
        "com.kaiharimoto.mastertool.core.deck: DeckHistory (describe, addedAt), DeckCounts (forms, spoken, DOT), DeckGrouping.stacks, DeckDependents (lastCopiesGone, of, words, report)",
        buildList {
            for ((name, before, after) in historyPairs) {
                val said = described(before, after)
                add(ParityCase("history: $name", buildJsonObject { put("op", "describe"); put("before", deckText(before)); put("after", deckText(after)) }, buildJsonObject {
                    put("deck", said[0]); put("plain", said[1]); put("groups", said[2]); put("goals", said[3]); put("both", said[4])
                }))
            }
            add(ParityCase("history of random edits", buildJsonObject { put("op", "describeAll"); put("pairs", strings(randomPairs.map { (a, b) -> deckText(a) + ">" + deckText(b) })) },
                digest(randomPairs.map { (a, b) -> described(a, b).joinToString("\t") })))
            add(ParityCase("where adds landed", buildJsonObject { put("op", "addedAt"); put("pairs", strings(addedPairs.map { (a, b) -> listText(a) + ">" + listText(b) })) },
                buildJsonObject { put("at", addedPairs.joinToString(" ") { (a, b) -> DeckHistory.addedAt(a, b)?.toString() ?: "-" }) }))
            for ((main, extra, side) in countTriples) {
                add(ParityCase("counts $main $extra $side", buildJsonObject { put("op", "counts"); put("main", main); put("extra", extra); put("side", side) }, buildJsonObject {
                    put("forms", strings(DeckCounts.forms(main, extra, side))); put("spoken", DeckCounts.spoken(main, extra, side)); put("dot", DeckCounts.DOT)
                }))
            }
            for ((label, d) in editorDecks) {
                add(ParityCase("counts of $label", buildJsonObject { put("op", "deckCounts"); put("deck", deckText(d)) }, buildJsonObject {
                    put("forms", strings(DeckCounts.forms(d))); put("spoken", DeckCounts.spoken(d))
                }))
            }
            stackLists.forEachIndexed { i, list ->
                add(ParityCase("stacks ${i + 1}", buildJsonObject { put("op", "stacks"); put("ids", listText(ids(list))) }, buildJsonObject {
                    put("stacks", buildJsonArray { DeckGrouping.stacks(ids(list)).forEach { s -> add(numbers(listOf(local(s.id), s.count, s.firstIndex))) } })
                }))
            }
            for ((name, before, after) in gonePairs) {
                val gone = DeckDependents.lastCopiesGone(before, after, lookup)
                val used = DeckDependents.of(gone, combos, plays, starters)
                add(ParityCase("gone: $name", buildJsonObject { put("op", "dependents"); put("before", deckText(before)); put("after", deckText(after)); usesJson()(this) }, buildJsonObject {
                    put("gone", localIds(gone))
                    put("used", buildJsonArray { used.forEach { add(ofJson(it)) } })
                    put("report", DeckDependents.report(used))
                }))
            }
            // Every card of the pool cut at once, and the words of a card used by nothing.
            add(ParityCase("gone: the whole pool", buildJsonObject { put("op", "uses"); put("cards", localIds(pool)); usesJson()(this) }, buildJsonObject {
                val used = DeckDependents.of(pool, combos, plays, starters)
                put("used", buildJsonArray { used.forEach { add(ofJson(it)) } })
                put("report", DeckDependents.report(used))
                put("unused", DeckDependents.words(DeckDependents.Of(card(10), emptyList(), emptyList(), 0)))
            }))
            add(ParityCase("gone: random edits", buildJsonObject { put("op", "goneAll"); put("pairs", strings(randomPairs.map { (a, b) -> deckText(a) + ">" + deckText(b) })) },
                digest(randomPairs.map { (a, b) -> listText(DeckDependents.lastCopiesGone(a, b, lookup).map { it.id }) })))
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // DeckSorter and DeckStatistics: a section sorted, and counted.
    // ---------------------------------------------------------------------------------------------------------

    private val sortLists: List<List<Int>> by lazy {
        val everything = (1..32).toList() + listOf(101, 106, 120, 999, 998)
        val random = SplitMix(2424)
        val shuffled = (everything + everything.take(12)).toMutableList().also { list ->
            for (i in list.indices.reversed()) { val j = random.below(i + 1); val t = list[i]; list[i] = list[j]; list[j] = t }
        }
        listOf(
            emptyList(), listOf(10), listOf(999, 10), listOf(1, 101, 2, 2, 3, 10, 11, 999, 1), everything, shuffled,
            listOf(22, 21, 23, 22, 21, 24, 25, 30, 31), listOf(26, 27, 28, 29, 4, 20, 10, 15, 16), listOf(998, 999, 997),
            listOf(13, 11, 3, 1, 2, 32, 10, 12),
        )
    }

    private val statDecks: List<Pair<String, Deck>> by lazy {
        editorDecks + listOf(
            "every" to deck(main = (1..32).toList() + listOf(101, 999, 998, 10, 10, 21), extra = listOf(4, 6, 7, 8, 20, 106, 120), side = listOf(15, 16, 11, 13, 999)),
        )
    }

    private fun bits(x: Double): String = java.lang.Long.toHexString(x.toBits()).padStart(16, '0')

    private fun <K> countsJson(m: Map<K, Int>, key: (K) -> JsonElement): JsonArray = buildJsonArray { m.forEach { (k, v) -> add(buildJsonArray { add(key(k)); add(v) }) } }

    private fun deckSort(): ParityLane = ParityLane(
        "deck-sort",
        "com.kaiharimoto.mastertool.core.deck: DeckSorter.sort, SortMode, DeckStatistics (of, total, openingHandOdds)",
        buildList {
            add(ParityCase("modes", buildJsonObject { put("op", "modes") }, buildJsonObject {
                put("modes", buildJsonArray { SortMode.entries.forEach { add(strings(listOf(it.name, it.displayName))) } })
            }))
            sortLists.forEachIndexed { i, list ->
                add(ParityCase("sort ${i + 1}", buildJsonObject { put("op", "sort"); put("ids", listText(ids(list))) }, buildJsonObject {
                    for (mode in SortMode.entries) for (format in Format.entries) {
                        put("${mode.name} ${format.name}", listText(DeckSorter.sort(ids(list), lookup, mode, format)))
                    }
                }))
            }
            for ((label, d) in statDecks) for (section in DeckSection.entries) {
                val stats = DeckStatistics.of(d, lookup, section)
                val size = stats.sectionSize
                val copies = if (size <= 12) (-1..size + 1).toList() else listOf(-1, 0, 1, 2, 3, size / 2, size - 1, size, size + 1)
                val hands = listOf(-1, 0, 1, 2, 5, 6, size - 1, size, size + 1)
                add(ParityCase("statistics of $label ${section.name}", buildJsonObject {
                    put("op", "statistics"); put("deck", deckText(d)); put("section", section.name); put("copies", numbers(copies)); put("hands", numbers(hands))
                }, buildJsonObject {
                    put("monsters", stats.monsters); put("spells", stats.spells); put("traps", stats.traps); put("total", stats.total)
                    put("unknown", stats.unknownCards); put("size", stats.sectionSize)
                    put("attributes", countsJson(stats.byAttribute) { JsonPrimitive(it.name) })
                    put("levels", countsJson(stats.byLevel) { JsonPrimitive(it) })
                    put("races", countsJson(stats.byRace) { JsonPrimitive(it) })
                    put("archetypes", countsJson(stats.byArchetype) { JsonPrimitive(it) })
                    put("odds", copies.flatMap { c -> hands.map { h -> bits(stats.openingHandOdds(c, h)) } }.joinToString(" "))
                }))
            }
            // The default section is the Main Deck.
            add(ParityCase("statistics by default", buildJsonObject { put("op", "statistics"); put("deck", deckText(statDecks.last().second)) }, buildJsonObject {
                put("size", DeckStatistics.of(statDecks.last().second, lookup).sectionSize)
            }))
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // CardFailures, CardMarks and GroupMarks: what stands in a card's corner, and the groups' two letters.
    // ---------------------------------------------------------------------------------------------------------

    private class Issue(val severity: IssueSeverity, val message: String, val section: DeckSection?, val card: Int?)

    private fun issue(severity: IssueSeverity, message: String, section: DeckSection? = null, card: Int? = null) = Issue(severity, message, section, card)

    private val err = IssueSeverity.ERROR
    private val warn = IssueSeverity.WARNING

    private val validations: List<Pair<String, List<Issue>>> by lazy {
        val v2 = listOf(
            issue(err, "Made-up a.", card = 1), issue(err, "Made-up b.", card = 101), issue(warn, "Made-up warning.", card = 2),
            issue(err, "Made-up c.", DeckSection.MAIN, 6), issue(err, "Made-up d.", DeckSection.EXTRA, 6), issue(err, "Made-up e.", card = 999),
            issue(err, "Made-up f.", DeckSection.MAIN), issue(err, "Made-up g.", DeckSection.SIDE, 4), issue(err, "Made-up h.", DeckSection.MAIN, 106),
            issue(err, "Made-up i.", DeckSection.EXTRA, 1), issue(err, "Made-up j.", DeckSection.MAIN, 7),
        )
        listOf(
            "none" to emptyList(),
            "warnings only" to listOf(issue(warn, "Made-up warning.", card = 2), issue(err, "Made-up whole deck.")),
            "many" to v2,
            // The same failures found in another order: each card's own in the same order.
            "many reordered" to listOf(v2[10], v2[3], v2[7], v2[0], v2[4], v2[2], v2[1], v2[9], v2[5], v2[8], v2[6]),
            // A card's two failures the other way round.
            "many swapped" to listOf(v2[1], v2[0]) + v2.drop(2),
            "many without the warning" to v2.filter { it.severity == err },
        )
    }

    private fun validation(issues: List<Issue>) = DeckValidation(issues.map { DeckIssue(it.severity, it.message, it.section, it.card?.let { n -> CardId(BASE + n) }) })

    private fun issuesJson(issues: List<Issue>) = buildJsonArray {
        issues.forEach { i ->
            add(buildJsonObject {
                put("severity", i.severity.name); put("message", i.message); put("section", i.section?.name?.let(::JsonPrimitive) ?: JsonNull)
                put("card", i.card?.let(::JsonPrimitive) ?: JsonNull)
            })
        }
    }

    private val markSections: List<DeckSection?> = listOf(null) + DeckSection.entries

    private fun sectionWord(s: DeckSection?): String = s?.name ?: "-"

    /** Each card's failure where it has one, by where it stands: `1 MAIN: why`, a dash for a card drawn outside the deck. */
    private fun failureLines(f: CardFailures): JsonArray = strings(pool.flatMap { c -> markSections.mapNotNull { s -> f.of(c, s)?.let { "${local(c.id)} ${sectionWord(s)}: $it" } } })

    private fun failuresJson(f: CardFailures) = buildJsonObject {
        put("empty", f.isEmpty); put("cards", numbers(f.cards.map(::local))); put("of", failureLines(f))
    }

    private fun markText(m: CornerMark?): String = when (m) {
        null -> "-"
        is CornerMark.Fails -> "F ${m.why}"
        is CornerMark.Points -> "P ${m.points}"
        is CornerMark.Limit -> "L ${m.copies}"
    }

    private val markDecks: List<Pair<String, Deck>> by lazy {
        listOf(
            "small" to editorDecks[1].second,
            "printings" to editorDecks[4].second,
            "over" to editorDecks[3].second,
            "marked" to deck(main = listOf(1, 1, 101, 3, 3, 7, 17, 18, 19, 999, 11, 11, 11, 26, 32, 32), extra = listOf(4, 20, 120, 8, 5, 6), side = listOf(15, 16, 13, 13, 7)),
        )
    }

    private val ruleNames = listOf("TCG", "OCG", "TCG then", "listed", "Genesys", "Genesys OCG", "Genesys small")

    /** A mark as the fixture can carry it: half of a surrogate pair, which no JSON reader takes, as U+FFFD. */
    private fun shown(mark: String): String = buildString {
        var i = 0
        while (i < mark.length) {
            val c = mark[i]
            if (c.isHighSurrogate() && i + 1 < mark.length && mark[i + 1].isLowSurrogate()) {
                append(c); append(mark[i + 1]); i += 2
            } else {
                append(if (c.isSurrogate()) '\ufffd' else c); i += 1
            }
        }
    }

    private val markNames = listOf(
        "", " ", "Engine", "Starter", "Extender", "Non-engine", "Brick", "Breaker", "Handtrap", "Hand traps", "a", "x y", "\u00df", "\u00dfx",
        "\u00dfeta", "\ufb00ab", "\u0131x", "\u01c5x", "\u0149", "\ud83d\ude00", "\ud83d\ude00 Engine", "a\ud83d\ude00", "\u2028Engine", "\tEngine Starter",
        "Engine\u00a0Starter", "--", "a-b", "&+", "Made-up/Line", "x.y,z", "\u0345\u0345", "\u1f80x", "e_x", "\u00e9tude", "\ud801\udc28x",
        "  lead  ", "Q", "q", "1st Line", "12",
    )

    private val markLists: List<List<Pair<String, String>>> = listOf(
        listOf("Engine", "Extender", "Starter", "Brick", "Breaker", "Handtrap", "Non-engine", "Outs").mapIndexed { i, n -> "g$i" to n },
        List(12) { "g$it" to "G" },
        List(5) { "b$it" to "Brick" },
        listOf("g1" to "\ud83d\udd25 Engine", "g2" to "\ud83c\udfaf Engine", "g3" to "\ud83d\udd25 Extra"),
        listOf("g1" to "\u00df", "g2" to "\u00df", "g3" to "\u00dfx", "g4" to "SS"),
        listOf("g1" to "a", "g2" to "A", "g3" to "", "g4" to " ", "g5" to "G"),
        listOf("g1" to "Engine", "g1" to "Starter", "g2" to "Engine"),
        listOf("x" to "\u0131\u0131", "y" to "Ii", "z" to "I\u0131x"),
        // Digits are no letters: the second takes the counter, not its digits.
        listOf("g1" to "AB", "g2" to "AB12"),
        List(10) { "h$it" to "Hand traps" },
        emptyList(),
    )

    private val nameBits = listOf(
        "E", "n", "g", "i", "e", "S", "t", "a", "r", "B", "k", "x", " ", "-", "_", "/", "&", "+", ".", ",", "\u00df", "\u0131", "\ufb00", "1", "9",
        "\t", "\u00a0", "\ud83d\ude00", "\ud83c\udfaf", "\u01c5", "\u0149", "Engine", "Brick", "Hand", "\u2028",
    )

    private val randomMarkLists: List<List<String>> by lazy {
        val random = SplitMix(3131)
        List(160) { List(random.between(1, 8)) { List(random.between(1, 6)) { nameBits[random.below(nameBits.size)] }.joinToString("") } }
    }

    private fun marksLine(entries: List<Pair<String, String>>): String = GroupMarks.marksFor(entries).entries.joinToString(";") { (id, m) -> "$id=${shown(m)}" }

    private fun deckMarks(): ParityLane = ParityLane(
        "deck-marks",
        "com.kaiharimoto.mastertool.core.deck: CardFailures (of, cards, isEmpty, equals), CardMarks.of, CornerMark, GroupMarks (mark, marksFor, marks)",
        buildList {
            for ((label, issues) in validations) {
                add(ParityCase("failures: $label", buildJsonObject { put("op", "failures"); put("issues", issuesJson(issues)) }, failuresJson(CardFailures.of(validation(issues), lookup))))
            }
            add(ParityCase("failures equal", buildJsonObject {
                put("op", "equal"); put("validations", buildJsonArray { validations.forEach { add(issuesJson(it.second)) } })
            }, buildJsonObject {
                val all = validations.map { CardFailures.of(validation(it.second), lookup) }
                put("equal", all.joinToString(" ") { a -> all.joinToString("") { b -> if (a == b) "1" else "0" } })
                put("none", all.joinToString("") { if (it == CardFailures.NONE) "1" else "0" })
            }))
            for (rule in ruleNames) for ((label, d) in markDecks) {
                val failures = CardFailures.of(rules(rule), d, lookup, TODAY)
                add(ParityCase("marks: $rule, $label", buildJsonObject { put("op", "marks"); put("rules", rule); put("deck", deckText(d)) }, buildJsonObject {
                    put("failures", failuresJson(failures))
                    val marks = CardMarks(rules(rule), failures)
                    // Each card's mark where it has one, by where it stands, without the Limit marks setting and with it.
                    put("marks", strings(pool.flatMap { c ->
                        markSections.mapNotNull { s ->
                            val plain = marks.of(c, s)
                            val limited = marks.of(c, s, limitMarks = true)
                            if (plain == null && limited == null) null else "${local(c.id)} ${sectionWord(s)}: ${markText(plain)} / ${markText(limited)}"
                        }
                    }))
                }))
            }
            // The default marks: the TCG's list today and no failures.
            add(ParityCase("marks by default", buildJsonObject { put("op", "defaultMarks") }, buildJsonObject {
                put("marks", pool.joinToString(" ") { markText(CardMarks().of(it)) })
            }))
            add(ParityCase("group marks of names", buildJsonObject { put("op", "mark"); put("names", strings(markNames)) }, buildJsonObject {
                put("marks", strings(markNames.map { shown(GroupMarks.mark(it)) }))
            }))
            markLists.forEachIndexed { i, entries ->
                add(ParityCase("group marks ${i + 1}", buildJsonObject { put("op", "marksFor"); put("entries", pairs(entries)) }, buildJsonObject {
                    put("marks", pairs(GroupMarks.marksFor(entries).entries.map { (id, m) -> id to shown(m) }))
                }))
            }
            // B8: more of one letter than two characters can tell apart.
            val crowd = (0 until 60).map { "c$it" to if (it % 7 == 0) "Gem line" else "Group" }
            add(ParityCase("group marks of a crowd", buildJsonObject { put("op", "marksFor"); put("entries", pairs(crowd)) }, buildJsonObject {
                put("marks", pairs(GroupMarks.marksFor(crowd).entries.map { (id, m) -> id to shown(m) }))
            }))
            val groups = listOf(DeckGroup("g2", "Starter", 1, 1), DeckGroup("g1", "Starter", 0, 0), DeckGroup("g3", "Extender", 2, 2), DeckGroup("g4", "Engine", 3, 3))
            add(ParityCase("group marks of groups", buildJsonObject {
                put("op", "groupMarks"); put("groups", buildJsonArray { groups.forEach { g -> add(buildJsonObject { put("id", g.id); put("name", g.name); put("color", g.color); put("order", g.order) }) } })
            }, buildJsonObject { put("marks", pairs(GroupMarks.marks(groups).entries.map { (id, m) -> id to shown(m) })) }))
            add(ParityCase("group marks of random names", buildJsonObject {
                put("op", "marksForAll"); put("lists", buildJsonArray { randomMarkLists.forEach { add(strings(it)) } })
            }, digest(randomMarkLists.map { names -> marksLine(names.mapIndexed { i, n -> "g$i" to n }) })))
        },
    )
}

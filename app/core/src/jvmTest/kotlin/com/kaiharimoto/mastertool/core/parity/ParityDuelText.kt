package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelEntry
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelRules
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.Outcome
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.effects.FxTag
import com.kaiharimoto.mastertool.core.duel.effects.Kind
import com.kaiharimoto.mastertool.core.duel.effects.ScriptBook
import com.kaiharimoto.mastertool.core.duel.text.DuelNotation
import com.kaiharimoto.mastertool.core.duel.text.DuelWords
import com.kaiharimoto.mastertool.core.duel.text.ShortcutAnswers
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R7.3a, the duel's words (docs/rust/REMAINING.md): what a person types or says at the table, and what the table says
 * back. Tables from `ParityTables`; every card is made up.
 */
internal object ParityDuelText {
    fun lanes(): List<ParityLane> = listOf(notation())

    private val T = ParityTables

    fun text(v: String?): JsonElement = v?.let { JsonPrimitive(it) } ?: JsonNull
    fun int(v: Int?): JsonElement = v?.let { JsonPrimitive(it) } ?: JsonNull
    fun bits(v: Float): JsonElement = JsonPrimitive(Integer.toHexString(v.toBits()))

    // ---- a parsed line --------------------------------------------------------------------------------------------

    fun answersJson(a: ShortcutAnswers): JsonElement = buildJsonObject {
        if (a.pick.isNotEmpty()) put("pick", T.words(a.pick))
        if (a.target.isNotEmpty()) put("target", T.words(a.target))
        if (a.zone.isNotEmpty()) put("zone", T.words(a.zone))
        if (a.option.isNotEmpty()) put("option", T.words(a.option))
        if (a.declare.isNotEmpty()) put("declare", T.words(a.declare))
        if (a.order.isNotEmpty()) put("order", T.ints(a.order))
        if (a.pos.isNotEmpty()) put("pos", T.words(a.pos))
    }

    // ---- a case: a table, a seat, and what is asked of it -----------------------------------------------------------

    fun placeJson(p: Place): JsonElement = JsonPrimitive(ParityDuel.placeWord(p))

    /** One thing asked at a table: [op] of every line in [lines], by [seat], with what else it is told in [more]. */
    internal class Ask(val op: String, val seat: Int, val lines: List<JsonElement>, val more: JsonObject = JsonObject(emptyMap()), val ask: (DuelState, JsonElement) -> JsonElement)

    /** [asks] at [t], and where [twin]s are laid, what each seat's twin answers otherwise. */
    fun atTable(name: String, t: ParityTables.Table, asks: List<Ask>, twin: Boolean = false): ParityCase {
        val expect = asks.map { a ->
            val answers = a.lines.map { line -> T.or { a.ask(t.state, line) } }
            buildJsonObject {
                put("answers", JsonArray(answers))
                if (twin) {
                    val other = t.twin(a.seat).state
                    put("twin", buildJsonObject {
                        a.lines.forEachIndexed { i, line ->
                            val said = T.or { a.ask(other, line) }
                            if (said != answers[i]) put(i.toString(), said)
                        }
                    })
                }
            }
        }
        return ParityCase(
            name,
            buildJsonObject {
                put("op", "table"); t.json(this); put("catalog", T.catalogJson())
                put("asks", buildJsonArray {
                    asks.forEach { a ->
                        add(buildJsonObject {
                            put("op", a.op); put("seat", a.seat); put("lines", JsonArray(a.lines))
                            if (twin) put("twin", headerText(t.twin(a.seat).header))
                            a.more.forEach { (k, v) -> put(k, v) }
                        })
                    }
                })
            },
            JsonArray(expect),
        )
    }

    private fun headerText(h: DuelHeader) = DuelCodec.json.encodeToString(DuelHeader.serializer(), h)
    fun actionText(a: DuelAction) = DuelCodec.json.encodeToString(DuelAction.serializer(), a)

    /** A list whose answers repeat: each once, and which of them stands where. */
    fun packed(list: List<JsonElement>): JsonElement {
        val of = list.distinct()
        return buildJsonObject { put("of", JsonArray(of)); if (of.size > 1) put("is", T.ints(list.map { of.indexOf(it) })) }
    }

    // ---- duel-notation --------------------------------------------------------------------------------------------

    private val notationWords = buildList {
        for (o in listOf("", "o")) for (k in listOf("h", "m", "s", "e", "fz", "gy", "ban", "ex", "dk")) for (n in listOf("", "0", "1", "2", "3", "5", "6", "9", "01", "10", "99", "123", "999999999999")) add(o + k + n)
        addAll(listOf("M3", "OM3", "Oh2", "oe1", "e3", " m1", "m1 ", "m 1", "m-1", "m+1", "fz1", "ofz", "o", "", "gy1x", "xgy1", "\u0660", "m\u0663", "h\u0661", "oo1", "omm1", "Gy", "BAN2", "\u017f1", "hand1", "field"))
    }

    private fun notation(): ParityLane = ParityLane(
        "duel-notation",
        "DuelNotation parse, toPlace, at, coordOf, slotCoord, handOrder, label, spoken, zones, piles, Kind; Coord.toString",
        buildList {
            add(ParityCase("the words of a coordinate", buildJsonObject { put("op", "parse"); put("words", T.words(notationWords)) }, JsonArray(notationWords.map { w ->
                DuelNotation.parse(w)?.let { c ->
                    JsonArray(listOf(JsonPrimitive(c.toString()), JsonPrimitive(c.mine), JsonPrimitive(c.kind.name), int(c.index), JsonPrimitive(DuelNotation.label(c)), JsonPrimitive(DuelNotation.spoken(c)), placeJson(DuelNotation.toPlace(c, 0)), placeJson(DuelNotation.toPlace(c, 1))))
                } ?: JsonNull
            })))
            add(ParityCase("the zones and the piles", buildJsonObject { put("op", "zones") }, buildJsonObject {
                for (mine in listOf(true, false)) { put("zones $mine", T.words(DuelNotation.zones(mine).map { it.toString() })); put("piles $mine", T.words(DuelNotation.piles(mine).map { it.toString() })) }
                put("kinds", buildJsonArray { DuelNotation.Kind.entries.forEach { add(JsonArray(listOf(JsonPrimitive(it.name), JsonPrimitive(it.short), text(it.pile?.name), JsonPrimitive(it.onField)))) } })
                put("made", buildJsonArray { for (k in DuelNotation.Kind.entries) for (mine in listOf(true, false)) for (i in listOf(null, 0, 4, 9, 10)) DuelNotation.Coord(mine, k, i).let { c -> add("$c | ${DuelNotation.label(c)} | ${DuelNotation.spoken(c)} | ${ParityDuel.placeWord(DuelNotation.toPlace(c, 1))}") } })
                put("within", JsonArray(listOf(true, false).map { mine -> JsonArray(DuelNotation.zones(mine).map { int(it.index) }) }))
                put("places", JsonArray(allPlaces.map { p -> JsonArray(listOf(text(DuelNotation.slotCoord(p, 0)), text(DuelNotation.slotCoord(p, 1)))) }))
            }))
            for (t in listOf(T.main, T.leak, T.crowd, T.full, T.solo, T.bare, T.leak.with("laid to leak, another secret", 78L))) {
                val words = notationWords.filter { DuelNotation.parse(it)?.index != null }.filter { it.length < 6 }.distinct()
                add(ParityCase(t.name, buildJsonObject { put("op", "table"); t.json(this); put("words", T.words(words)) }, JsonArray((0..1).map { viewer -> buildJsonObject {
                    val s = t.state
                    put("at", JsonArray(words.map { int(DuelNotation.at(s, it, viewer, t.secret)) }))
                    put("coords", JsonArray(s.cards.keys.map { text(DuelNotation.coordOf(s, it, viewer, t.secret)) }))
                    put("hands", JsonArray((0..1).map { T.ints(DuelNotation.handOrder(s, it, viewer, t.secret)) }))
                } })))
            }
        },
    )

    private val allPlaces: List<Place> = buildList {
        for (seat in 0..1) {
            for (k in ZoneKind.entries) for (i in listOf(0, 1, 4)) add(Place.Zone(seat, k, i))
            for (k in PileKind.entries) for (at in listOf(null, 0, 3, -1)) add(Place.Pile(seat, k, at))
        }
        add(Place.Under(1)); add(Place.Void)
    }

    private fun after(s: DuelState, a: DuelAction): DuelState? = runCatching { (DuelRules.apply(s, a, null) as? Outcome.Ok)?.state }.getOrNull()

    /** What the log says of [a] to each viewer: null for the table's own, both seats; after it if it is made, else before. */
    private fun said(s: DuelState, a: DuelAction, book: ScriptBook = ScriptBook.EMPTY, fx: FxTag? = null, by: Int? = 1): JsonElement {
        val next = after(s, a) ?: s
        val each = listOf(null, 0, 1).map { viewer -> T.or { JsonPrimitive(DuelWords.say(s, next, DuelEntry(3, 0L, by, 0, a, fx = fx), viewer, T.catalog, book)) } }
        return each.distinct().singleOrNull() ?: JsonArray(each)
    }
}

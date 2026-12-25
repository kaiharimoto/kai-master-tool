package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.CardInst
import com.kaiharimoto.mastertool.core.duel.CardKind
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelEntry
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelRandom
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.Lock
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.effects.Area
import com.kaiharimoto.mastertool.core.duel.effects.Ban
import com.kaiharimoto.mastertool.core.duel.effects.CardFrame
import com.kaiharimoto.mastertool.core.duel.effects.CardScript
import com.kaiharimoto.mastertool.core.duel.effects.CardType
import com.kaiharimoto.mastertool.core.duel.effects.Cause
import com.kaiharimoto.mastertool.core.duel.effects.Chooser
import com.kaiharimoto.mastertool.core.duel.effects.Cmp
import com.kaiharimoto.mastertool.core.duel.effects.Cond
import com.kaiharimoto.mastertool.core.duel.effects.Decision
import com.kaiharimoto.mastertool.core.duel.effects.DeclareKind
import com.kaiharimoto.mastertool.core.duel.effects.Dest
import com.kaiharimoto.mastertool.core.duel.effects.Effect
import com.kaiharimoto.mastertool.core.duel.effects.Event
import com.kaiharimoto.mastertool.core.duel.effects.FxAct
import com.kaiharimoto.mastertool.core.duel.effects.FxCard
import com.kaiharimoto.mastertool.core.duel.effects.FxChain
import com.kaiharimoto.mastertool.core.duel.effects.FxCodec
import com.kaiharimoto.mastertool.core.duel.effects.FxConds
import com.kaiharimoto.mastertool.core.duel.effects.FxEngine
import com.kaiharimoto.mastertool.core.duel.effects.FxEvent
import com.kaiharimoto.mastertool.core.duel.effects.FxFacts
import com.kaiharimoto.mastertool.core.duel.effects.FxFilters
import com.kaiharimoto.mastertool.core.duel.effects.FxFold
import com.kaiharimoto.mastertool.core.duel.effects.FxMove
import com.kaiharimoto.mastertool.core.duel.effects.FxPlay
import com.kaiharimoto.mastertool.core.duel.effects.FxProcs
import com.kaiharimoto.mastertool.core.duel.effects.FxRead
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.FxRules
import com.kaiharimoto.mastertool.core.duel.effects.FxRun
import com.kaiharimoto.mastertool.core.duel.effects.FxScope
import com.kaiharimoto.mastertool.core.duel.effects.FxSource
import com.kaiharimoto.mastertool.core.duel.effects.FxState
import com.kaiharimoto.mastertool.core.duel.effects.FxSteps
import com.kaiharimoto.mastertool.core.duel.effects.FxTable
import com.kaiharimoto.mastertool.core.duel.effects.FxTag
import com.kaiharimoto.mastertool.core.duel.effects.FxVocab
import com.kaiharimoto.mastertool.core.duel.effects.FxWalk
import com.kaiharimoto.mastertool.core.duel.effects.Filter
import com.kaiharimoto.mastertool.core.duel.effects.Includes
import com.kaiharimoto.mastertool.core.duel.effects.Join
import com.kaiharimoto.mastertool.core.duel.effects.Kind
import com.kaiharimoto.mastertool.core.duel.effects.Landing
import com.kaiharimoto.mastertool.core.duel.effects.LenientCond
import com.kaiharimoto.mastertool.core.duel.effects.LenientFilter
import com.kaiharimoto.mastertool.core.duel.effects.LenientNum
import com.kaiharimoto.mastertool.core.duel.effects.LevelRule
import com.kaiharimoto.mastertool.core.duel.effects.LinkArrow
import com.kaiharimoto.mastertool.core.duel.effects.LinkRef
import com.kaiharimoto.mastertool.core.duel.effects.Mat
import com.kaiharimoto.mastertool.core.duel.effects.NegWhat
import com.kaiharimoto.mastertool.core.duel.effects.Num
import com.kaiharimoto.mastertool.core.duel.effects.On
import com.kaiharimoto.mastertool.core.duel.effects.Op
import com.kaiharimoto.mastertool.core.duel.effects.Opt
import com.kaiharimoto.mastertool.core.duel.effects.Pending
import com.kaiharimoto.mastertool.core.duel.effects.Pick
import com.kaiharimoto.mastertool.core.duel.effects.Pos
import com.kaiharimoto.mastertool.core.duel.effects.Proc
import com.kaiharimoto.mastertool.core.duel.effects.ProcKind
import com.kaiharimoto.mastertool.core.duel.effects.Rel
import com.kaiharimoto.mastertool.core.duel.effects.Respond
import com.kaiharimoto.mastertool.core.duel.effects.Restriction
import com.kaiharimoto.mastertool.core.duel.effects.ScriptBook
import com.kaiharimoto.mastertool.core.duel.effects.Span
import com.kaiharimoto.mastertool.core.duel.effects.Spot
import com.kaiharimoto.mastertool.core.duel.effects.Stat
import com.kaiharimoto.mastertool.core.duel.effects.Step
import com.kaiharimoto.mastertool.core.duel.effects.SummonRule
import com.kaiharimoto.mastertool.core.duel.effects.Timing
import com.kaiharimoto.mastertool.core.duel.effects.Trigger
import com.kaiharimoto.mastertool.core.duel.effects.Where
import com.kaiharimoto.mastertool.core.duel.effects.catalog
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.random.Random
import com.kaiharimoto.mastertool.core.model.Attribute as CardAttribute
import kotlinx.serialization.KSerializer
import kotlinx.serialization.builtins.ListSerializer

/*
 * R4.2, the duel's effects engine (docs/perf/RUST-PLAN.md): the vocabulary read and written (`fx-codec`), the book and its
 * walks (`fx-book`), a card's facts (`fx-facts`), filters and conditions (`fx-filters`), the rules (`fx-rules`), the
 * engine's state folded from a log (`fx-state`), and seeded walks in which every legal move is listed and made
 * (`fx-moves`). Every card is FxRef's, made-up passcodes 900000001 to 900000101; seeded walks draw from
 * `DuelRandom.forEntry`, the app's own dice.
 *
 * A table is given to the port as a duel file (`record`) and the scripts that stand in for FxRef's (`book`): the port
 * reads the file, folds the engine's state from it and plays on. `FxState` has no file of its own, so it is written here
 * in a shape of this file's (`fx`), its lists in their order and its look-up sets and maps sorted.
 */
internal object ParityEffects {
    fun lanes(): List<ParityLane> = listOf(codec(), book(), facts(), filters(), rules(), state(), moves()).map { l ->
        ParityLane(l.name, l.kotlin, l.cases.map { c -> ParityCase(c.name, c.input, packed(c.expect), c.note) })
    }

    /**
     * The controls copy a case's whole answer once for every node in it and hold the copies together
     * (`each_value_changed`), so a case costs the square of its nodes. An answer of more than [MOST_NODES] nodes has
     * each part of at most [MOST_PACKED] nodes written as one value, its canonical text: keys sorted, no spaces, the
     * escapes `serde_json` writes. The Rust runner writes its answers the same way (`effects::packed`).
     */
    private const val MOST_NODES = 400
    private const val MOST_PACKED = 64

    private fun nodes(e: JsonElement): Int = when (e) {
        is JsonObject -> 1 + e.values.sumOf { nodes(it) }
        is JsonArray -> 1 + e.sumOf { nodes(it) }
        else -> 1
    }

    internal fun packed(expect: JsonElement): JsonElement = if (nodes(expect) <= MOST_NODES) expect else pack(ParityDuel.out(expect))

    private fun pack(e: JsonElement): JsonElement = when {
        (e is JsonObject || e is JsonArray) && nodes(e) <= MOST_PACKED -> JsonPrimitive(buildString { canonical(e, this) })
        e is JsonObject -> JsonObject(e.mapValues { (_, v) -> pack(v) })
        e is JsonArray -> JsonArray(e.map { pack(it) })
        else -> e
    }

    internal fun canonical(e: JsonElement, out: StringBuilder) {
        when (e) {
            is JsonObject -> {
                out.append('{')
                e.keys.sorted().forEachIndexed { i, k ->
                    if (i > 0) out.append(',')
                    quoted(k, out)
                    out.append(':')
                    canonical(e.getValue(k), out)
                }
                out.append('}')
            }
            is JsonArray -> {
                out.append('[')
                e.forEachIndexed { i, v ->
                    if (i > 0) out.append(',')
                    canonical(v, out)
                }
                out.append(']')
            }
            is JsonPrimitive -> if (e.isString) quoted(e.content, out) else out.append(e.content)
        }
    }

    private fun quoted(s: String, out: StringBuilder) {
        val hex = "0123456789abcdef"
        out.append('"')
        for (c in s) {
            when {
                c == '"' -> out.append("\\\"")
                c == '\\' -> out.append("\\\\")
                c == '\n' -> out.append("\\n")
                c == '\r' -> out.append("\\r")
                c == '\t' -> out.append("\\t")
                c == '\b' -> out.append("\\b")
                c == '\u000c' -> out.append("\\f")
                c < ' ' -> out.append("\\u00").append(hex[c.code shr 4]).append(hex[c.code and 15])
                else -> out.append(c)
            }
        }
        out.append('"')
    }

    private val dj = DuelCodec.json

    private fun el(text: String): JsonElement = Json.parseToJsonElement(text)

    private fun scriptEl(s: CardScript): JsonElement = el(FxCodec.encode(s))

    fun filterEl(f: Filter?): JsonElement = f?.let { el(FxCodec.json.encodeToString(LenientFilter, it)) } ?: JsonNull

    private fun condEl(c: Cond): JsonElement = el(FxCodec.json.encodeToString(LenientCond, c))

    private fun numEl(n: Num): JsonElement = el(FxCodec.json.encodeToString(LenientNum, n))

    private fun restrictionEl(r: Restriction): JsonElement = el(FxCodec.json.encodeToString(Restriction.serializer(), r))

    fun tagEl(t: FxTag): JsonElement = el(dj.encodeToString(FxTag.serializer(), t))

    private fun placeEl(p: Place?): JsonElement = if (p == null) JsonNull else JsonPrimitive(ParityDuel.placeWord(p))

    private fun ints(xs: Iterable<Int>): JsonArray = buildJsonArray { xs.forEach { add(it) } }

    private fun strs(xs: Iterable<String>): JsonArray = buildJsonArray { xs.forEach { add(it) } }

    private fun opt(n: Int?): JsonElement = n?.let { JsonPrimitive(it) } ?: JsonNull

    private fun optS(s: String?): JsonElement = s?.let { JsonPrimitive(it) } ?: JsonNull

    /** A map's entries in their order, as pairs: where the order is read (a link's bindings, a memo's). */
    private fun pairs(m: Map<String, List<Int>>): JsonArray = buildJsonArray { m.forEach { (k, v) -> add(buildJsonArray { add(k); add(ints(v)) }) } }

    // ---- the engine's values, in this file's shapes ----------------------------------------------------------

    fun cardEl(c: FxCard?): JsonElement = if (c == null) JsonNull else buildJsonObject {
        put("code", c.code)
        put("name", c.name)
        put("type", c.type.name)
        put("frames", strs(c.frames.sortedBy { it.ordinal }.map { it.name }))
        put("sub", optS(c.sub))
        put("level", opt(c.level))
        put("rank", opt(c.rank))
        put("link", opt(c.link))
        put("arrows", strs(c.arrows.sortedBy { it.ordinal }.map { it.name }))
        put("attribute", optS(c.attribute?.name))
        put("race", optS(c.race))
        put("atk", opt(c.atk))
        put("def", opt(c.def))
        put("scale", opt(c.scale))
    }

    fun eventEl(e: FxEvent): JsonElement = buildJsonObject {
        put("event", e.event.name)
        put("uid", e.uid)
        put("seat", e.seat)
        put("from", placeEl(e.from))
        put("to", placeEl(e.to))
        put("cause", optS(e.cause?.name))
        put("summon", optS(e.summon?.name))
        put("source", opt(e.source))
        put("batch", e.batch)
    }

    private fun pendingEl(p: Pending): JsonElement = buildJsonObject {
        put("uid", p.uid); put("card", p.card); put("effect", p.effect); put("seat", p.seat)
        put("mandatory", p.mandatory); put("event", eventEl(p.event)); put("last", p.last)
    }

    private fun declaredEl(d: com.kaiharimoto.mastertool.core.duel.effects.Declared): JsonElement =
        buildJsonObject { put("kind", d.kind.name); put("value", d.value); put("word", d.word) }

    /** [FxState] in this file's shape: lists in order, look-up sets and maps sorted. */
    fun fxEl(fx: FxState): JsonObject = buildJsonObject {
        put("turn", fx.turn)
        put("normals", buildJsonObject { fx.normals.toSortedMap().forEach { (k, v) -> put(k.toString(), v) } })
        put("grants", buildJsonArray { fx.grants.forEach { g -> add(buildJsonObject { put("seat", g.seat); put("source", g.source); put("filter", filterEl(g.filter)); put("used", g.used) }) } })
        put("uses", buildJsonArray {
            fx.uses.forEach { u ->
                add(buildJsonObject {
                    put("seat", u.seat); put("card", u.card); put("effect", u.effect); put("key", u.key); put("uid", u.uid)
                    put("life", u.life); put("turn", u.turn); put("duel", u.duel); put("link", opt(u.link)); put("refunds", u.refunds)
                })
            }
        })
        put("summoned", buildJsonObject { fx.summoned.toSortedMap().forEach { (k, v) -> put(k.toString(), v.name) } })
        put("sent", ints(fx.sent.sorted()))
        put("setCards", ints(fx.setCards.sorted()))
        put("specials", buildJsonObject { fx.specials.toSortedMap().forEach { (k, v) -> put(k.toString(), ints(v.sorted())) } })
        put("restrictions", buildJsonArray {
            fx.restrictions.forEach { r ->
                add(buildJsonObject {
                    put("restriction", restrictionEl(r.restriction)); put("seat", r.seat); put("source", r.source); put("turn", r.turn)
                    put("lock", opt(r.lock)); put("link", opt(r.link))
                })
            }
        })
        put("deeds", buildJsonArray { fx.deeds.forEach { d -> add(buildJsonObject { put("seat", d.seat); put("uid", d.uid); put("ban", d.ban.name); put("extra", d.extra); put("link", opt(d.link)) }) } })
        put("links", buildJsonArray {
            fx.links.forEach { l ->
                add(buildJsonObject {
                    put("link", l.link); put("seat", l.seat); put("uid", l.uid); put("card", l.card); put("effect", l.effect); put("speed", l.speed)
                    put("bound", pairs(l.bound)); put("effectNegated", l.effectNegated); put("script", l.script); put("verified", l.verified)
                    put("lives", buildJsonObject { l.lives.toSortedMap().forEach { (k, v) -> put(k.toString(), v) } })
                    put("declared", buildJsonArray { l.declared.forEach { (k, v) -> add(buildJsonArray { add(k); add(declaredEl(v)) }) } })
                    put("life", l.life)
                })
            }
        })
        put("pending", buildJsonArray { fx.pending.forEach { add(pendingEl(it)) } })
        put("levels", buildJsonArray { fx.levels.forEach { c -> add(buildJsonObject { put("uid", c.uid); put("life", c.life); put("to", opt(c.to)); put("by", opt(c.by)); put("until", c.until) }) } })
        put("negated", buildJsonArray { fx.negated.forEach { n -> add(buildJsonObject { put("uid", n.uid); put("life", n.life); put("until", n.until) }) } })
        put("proper", ints(fx.proper.sorted()))
        put("lives", buildJsonObject { fx.lives.toSortedMap().forEach { (k, v) -> put(k.toString(), v) } })
        put("tokens", buildJsonObject { fx.tokens.toSortedMap().forEach { (k, v) -> put(k.toString(), cardEl(v)) } })
        put("inferred", fx.inferred)
        put("rolls", fx.rolls)
        put("batch", fx.batch)
        put("since", fx.since)
        put("priority", opt(fx.priority))
        put("passes", fx.passes)
        put("resolving", fx.resolving)
    }

    private fun sourceEl(s: FxSource?): JsonElement = if (s == null) JsonNull else buildJsonObject { put("uid", s.uid); put("effect", s.effect); put("label", s.label) }

    private fun landingEl(l: Landing?): JsonElement = if (l == null) JsonNull else buildJsonObject {
        put("dest", l.dest.name); put("seat", l.seat); put("positions", strs(l.positions.map { it.name }))
    }

    private fun spotEl(s: Spot): JsonElement = buildJsonObject { put("rel", s.rel.name); put("area", s.area.name) }

    fun decisionEl(d: Decision): JsonObject = when (d) {
        is Decision.Cards -> buildJsonObject {
            put("t", "cards"); put("why", d.why); put("among", ints(d.among)); put("min", d.min); put("max", d.max); put("purpose", d.purpose.name)
            put("to", landingEl(d.to)); put("from", buildJsonArray { d.from.forEach { add(placeEl(it)) } }); put("effect", sourceEl(d.effect))
            put("step", optS(d.step)); put("hidden", d.hidden); put("looked", buildJsonArray { d.looked.forEach { add(spotEl(it)) } }); put("by", opt(d.by))
            put("refused", buildJsonArray { d.refused.forEach { (k, v) -> add(buildJsonArray { add(k); add(v) }) } }); put("stepKind", optS(d.stepKind?.name))
        }
        is Decision.Zone -> buildJsonObject {
            put("t", "zone"); put("among", buildJsonArray { d.among.forEach { add(placeEl(it)) } }); put("card", opt(d.card))
            put("positions", strs(d.positions.map { it.name })); put("effect", sourceEl(d.effect))
            put("closed", buildJsonArray { d.closed.forEach { (k, v) -> add(buildJsonArray { add(placeEl(k)); add(v) }) } })
        }
        is Decision.Position -> buildJsonObject { put("t", "position"); put("card", d.card); put("among", strs(d.among.map { it.name })); put("effect", sourceEl(d.effect)) }
        is Decision.Order -> buildJsonObject { put("t", "order"); put("triggers", buildJsonArray { d.triggers.forEach { add(pendingEl(it)) } }); put("labels", strs(d.labels)); put("by", opt(d.by)) }
        is Decision.YesNo -> buildJsonObject { put("t", "yesno"); put("why", d.why); put("effect", sourceEl(d.effect)); put("by", opt(d.by)) }
        is Decision.Option -> buildJsonObject { put("t", "option"); put("among", strs(d.among)); put("effect", sourceEl(d.effect)) }
        is Decision.Declare -> buildJsonObject { put("t", "declare"); put("kind", d.kind.name); put("among", strs(d.among)); put("effect", sourceEl(d.effect)); put("open", d.open) }
    }

    fun moveEl(m: FxMove): JsonElement = buildJsonObject {
        when (m) {
            is FxMove.Activate -> { put("t", "activate"); put("uid", m.uid); put("effect", m.effect) }
            is FxMove.NormalSummon -> { put("t", "normal"); put("uid", m.uid); put("set", m.set) }
            is FxMove.Procedure -> { put("t", "proc"); put("uid", m.uid); put("proc", m.proc) }
            is FxMove.Phase -> { put("t", "phase"); put("to", m.to.name) }
            FxMove.Pass -> put("t", "pass")
            FxMove.Resolve -> put("t", "resolve")
        }
    }

    // ---- tables ------------------------------------------------------------------------------------------------

    /**
     * A table as the port is handed it: the duel file, and the scripts that stand in for FxRef's. [t] is the table as
     * the port reads it back: the file's game, and the engine's state folded from its log.
     */
    private class Table(val game: DuelGame, walked: FxTable, val book: List<CardScript>) {
        val t: FxTable = FxTable(game.state, FxFold.fold(game.header, game.played, walked.book, walked.facts, game.state), walked.book, walked.facts, game.header.seed)

        fun input(): JsonObject = buildJsonObject {
            put("record", DuelCodec.encode(game.record()))
            put("book", strs(book.map { FxCodec.encode(it) }))
        }
    }

    private fun bookOf(variants: List<CardScript>): ScriptBook = if (variants.isEmpty()) FxRef.book else FxRef.bookWith(*variants.toTypedArray())

    /** Answers at random from [r], one time in [cancelOneIn] out of bounds (FxWalker's), every decision and answer noted. */
    private class Noting(r: Random, cancelOneIn: Int) : Chooser {
        private val inner = Chooser { d ->
            if (cancelOneIn > 0 && r.nextInt(cancelOneIn) == 0) return@Chooser Chooser.CANCEL
            when (d) {
                is Decision.Cards -> d.among.indices.shuffled(r).take(r.nextInt(d.min, d.max.coerceAtMost(d.among.size) + 1))
                is Decision.Zone -> listOf(r.nextInt(d.among.size))
                is Decision.Position -> listOf(r.nextInt(d.among.size))
                is Decision.Order -> d.triggers.indices.shuffled(r)
                is Decision.YesNo -> listOf(r.nextInt(2))
                is Decision.Option -> listOf(r.nextInt(d.among.size))
                is Decision.Declare -> listOf(r.nextInt(d.among.size))
            }
        }
        val put = ArrayList<List<Int>>()
        val seen = ArrayList<JsonElement>()
        override fun choose(d: Decision): List<Int> {
            val a = inner.choose(d)
            put += a
            seen += buildJsonObject { put("d", decisionEl(d)); put("put", ints(a)) }
            return a
        }
        override fun told(d: Decision, answer: List<Int>) {
            seen += buildJsonObject { put("d", decisionEl(d)); put("told", ints(answer)) }
        }
    }

    /** Engine moves made at random on [start], each committed to the log with its tags, as `FxWalker.walk` does. */
    private fun walked(start: Pair<DuelGame, FxTable>, seed: Long, steps: Int): Pair<DuelGame, FxTable> {
        var (game, t) = start
        val r = DuelRandom.forEntry(seed, 0)
        repeat(steps) {
            val seat = FxEngine.next(t)
            val all = FxEngine.moves(t, seat)
            if (all.isEmpty()) return game to t
            val effects = all.filter { it !is FxMove.Phase }
            val moves = if (effects.isNotEmpty() && r.nextInt(8) != 0) effects else all
            val p = FxEngine.play(t, seat, moves[r.nextInt(moves.size)], Noting(r, 0))
            if (p is FxPlay.Done) {
                val c = game.act(p.actions, seat, fx = p.tags)
                check(c.ok) { "the walk's commit was refused: ${c.problem}" }
                game = c.game
                t = FxTable(p.state, p.fx, t.book, t.facts, t.seed)
                if (p.state.phase == DuelPhase.END) return game to t
            }
        }
        return game to t
    }

    private fun slot(code: Int, index: Int, pos: CardPosition = CardPosition.FACE_UP_ATK, kind: ZoneKind = ZoneKind.MONSTER) = FxRef.Slot(code, index, pos, kind)

    private fun set(code: Int, index: Int) = slot(code, index, CardPosition.FACE_DOWN_DEF, ZoneKind.SPELL)

    private val theirDeck = listOf(FxRef.PAWN, FxRef.MANDATE, FxRef.ECHO, FxRef.PAWN, FxRef.WARD, FxRef.SCOUT, FxRef.EMBER)

    /** The reference tables the walks start from, each by its name: what FxRef builds, and laid out by `FxRef.game`. */
    internal class Laid(val name: String, val spec: JsonObject, val variants: List<CardScript>, val make: () -> Pair<DuelGame, FxTable>)

    private fun sideEl(s: FxRef.Side): JsonObject = buildJsonObject {
        put("hand", ints(s.hand)); put("gy", ints(s.gy)); put("banished", ints(s.banished)); put("deck", ints(s.deck)); put("extra", ints(s.extra))
        put("field", buildJsonArray { s.field.forEach { f -> add(buildJsonArray { add(f.code); add(f.index); add(f.pos.name); add(f.kind.name) }) } })
    }

    internal fun laid(name: String, you: FxRef.Side, them: FxRef.Side, turn: Int, active: Int, phase: DuelPhase, seed: Long, variants: List<CardScript> = emptyList()) = Laid(
        name,
        buildJsonObject {
            put("you", sideEl(you)); put("them", sideEl(them)); put("turn", turn); put("active", active); put("phase", phase.name); put("seed", seed)
            put("book", strs(variants.map { FxCodec.encode(it) }))
        },
        variants,
    ) { FxRef.game(you, them, turn, active, phase, bookOf(variants), seed) }

    internal fun full(seed: Long) = Laid("full", buildJsonObject { put("full", seed) }, emptyList()) { FxRef.full(seed) }

    internal val tables: List<Laid> by lazy {
        val r = FxRef
        listOf(
            laid(
                "their turn",
                FxRef.Side(
                    hand = listOf(r.VEIL, r.WARD, r.FLASH, r.SCOUT, r.ECHO, r.OFFERING),
                    field = listOf(slot(r.SCOUT, 0), slot(r.WARD, 2, CardPosition.FACE_UP_DEF), set(r.DENIAL, 0), set(r.SNARE, 1), set(r.FLASH, 2)),
                    gy = listOf(r.SCOUT, r.MANDATE), deck = listOf(r.SCOUT, r.ECHO, r.PAWN, r.KNIGHT, r.EMBER, r.LAMP),
                ),
                FxRef.Side(
                    hand = listOf(r.SCOUT, r.LAMP, r.CALL, r.OFFERING, r.MILL, r.PURGE, r.BEACON, r.OATH, r.SIEVE, r.SEEDS),
                    field = listOf(slot(r.TINKER, 0), slot(r.EMBER, 1), slot(r.LORD, 3), set(r.SNARE, 0)),
                    gy = listOf(r.ECHO), deck = theirDeck + listOf(r.BEACON, r.SCOUT, r.LAMP), extra = listOf(r.REGENT, r.BRIDGE, r.PALADIN),
                ),
                turn = 4, active = 1, phase = DuelPhase.MAIN1, seed = 11L,
            ),
            laid(
                "summons",
                FxRef.Side(
                    hand = listOf(r.KNIGHT, r.COLOSSUS, r.SWING, r.WARDEN, r.RITE, r.ORACLE, r.FUSION, r.SEEDS, r.RALLY, r.LAMP, r.SCOUT),
                    field = listOf(slot(r.SCOUT, 0), slot(r.PAWN, 1), slot(r.LAMP, 2), slot(r.SPRITE, 3), slot(r.TINKER, 4, CardPosition.FACE_UP_DEF)),
                    gy = listOf(r.ORACLE, r.CHIMERA), deck = listOf(r.SCOUT, r.PAWN, r.ECHO, r.KNIGHT, r.BEACON, r.SWING, r.LAMP, r.SPRITE),
                    extra = listOf(r.BRIDGE, r.ARCH, r.SPIDER, r.PALADIN, r.REGENT, r.CHIMERA, r.LORD),
                ),
                FxRef.Side(hand = listOf(r.WARD, r.VEIL), field = listOf(slot(r.PAWN, 2), set(r.DENIAL, 1)), deck = theirDeck),
                turn = 2, active = 0, phase = DuelPhase.MAIN1, seed = 12L,
            ),
            laid(
                "first turn",
                FxRef.Side(
                    hand = listOf(r.SCOUT, r.LAMP, r.ECHO, r.OATH, r.CROSSROADS, r.GROUNDS, r.KNIGHT, r.MANDATE),
                    deck = listOf(r.SCOUT, r.ECHO, r.MANDATE, r.EMBER, r.PAWN, r.LAMP, r.TINKER, r.BEACON, r.SCOUT_ALT),
                    extra = listOf(r.SPIDER, r.BRIDGE),
                ),
                FxRef.Side(hand = listOf(r.VEIL, r.WARD), deck = theirDeck),
                turn = 1, active = 0, phase = DuelPhase.MAIN1, seed = 13L,
            ),
            laid(
                "zones",
                FxRef.Side(
                    hand = listOf(r.SCOUT, r.CALL, r.SEEDS, r.GROUNDS, r.EDICT, r.FLASH, r.PURGE, r.BEACON),
                    field = listOf(
                        slot(r.PAWN, 0), slot(r.TINKER, 1, CardPosition.FACE_DOWN_DEF), slot(r.BRIDGE, 0, kind = ZoneKind.EMZ),
                        slot(r.GROUNDS, 0, CardPosition.FACE_UP_ATK, ZoneKind.FIELD), set(r.SNARE, 0), slot(r.EDICT, 1, kind = ZoneKind.SPELL),
                        set(r.FLASH, 2), set(r.CALL, 3),
                    ),
                    deck = listOf(r.SCOUT, r.LAMP, r.PAWN, r.ECHO, r.SCOUT_ALT), extra = listOf(r.ARCH, r.SPIDER, r.REGENT),
                ),
                FxRef.Side(
                    hand = listOf(r.FLASH), field = listOf(slot(r.SCOUT, 0), slot(r.ARCH, 1, kind = ZoneKind.EMZ), slot(r.EDICT, 0, kind = ZoneKind.SPELL), set(r.DENIAL, 4)),
                    deck = theirDeck,
                ),
                turn = 3, active = 0, phase = DuelPhase.MAIN1, seed = 14L,
            ),
            laid(
                "late",
                FxRef.Side(
                    hand = listOf(r.ECHO, r.MANDATE, r.OFFERING, r.MILL, r.SIEVE),
                    field = listOf(slot(r.SCOUT, 1), slot(r.MANDATE, 2), slot(r.ECHO, 3)),
                    gy = listOf(r.SCOUT, r.LAMP), deck = listOf(r.ECHO, r.MANDATE, r.EMBER, r.SCOUT),
                ),
                FxRef.Side(hand = listOf(r.WARD, r.ECHO), field = listOf(slot(r.EMBER, 0), slot(r.MANDATE, 1)), deck = theirDeck),
                turn = 5, active = 0, phase = DuelPhase.MAIN2, seed = 15L,
            ),
            laid(
                "variants",
                FxRef.Side(
                    hand = listOf(r.KNIGHT, r.SWING, r.SPRITE, r.OATH, r.MILL, r.CROSSROADS, r.OFFERING, r.SEEDS, r.RALLY, r.PURGE, r.COLOSSUS, r.WARDEN),
                    field = listOf(slot(r.TINKER, 0), slot(r.PAWN, 1), slot(r.LAMP, 2), slot(r.LORD, 3), slot(r.GROUNDS, 0, kind = ZoneKind.FIELD), set(r.SNARE, 1)),
                    gy = listOf(r.SCOUT, r.ECHO, r.EMBER), banished = listOf(r.SCOUT_ALT),
                    deck = listOf(r.SCOUT, r.ECHO, r.MANDATE, r.EMBER, r.PAWN, r.LAMP, r.TINKER, r.KNIGHT, r.SPRITE, r.BEACON, r.SWING, r.WARD),
                    extra = listOf(r.BRIDGE, r.ARCH, r.SPIDER, r.PALADIN, r.REGENT, r.CHIMERA),
                ),
                FxRef.Side(
                    hand = listOf(r.WARD, r.VEIL, r.FLASH), field = listOf(slot(r.SCOUT, 0), slot(r.EMBER, 1, CardPosition.FACE_UP_DEF), slot(r.PAWN, 2), set(r.DENIAL, 0)),
                    gy = listOf(r.ECHO), deck = theirDeck,
                ),
                turn = 2, active = 0, phase = DuelPhase.MAIN1, seed = 16L, variants = variants,
            ),
            laid(
                "variants, their turn",
                FxRef.Side(
                    hand = listOf(r.SWING, r.VEIL, r.WARD, r.OATH), field = listOf(slot(r.SWING, 0), slot(r.KNIGHT, 1), set(r.DENIAL, 0), set(r.SNARE, 1)),
                    gy = listOf(r.SCOUT, r.SPRITE), deck = listOf(r.SCOUT, r.ECHO, r.PAWN, r.KNIGHT, r.SPRITE),
                ),
                FxRef.Side(
                    hand = listOf(r.SCOUT, r.CALL, r.COLOSSUS, r.CROSSROADS, r.MILL, r.SEEDS, r.OATH, r.LAMP, r.SPRITE),
                    field = listOf(slot(r.TINKER, 0), slot(r.PAWN, 1), slot(r.SCOUT_ALT, 2)),
                    gy = listOf(r.ECHO, r.EMBER), deck = theirDeck + listOf(r.KNIGHT, r.SWING), extra = listOf(r.SPIDER, r.BRIDGE, r.REGENT),
                ),
                turn = 6, active = 1, phase = DuelPhase.MAIN1, seed = 17L, variants = variants,
            ),
        )
    }

    // ---- the variant scripts: words no reference script says --------------------------------------------------

    private fun you(a: Area) = Spot(Rel.YOU, a)
    private fun them(a: Area) = Spot(Rel.THEM, a)
    private fun steps(vararg op: Op) = op.map { Step(it) }
    private val example = Filter.NameHas("Example")
    private val monster = Filter.Kind(CardType.MONSTER)
    private fun all(vararg f: Filter) = Filter.All(f.toList())

    val variants: List<CardScript> by lazy {
        val r = FxRef
        listOf(
            // Pays its own ATK, draws for both seats, then shuffles the other's hand: twice a turn by name.
            CardScript(
                r.KNIGHT, name = "Example Knight", summon = SummonRule(tributes = 0),
                effects = listOf(
                    Effect(
                        "e1", "Toll", Kind.IGNITION, from = setOf(Where.MONSTER_ZONE), opt = Opt.ByName(times = 2),
                        cost = steps(Op.PayLp(Num.Of(Stat.ATK))),
                        does = listOf(Step(Op.Draw(1, Rel.ANY)), Step(Op.Shuffle(Rel.THEM, Area.HAND), Join.ALSO)),
                    ),
                    Effect(
                        "e2", "Recall", Kind.QUICK, from = setOf(Where.GY), opt = Opt.PerDuel, condition = Cond.Phase(setOf(DuelPhase.MAIN1, DuelPhase.MAIN2, DuelPhase.BATTLE)),
                        does = steps(Op.Move(Pick(ref = Pick.SELF), Dest.MONSTER_ZONE, faceDown = true)),
                    ),
                ),
            ),
            // A Tribute Summon's trigger: the lowest ATK they control destroyed, then damage by their GY.
            CardScript(
                r.COLOSSUS, name = "Example Colossus",
                effects = listOf(
                    Effect(
                        "e1", "Crush", Kind.TRIGGER, from = setOf(Where.MONSTER_ZONE),
                        trigger = Trigger(On(Event.NORMAL_SUMMONED, summon = listOf(ProcKind.TRIBUTE)), optional = false),
                        does = listOf(
                            Step(Op.Destroy(Pick(all = true, from = listOf(them(Area.MONSTERS)), where = Filter.Lowest(Stat.ATK)))),
                            Step(Op.Lp(Rel.THEM, Num.Count(listOf(them(Area.GY)))), Join.THEN),
                        ),
                    ),
                ),
            ),
            // A quick Level and counters, in the Main and Battle Phases.
            CardScript(
                r.SWING, name = "Example Swing",
                effects = listOf(
                    Effect(
                        "e1", "Spin", Kind.QUICK, from = setOf(Where.MONSTER_ZONE), opt = Opt.PerCopy, condition = Cond.Phase(setOf(DuelPhase.MAIN1, DuelPhase.BATTLE)),
                        does = listOf(Step(Op.ChangeLevel(Pick(ref = Pick.SELF), to = Num.Const(7))), Step(Op.Counter(Pick(ref = Pick.SELF), "spin", 2), Join.WITH)),
                    ),
                    Effect(
                        "e2", "Unspin", Kind.IGNITION, from = setOf(Where.MONSTER_ZONE),
                        condition = Cond.Compare(Num.Of(Stat.LEVEL), Cmp.GT, Num.Const(4)),
                        does = listOf(Step(Op.Counter(Pick(ref = Pick.SELF), "spin", -1)), Step(Op.Return(Pick(ref = Pick.SELF), Dest.EXTRA), Join.AND_IF_YOU_DO)),
                    ),
                ),
            ),
            // Normal Summoned: Special Summon one of the same Level from the Deck in Defense Position.
            CardScript(
                r.SPRITE, name = "Plain Sprite",
                effects = listOf(
                    Effect(
                        "e1", "Call", Kind.TRIGGER, from = setOf(Where.MONSTER_ZONE),
                        trigger = Trigger(On(Event.SUMMONED, from = Where.HAND, summon = listOf(ProcKind.NORMAL)), timing = Timing.WHEN),
                        does = steps(Op.SpecialSummon(Pick(from = listOf(you(Area.DECK)), where = all(Filter.Same(Stat.LEVEL, Pick.SELF), Filter.NotSelf), upTo = true, n = 2), Pos.DEFENSE)),
                    ),
                    Effect(
                        "e2", "Spark", Kind.TRIGGER, from = setOf(Where.GY), trigger = Trigger(On(Event.SENT_TO_GY, from = Where.MONSTER_ZONE, cause = Cause.MATERIAL)),
                        does = steps(Op.Lp(Rel.YOU, Num.Const(200))),
                    ),
                ),
            ),
            // Declarations of each kind, and a banish of what was named.
            CardScript(
                r.OATH, name = "Example Oath",
                effects = listOf(
                    Effect(
                        "e1", "Name", Kind.ACTIVATION, from = setOf(Where.HAND, Where.SPELL_ZONE),
                        does = listOf(
                            Step(Op.Declare(DeclareKind.NAME, among = example, bind = "n")),
                            Step(Op.Declare(DeclareKind.TYPE, bind = "ty"), Join.ALSO),
                            Step(Op.Declare(DeclareKind.LEVEL, bind = "lv"), Join.WITH),
                            Step(Op.Banish(Pick(from = listOf(you(Area.DECK)), where = Filter.AnyOf(listOf(Filter.Declared("n"), Filter.Declared("ty"), Filter.Declared("lv"))), upTo = true, n = 2), faceDown = true), Join.THEN),
                        ),
                    ),
                ),
            ),
            // A mill of the top three, then cards back from the GY shuffled into the Deck.
            CardScript(
                r.MILL, name = "Example Mill",
                effects = listOf(
                    Effect(
                        "e1", "Mill", Kind.ACTIVATION, from = setOf(Where.HAND, Where.SPELL_ZONE),
                        does = listOf(
                            Step(Op.Send(Pick(top = true, n = 3, from = listOf(you(Area.DECK))))),
                            Step(Op.Return(Pick(from = listOf(you(Area.GY)), where = monster, upTo = true, n = 2), Dest.DECK_SHUFFLED), Join.ALSO),
                            Step(Op.Return(Pick(from = listOf(you(Area.GY)), where = Filter.Kind(CardType.SPELL)), Dest.DECK_BOTTOM), Join.ALSO),
                        ),
                    ),
                ),
            ),
            // A choice of three, one of them with nothing to do, and an if on the hand's size.
            CardScript(
                r.CROSSROADS, name = "Example Crossroads",
                effects = listOf(
                    Effect(
                        "e1", "Choose", Kind.ACTIVATION, from = setOf(Where.HAND, Where.SPELL_ZONE),
                        does = listOf(
                            Step(Op.Choose(listOf(steps(Op.Reveal(Pick(from = listOf(you(Area.HAND)), where = monster))), emptyList(), steps(Op.Return(Pick(from = listOf(them(Area.MONSTERS)), where = Filter.FaceUp), Dest.DECK_TOP))), labels = listOf("Show", "", "Back"))),
                            Step(Op.If(Cond.Count(listOf(you(Area.HAND)), cmp = Cmp.LT, n = Num.Const(4)), then = steps(Op.Draw(1)), otherwise = steps(Op.Discard(Pick()))), Join.THEN),
                        ),
                    ),
                ),
            ),
            // Tribute as a cost; attach to the Xyz Monster you control; detach two.
            CardScript(
                r.OFFERING, name = "Example Offering",
                effects = listOf(
                    Effect(
                        "e1", "Offer", Kind.ACTIVATION, from = setOf(Where.HAND, Where.SPELL_ZONE),
                        cost = steps(Op.Tribute(Pick(where = Filter.Not(Filter.Frame(CardFrame.XYZ))))),
                        targets = listOf(Pick(from = listOf(you(Area.MONSTERS)), where = Filter.Frame(CardFrame.XYZ), bind = "x")),
                        does = listOf(Step(Op.Attach(Pick(from = listOf(you(Area.GY)), where = monster, upTo = true, n = 2), to = "x")), Step(Op.Detach(1, "x"), Join.THEN)),
                    ),
                ),
            ),
            // Tokens for the other side, and a lock on Normal Summons for both, for the Duel.
            CardScript(
                r.SEEDS, name = "Example Seeds",
                effects = listOf(
                    Effect(
                        "e1", "Seeds", Kind.ACTIVATION, from = setOf(Where.HAND, Where.SPELL_ZONE),
                        does = listOf(
                            Step(Op.Token("Weed Token", CardAttribute.DARK, "Plant", 2, 300, 300, n = 2, pos = Pos.ATTACK, rel = Rel.THEM)),
                            Step(Op.Restrict(Restriction(Ban.NORMAL_SUMMON, seat = Rel.ANY, until = Lock.UNTIL_DUEL)), Join.THEN),
                        ),
                    ),
                ),
            ),
            // A Synchro, then an Xyz, then a Link Summon by effect, as each can.
            CardScript(
                r.RALLY, name = "Example Rally",
                effects = listOf(
                    Effect(
                        "e1", "Rally", Kind.ACTIVATION, from = setOf(Where.HAND, Where.SPELL_ZONE),
                        does = steps(Op.Choose(listOf(steps(Op.SynchroSummon()), steps(Op.XyzSummon(Filter.Rank(Span(4, 4)))), steps(Op.LinkSummon(Filter.LinkRating(Span(max = 2)))), steps(Op.NormalSummonAgain(Filter.Level(Span(max = 4))))))),
                    ),
                ),
            ),
            // Destroy what they control that is face-down or set, and their Extra Deck monsters back.
            CardScript(
                r.PURGE, name = "Example Purge",
                effects = listOf(
                    Effect(
                        "e1", "Purge", Kind.ACTIVATION, from = setOf(Where.HAND, Where.SPELL_ZONE), condition = Cond.Not(Cond.ChainEmpty),
                        does = steps(Op.Destroy(Pick(all = true, from = listOf(Spot(Rel.ANY, Area.FIELD)), where = Filter.FaceDown))),
                    ),
                    Effect(
                        "e2", "Sweep", Kind.ACTIVATION, from = setOf(Where.HAND, Where.SPELL_ZONE), condition = Cond.All(listOf(Cond.ChainEmpty, Cond.Turn(Rel.YOU))),
                        does = listOf(
                            Step(Op.Return(Pick(from = listOf(them(Area.MONSTERS)), where = Filter.Frame(CardFrame.LINK), all = true), Dest.EXTRA)),
                            Step(Op.Destroy(Pick(from = listOf(them(Area.MONSTERS)), where = all(Filter.Highest(Stat.DEF), Filter.Def(Span(min = 0))))), Join.ALSO),
                        ),
                    ),
                ),
            ),
            // Inherent from the hand, paying with a discard, once per turn by name.
            CardScript(
                r.WARDEN, name = "Example Warden",
                summon = SummonRule(
                    normal = false, oncePerTurn = true,
                    procs = listOf(Proc.Inherent(Where.HAND, condition = Cond.Lp(Rel.YOU, Cmp.GE, Num.Const(1000)), cost = steps(Op.Discard(Pick(where = Filter.NotSelf))), opt = Opt.ByName(), pos = Pos.EITHER)),
                ),
                effects = listOf(
                    Effect(
                        "e1", "Watch", Kind.TRIGGER, from = setOf(Where.MONSTER_ZONE), trigger = Trigger(On(Event.SPECIAL_SUMMONED), optional = false),
                        does = steps(Op.Restrict(Restriction(Ban.SPECIAL_SUMMON_FROM_EXTRA, except = Filter.Attribute(setOf(CardAttribute.DARK)), seat = Rel.YOU))),
                    ),
                ),
            ),
            // A Field Spell that forbids the other seat's Traps while you control an Example monster.
            CardScript(
                r.GROUNDS, name = "Example Grounds",
                effects = listOf(
                    Effect("e1", "Grounds", Kind.ACTIVATION, from = setOf(Where.HAND, Where.FIELD_ZONE), does = steps(Op.Lp(Rel.YOU, Num.Const(100)))),
                    Effect(
                        "e2", "Hold", Kind.CONTINUOUS, from = setOf(Where.FIELD_ZONE), condition = Cond.Controls(all(example, monster)),
                        leaves = listOf(Restriction(Ban.ACTIVATE, except = Filter.Not(Filter.Kind(CardType.TRAP)), seat = Rel.THEM)),
                    ),
                ),
            ),
            // Triggers on a draw, a discard, a destruction, a banishment and an Xyz material, each its own.
            CardScript(
                r.EMBER, name = "Example Ember",
                effects = listOf(
                    Effect("e1", "Rekindle", Kind.TRIGGER, from = setOf(Where.GY), trigger = Trigger(On(Event.DESTROYED, cause = Cause.EFFECT)), does = steps(Op.Lp(Rel.THEM, Num.Const(-300)))),
                    Effect("e2", "Drift", Kind.TRIGGER, from = setOf(Where.BANISHED), trigger = Trigger(On(Event.BANISHED)), opt = Opt.ByName(group = "ember"), does = steps(Op.Draw(1))),
                    Effect("e3", "Feed", Kind.TRIGGER, from = setOf(Where.GY), trigger = Trigger(On(Event.DETACHED)), opt = Opt.ByName(group = "ember"), does = steps(Op.Lp(Rel.YOU, Num.Const(50)))),
                    Effect("e4", "Toss", Kind.TRIGGER, from = setOf(Where.GY), trigger = Trigger(On(Event.DISCARDED), timing = Timing.WHEN), does = steps(Op.Lp(Rel.ANY, Num.Const(-10)))),
                ),
            ),
            // About other cards: a card added to the hand from the Deck, a monster leaving the field, an activation.
            CardScript(
                r.ECHO, name = "Example Echo",
                effects = listOf(
                    Effect(
                        "e1", "Draw", Kind.TRIGGER, from = setOf(Where.GY), opt = Opt.ByName(),
                        trigger = Trigger(On(Event.SENT_TO_GY), timing = Timing.WHEN, optional = true), does = steps(Op.Draw(1)),
                    ),
                    Effect(
                        "e2", "Hear", Kind.TRIGGER, from = setOf(Where.HAND), opt = Opt.ByName(group = Opt.CARD),
                        trigger = Trigger(On(Event.ADDED_TO_HAND, from = Where.DECK), self = false, about = Filter.Controller(Rel.THEM)),
                        does = steps(Op.Reveal(Pick(ref = Pick.SELF))),
                    ),
                    Effect(
                        "e3", "Mourn", Kind.TRIGGER, from = setOf(Where.GY), trigger = Trigger(On(Event.LEFT_FIELD), self = false, about = all(monster, Filter.Controller(Rel.YOU))),
                        opt = Opt.PerCopy, does = steps(Op.Lp(Rel.YOU, Num.Const(100))),
                    ),
                    Effect(
                        "e4", "Answer", Kind.TRIGGER, from = setOf(Where.GY), trigger = Trigger(On(Event.ACTIVATED), self = false, about = Filter.Kind(CardType.SPELL, "Normal")),
                        opt = Opt.ByName(), does = steps(Op.Shuffle(Rel.YOU, Area.DECK)),
                    ),
                ),
            ),
            // Flipped, and as a Link material: the summon's kind matters.
            CardScript(
                r.MANDATE, name = "Example Mandate",
                effects = listOf(
                    Effect("e1", "Mend", Kind.TRIGGER, from = setOf(Where.GY), trigger = Trigger(On(Event.SENT_TO_GY), optional = false), does = steps(Op.Lp(Rel.YOU, Num.Const(500)))),
                    Effect("e2", "Turn", Kind.TRIGGER, from = setOf(Where.MONSTER_ZONE), trigger = Trigger(On(Event.FLIPPED)), does = steps(Op.Destroy(Pick(from = listOf(them(Area.SPELLS)))))),
                    Effect("e3", "Bind", Kind.TRIGGER, from = setOf(Where.GY), trigger = Trigger(On(Event.MATERIAL, summon = listOf(ProcKind.LINK, ProcKind.XYZ))), does = steps(Op.Draw(1))),
                    Effect("e4", "Watch", Kind.TRIGGER, from = setOf(Where.GY, Where.MONSTER_ZONE), trigger = Trigger(On(Event.END_PHASE)), opt = Opt.ByName(), does = steps(Op.Lp(Rel.YOU, Num.Const(1)))),
                ),
            ),
            // A Quick Effect from the GY that answers a monster's activation, negating its effects for the Duel.
            CardScript(
                r.SCOUT, name = "Example Scout", alsoNamed = listOf("Plain", " Example Kin "),
                effects = listOf(
                    Effect(
                        "e1", "Search", Kind.TRIGGER, from = setOf(Where.MONSTER_ZONE),
                        trigger = Trigger(On(Event.SUMMONED, summon = listOf(ProcKind.NORMAL, ProcKind.SPECIAL)), optional = true), opt = Opt.ByName(),
                        does = steps(Op.Add(Pick(from = listOf(you(Area.DECK), you(Area.GY)), where = all(Filter.NameHas("example kin"), monster, Filter.Level(Span(1, 4)))))),
                    ),
                    Effect(
                        "e2", "Hush", Kind.QUICK, from = setOf(Where.GY, Where.BANISHED), opt = Opt.ByName(),
                        respond = Respond(Rel.THEM, about = monster), cost = steps(Op.Banish(Pick(ref = Pick.SELF))),
                        does = listOf(Step(Op.Negate(NegWhat.EFFECT, LinkRef.NEWEST, bind = "n")), Step(Op.NegateEffects(Pick(ref = "n"), until = Lock.UNTIL_DUEL), Join.AND_IF_YOU_DO)),
                    ),
                    Effect("e3", "Later", Kind.IGNITION, from = setOf(Where.MONSTER_ZONE), opt = Opt.Unknown(buildJsonObject { put("t", "every-other-turn") }), does = steps(Op.Draw(1))),
                    Effect("e4", "Newer", Kind.IGNITION, from = setOf(Where.MONSTER_ZONE), does = steps(Op.Unknown(buildJsonObject { put("t", "warp") }))),
                    Effect("e5", "Deep", Kind.IGNITION, from = setOf(Where.MONSTER_ZONE), does = deep(20)),
                ),
            ),
            // A Trap that is used the turn it is Set, and only on their monsters of the Level they declared.
            CardScript(
                r.SNARE, name = "Example Snare",
                effects = listOf(
                    Effect(
                        "e1", "Snare", Kind.ACTIVATION, from = setOf(Where.SPELL_ZONE), sameTurn = true, condition = Cond.AnyOf(listOf(Cond.Lp(Rel.THEM, Cmp.LE, Num.Const(8000)), Cond.Newest())),
                        targets = listOf(Pick(from = listOf(them(Area.MONSTERS)), where = Filter.Atk(Span(max = 2500)), bind = "t"), Pick(from = listOf(them(Area.MONSTERS)), upTo = true, n = 2)),
                        does = steps(Op.Banish(Pick(ref = Pick.TARGETS))),
                        leaves = listOf(Restriction(Ban.ACTIVATE)),
                    ),
                ),
            ),
            // A Tuner that changes Levels by a number read off the table.
            CardScript(
                r.TINKER, name = "Example Tinker",
                effects = listOf(
                    Effect(
                        "e1", "Tune", Kind.IGNITION, from = setOf(Where.MONSTER_ZONE), opt = Opt.PerCopy,
                        targets = listOf(Pick(from = listOf(Spot(Rel.ANY, Area.MONSTERS)), where = all(Filter.FaceUp, Filter.Level(Span(min = 1))), bind = "t")),
                        does = steps(Op.ChangeLevel(Pick(ref = "t"), by = Num.Count(listOf(you(Area.MONSTERS)), Filter.Race(setOf("machine", "WARRIOR"))))),
                    ),
                ),
            ),
        )
    }

    /** Steps nested [n] deep by `if`: past what the engine reads. */
    private fun deep(n: Int): List<Step> = if (n == 0) steps(Op.Draw(1)) else steps(Op.If(Cond.ChainEmpty, then = deep(n - 1)))

    // ---------------------------------------------------------------------------------------------------------
    // fx-codec
    // ---------------------------------------------------------------------------------------------------------

    /** What reading [text] came to; a number that is not whole as its text behind `#` (`ParityDuel.out`). */
    private fun readEl(text: String): JsonElement = ParityDuel.out(readRaw(text))

    private fun readRaw(text: String): JsonElement = when (val r = FxCodec.read(text)) {
        is FxRead.Script -> buildJsonObject {
            put("script", el(FxCodec.encode(r.script)))
            put("file", el(FxCodec.file(r.script)))
            put("hash", FxCodec.hash(r.script))
        }
        is FxRead.Newer -> buildJsonObject { put("newer", r.vocab); put("raw", r.raw) }
        // kotlinx's own words for a text that does not read are not held: only that it is bad, and the build's own words.
        is FxRead.Bad -> buildJsonObject { put("bad", if (r.why.startsWith("The script") || r.why.startsWith("A script")) r.why else "bad") }
    }

    private fun codecCase(name: String, text: String) = ParityCase(name, buildJsonObject { put("op", "read"); put("text", text) }, readEl(text))

    private fun codec(): ParityLane = ParityLane(
        "fx-codec",
        "FxCodec.read, encode, file, hash, short, textOf; LenientOp, LenientFilter, LenientCond, LenientProc, LenientOpt, LenientNum; FxTag and FxMemo read as a duel file reads them",
        buildList {
            // Every reference script and every variant, as the library writes it and as a tag names it.
            (FxRef.scripts + FxRef.bookWith().cards.map { FxRef.book.script(it)!! }).distinct().forEach { s ->
                add(codecCase("reference ${s.card}", FxCodec.file(s)))
            }
            variants.forEach { s -> add(codecCase("variant ${s.card}", FxCodec.encode(s))) }
            ParityStir.documents("scripts", FxRef.scripts.map { FxCodec.file(it) } + variants.map { FxCodec.encode(it) }).forEachIndexed { i, t -> add(codecCase("shaken $i", t)) }
            add(codecCase("a source and a text", FxCodec.file(FxRef.script(FxRef.SCOUT).copy(source = "abcdef012345", text = FxCodec.textOf("Printed words."), notes = "n", unsupported = listOf("x")))))
            // The script's own frame.
            add(codecCase("not JSON", "{\"card\":"))
            add(codecCase("an array", "[1,2]"))
            add(codecCase("a string", "\"script\""))
            // A long name, the text made from its length: only what reading it came to is held, and its hash.
            listOf(FxCodec.MAX_BYTES - 22, FxCodec.MAX_BYTES - 20, FxCodec.MAX_BYTES - 19, FxCodec.MAX_BYTES).forEach { n ->
                val text = "{\"card\":1,\"name\":\"" + "x".repeat(n) + "\"}"
                val r = FxCodec.read(text)
                add(ParityCase("a name of $n", buildJsonObject { put("op", "long"); put("n", n) }, if (r is FxRead.Script) buildJsonObject { put("hash", FxCodec.hash(r.script)) } else readEl(text)))
            }
            add(codecCase("no name", """{"card":1}"""))
            add(codecCase("the least", """{"card":7,"name":"N"}"""))
            add(codecCase("a newer vocabulary", """{"card":7,"vocab":2,"name":"N","effects":[{"id":"e1","kind":"WHATEVER"}]}"""))
            add(codecCase("a newer vocabulary, quoted", """{"vocab":"3","card":7}"""))
            add(codecCase("a vocabulary of words", """{"card":7,"vocab":"one","name":"N"}"""))
            add(codecCase("a vocabulary as an object", """{"card":7,"vocab":{"v":2},"name":"N"}"""))
            add(codecCase("a vocabulary of 1.0", """{"card":7,"vocab":1.0,"name":"N"}"""))
            add(codecCase("a vocabulary of 1e1", """{"card":7,"vocab":1e1,"name":"N"}"""))
            add(codecCase("a vocabulary of 0", """{"card":7,"vocab":0,"name":"N"}"""))
            add(codecCase("a vocabulary of null", """{"card":7,"vocab":null,"name":"N"}"""))
            add(codecCase("unknown keys", """{"card":7,"name":"N","colour":"red","effects":[{"id":"e1","kind":"IGNITION","shine":1}]}"""))
            add(codecCase("a key twice", """{"card":7,"name":"N","name":"M","effects":[{"id":"e1","kind":"IGNITION","id":"e2"}]}"""))
            add(codecCase("an effect of an unknown kind", """{"card":7,"name":"N","effects":[{"id":"e1","kind":"PASSIVE"}]}"""))
            add(codecCase("an effect with no id", """{"card":7,"name":"N","effects":[{"kind":"IGNITION"}]}"""))
            add(codecCase("defaults written out", """{"card":7,"vocab":1,"name":"N","text":"","alsoNamed":[],"effects":[{"id":"e1","label":"","kind":"QUICK","from":[],"cost":[],"targets":[],"does":[{"op":{"t":"draw","n":1,"rel":"YOU"},"link":"AND"}],"leaves":[],"sameTurn":false}],"unsupported":[],"notes":"","source":""}"""))
            add(codecCase("explicit nulls", """{"card":7,"name":"N","summon":null,"effects":[{"id":"e1","kind":"TRIGGER","trigger":null,"respond":null,"opt":null,"condition":null}]}"""))
            // A word kept as it came that no writer writes: such a script could be neither kept nor hashed.
            listOf("1e400", "-1e400", "NaN").forEach { n -> add(codecCase("a number out of range, $n", """{"card":7,"name":"N","effects":[{"id":"e1","kind":"IGNITION","does":[{"op":{"t":"later","n":$n}}]}]}""")) }
            // Words of a newer build that are no object, one in each family's place; and an object that looks like one kept.
            for (odd in listOf("\"later\"", "7", "1.5", "true", "null", "[1,{\"a\":2}]", """{"raw":"later"}""", """{"raw":{"t":"later"}}""", """{"raw":1,"t":"later"}""", """{"raw":[]}""")) {
                add(codecCase("a filter that is $odd", """{"card":7,"name":"N","effects":[{"id":"e1","kind":"IGNITION","does":[{"op":{"t":"send","pick":{"where":$odd}}}]}]}"""))
                add(codecCase("a condition that is $odd", """{"card":7,"name":"N","effects":[{"id":"e1","kind":"IGNITION","condition":$odd}]}"""))
                add(codecCase("a number that is $odd", """{"card":7,"name":"N","effects":[{"id":"e1","kind":"IGNITION","cost":[{"op":{"t":"pay","n":$odd}}]}]}"""))
                add(codecCase("a step that is $odd", """{"card":7,"name":"N","effects":[{"id":"e1","kind":"IGNITION","does":[{"op":$odd}]}]}"""))
                add(codecCase("a procedure and a limit that are $odd", """{"card":7,"name":"N","summon":{"procs":[$odd]},"effects":[{"id":"e1","kind":"IGNITION","opt":$odd}]}"""))
            }
            add(codecCase("a null for a default", """{"card":7,"name":"N","text":null}"""))
            // Every word of the vocabulary's enums, as the codec writes them: one no script above happens to hold too.
            add(ParityCase("every word", buildJsonObject { put("op", "words") }, buildJsonObject {
                fun <E> words(name: String, s: KSerializer<E>, all: List<E>) = put(name, el(FxCodec.json.encodeToString(ListSerializer(s), all)))
                words("Kind", Kind.serializer(), Kind.entries)
                words("Where", Where.serializer(), Where.entries)
                words("Rel", Rel.serializer(), Rel.entries)
                words("Timing", Timing.serializer(), Timing.entries)
                words("Event", Event.serializer(), Event.entries)
                words("Cause", Cause.serializer(), Cause.entries)
                words("ProcKind", ProcKind.serializer(), ProcKind.entries)
                words("Includes", Includes.serializer(), Includes.entries)
                words("Area", Area.serializer(), Area.entries)
                words("CardType", CardType.serializer(), CardType.entries)
                words("CardFrame", CardFrame.serializer(), CardFrame.entries)
                words("Stat", Stat.serializer(), Stat.entries)
                words("Join", Join.serializer(), Join.entries)
                words("Dest", Dest.serializer(), Dest.entries)
                words("Pos", Pos.serializer(), Pos.entries)
                words("LevelRule", LevelRule.serializer(), LevelRule.entries)
                words("NegWhat", NegWhat.serializer(), NegWhat.entries)
                words("LinkRef", LinkRef.serializer(), LinkRef.entries)
                words("DeclareKind", DeclareKind.serializer(), DeclareKind.entries)
                words("Ban", Ban.serializer(), Ban.entries)
                words("Cmp", Cmp.serializer(), Cmp.entries)
                words("Attribute", CardAttribute.serializer(), CardAttribute.entries)
            }))
            add(codecCase("a null step join", """{"card":7,"name":"N","effects":[{"id":"e1","kind":"IGNITION","does":[{"op":{"t":"draw"},"link":null}]}]}"""))
            add(codecCase("places twice", """{"card":7,"name":"N","effects":[{"id":"e1","kind":"IGNITION","from":["GY","HAND","GY"]}]}"""))
            add(codecCase("a place unknown", """{"card":7,"name":"N","effects":[{"id":"e1","kind":"IGNITION","from":["SKY"]}]}"""))
            add(codecCase("a step with no op", """{"card":7,"name":"N","effects":[{"id":"e1","kind":"IGNITION","does":[{"link":"THEN"}]}]}"""))
            // Each family's words: the known, the unknown kept, a part unreadable kept whole, a word that is no object.
            fun eff(field: String, value: String) = """{"card":7,"name":"N","effects":[{"id":"e1","kind":"IGNITION",$field:$value}]}"""
            fun does(op: String) = eff("\"does\"", "[{\"op\":$op}]")
            listOf(
                """{"t":"move","pick":{"from":[{"area":"GY"}]},"to":"SPELL_ZONE","faceDown":true}""",
                """{"t":"move","to":"HAND"}""",
                """{"pick":{"ref":"self"},"t":"send"}""",
                """{"t":"send","pick":{"ref":"self"},"t":"add"}""",
                """{"t":"warp","speed":9}""",
                """{"t":"?","raw":{"t":"warp"}}""",
                """{"t":"?"}""",
                """{"t":"?","raw":5}""",
                """{"t":"?","raw":null}""",
                """{"t":7}""",
                """{"op":"draw"}""",
                """"draw"""",
                """[{"t":"draw"}]""",
                "5",
                "null",
                """{"t":"draw","n":"2","rel":"THEM"}""",
                """{"t":"draw","n":2.0}""",
                """{"t":"draw","rel":"NOBODY"}""",
                """{"t":"lp","rel":"YOU","delta":-500}""",
                """{"t":"lp","rel":"YOU","delta":"-500"}""",
                """{"t":"lp","rel":"YOU","delta":2e2}""",
                """{"t":"lp","rel":"YOU","delta":2.5}""",
                """{"t":"lp","rel":"YOU","delta":9999999999}""",
                """{"t":"lp","rel":"YOU","delta":true}""",
                """{"t":"lp","rel":"YOU","delta":null}""",
                """{"t":"lp","rel":"YOU","delta":{"t":"const","n":3}}""",
                """{"t":"lp","rel":"YOU","delta":{"t":"of","stat":"ATK"}}""",
                """{"t":"lp","rel":"YOU","delta":{"t":"count","from":[{"rel":"ANY","area":"GY"}],"where":{"t":"face-up"}}}""",
                """{"t":"lp","rel":"YOU","delta":{"t":"count"}}""",
                """{"t":"lp","rel":"YOU","delta":{"t":"twice","of":3}}""",
                """{"t":"lp","rel":"YOU","delta":[1]}""",
                """{"t":"level","pick":{"ref":"t"},"to":null,"by":-1,"until":"duel"}""",
                """{"t":"pay","n":{"t":"?","raw":{"t":"half"}}}""",
                """{"t":"choose","options":[[{"op":{"t":"draw"}}],[],[{"op":{"t":"warp"}}]],"labels":["A"],"who":"THEM"}""",
                """{"t":"if","cond":{"t":"chain-empty"},"then":[{"op":{"t":"draw"},"link":"THEN"}]}""",
                """{"t":"if","cond":{"t":"moon"},"otherwise":[{"op":{"t":"draw"}}]}""",
                """{"t":"if","cond":"full"}""",
                """{"t":"restrict","restriction":{"ban":"ACTIVATE","except":{"t":"name","card":5},"seat":"ANY","until":"duel"}}""",
                """{"t":"restrict","restriction":{"ban":"FLY"}}""",
                """{"t":"declare","kind":"NAME","among":{"t":"name-has","word":" Ex "}}""",
                """{"t":"declare","kind":"COLOUR"}""",
                """{"t":"token","name":"T","attribute":"WATER","race":"Fish","level":3,"atk":1,"def":2,"n":3,"pos":"SET","rel":"THEM"}""",
                """{"t":"token","name":"T","attribute":"SHADOW"}""",
                """{"t":"negate","what":"EFFECT","link":"NEWEST","bind":"n"}""",
                """{"t":"negate-effects","pick":{"ref":"t"},"until":"turn"}""",
                """{"t":"fusion","fusion":{"t":"frame","frame":"FUSION"},"materialsFrom":[{"area":"GY"}]}""",
                """{"t":"fusion","fusion":{"t":"frame","frame":"FUSION"}}""",
                """{"t":"ritual","ritual":{"t":"any"},"tributesFrom":[{"rel":"YOU","area":"HAND"},{"rel":"YOU","area":"MONSTERS"}],"levels":"EQUAL","from":[{"area":"GY"}]}""",
                """{"t":"synchro"}""", """{"t":"xyz","f":{"t":"rank","span":{"min":4}}}""", """{"t":"link","f":{"t":"warp"}}""",
                """{"t":"attach","pick":{"top":true,"n":2,"from":[{"area":"DECK"}]},"to":"x"}""",
                """{"t":"detach","n":2,"from":"x"}""",
                """{"t":"counter","pick":{"ref":"self"},"kind":"c","delta":-1}""",
                """{"t":"normal-again","filter":{"t":"level","span":{"max":4}}}""",
                """{"t":"shuffle","rel":"ANY","pile":"EXTRA"}""",
                """{"t":"reveal","pick":{"from":[{"rel":"THEM","area":"HAND"}],"all":true,"faceDown":true,"who":"THEM"}}""",
                """{"t":"special","pick":{"from":[{"area":"GY"}],"n":70,"upTo":true},"pos":"SET"}""",
                """{"t":"return","pick":{"ref":"t"},"to":"DECK_SHUFFLED"}""",
                """{"t":"banish","pick":{"ref":"t"},"faceDown":true}""",
                """{"t":"add","pick":{"from":[{"area":"DECK"}],"where":{"t":"all","all":[{"t":"name-has","word":"Example"},{"t":"kind","type":"MONSTER"},{"t":"level","span":{"min":1,"max":4}}]}}}""",
            ).forEachIndexed { i, op -> add(codecCase("op $i", does(op))) }
            listOf(
                """{"t":"any"}""", """{"t":"self"}""", """{"t":"not-self"}""", """{"t":"name","card":900000001}""", """{"t":"name"}""",
                """{"t":"name-has","word":"Ex"}""", """{"t":"kind","type":"SPELL","sub":"Quick-Play"}""", """{"t":"kind","type":"SPELL","sub":null}""",
                """{"t":"kind","type":"CARD"}""", """{"t":"frame","frame":"TUNER"}""", """{"t":"attribute","any":["DARK","LIGHT","DARK"]}""",
                """{"t":"attribute","any":["SHADOW"]}""", """{"t":"race","any":["Dragon","Wyrm"]}""", """{"t":"level","span":{}}""",
                """{"t":"rank","span":{"min":3}}""", """{"t":"link","span":{"max":2}}""", """{"t":"atk","span":{"min":"1000","max":2e3}}""",
                """{"t":"def","span":{"min":null}}""", """{"t":"face-up"}""", """{"t":"face-down","extra":1}""", """{"t":"controller","rel":"THEM"}""",
                """{"t":"controller"}""", """{"t":"same","stat":"NAME","ref":"t"}""", """{"t":"lowest","stat":"ATK"}""", """{"t":"highest","stat":"RACE"}""",
                """{"t":"all","all":[{"t":"any"},{"t":"glow"},5]}""", """{"t":"any-of","any":[]}""", """{"t":"not","not":{"t":"glow"}}""",
                """{"t":"not"}""", """{"t":"declared","ref":"a"}""", """{"t":"glow"}""", """{"t":"?","raw":{"t":"glow","x":[1]}}""",
                """{"t":"?","raw":{}}""", """{"t":"?","raw":"glow"}""", """"face-up"""", "3", """{"raw":{"t":"any"}}""", """{"kind":"x","t":"self"}""",
            ).forEachIndexed { i, f -> add(codecCase("filter $i", eff("\"targets\"", "[{\"where\":$f}]"))) }
            listOf(
                """{"t":"controls","where":{"t":"face-up"},"n":2,"seat":"ANY"}""", """{"t":"controls"}""", """{"t":"no-monsters","seat":"THEM"}""",
                """{"t":"count","from":[{"area":"HAND"}],"cmp":"NE","n":0}""", """{"t":"count","cmp":"GE"}""", """{"t":"phase","any":["MAIN1","END"]}""",
                """{"t":"phase","any":["MAIN3"]}""", """{"t":"turn","whose":"THEM"}""", """{"t":"chain-empty"}""",
                """{"t":"newest","seat":"THEM","about":{"t":"kind","type":"TRAP"},"includes":["SEARCH","DRAW"]}""", """{"t":"newest","includes":["FLY"]}""",
                """{"t":"this-turn","event":"SUMMONED"}""", """{"t":"lp","n":4000}""", """{"t":"lp","seat":"THEM","cmp":"LT"}""",
                """{"t":"compare","left":{"t":"of","stat":"LEVEL"},"cmp":"EQ","right":4}""", """{"t":"all","all":[{"t":"chain-empty"},{"t":"moon"}]}""",
                """{"t":"any-of","any":[]}""", """{"t":"not","not":{"t":"chain-empty"}}""", """{"t":"moon","phase":"full"}""",
                """{"t":"?","raw":{"t":"moon"}}""", """"chain-empty"""", """{"cmp":"GE"}""",
            ).forEachIndexed { i, c -> add(codecCase("cond $i", eff("\"condition\"", c))) }
            listOf(
                """{"t":"name"}""", """{"t":"name","times":2,"group":"card","activate":true}""", """{"t":"copy"}""", """{"t":"duel"}""",
                """{"t":"every-other-turn"}""", """{"t":"?","raw":{"t":"x"}}""", """"copy"""", """{"t":"name","times":"x"}""",
            ).forEachIndexed { i, o -> add(codecCase("opt $i", eff("\"opt\"", o))) }
            fun summon(rule: String) = """{"card":7,"name":"N","summon":$rule}"""
            listOf(
                """{"procs":[{"t":"fusion","materials":[{"n":1,"where":{"t":"name","card":5}},{"n":2,"upTo":true},{"more":true}]}]}""",
                """{"procs":[{"t":"synchro","tuner":{},"others":{"more":true,"where":{"t":"not","not":{"t":"frame","frame":"TUNER"}}}}]}""",
                """{"procs":[{"t":"synchro","tuner":{}}]}""",
                """{"procs":[{"t":"xyz","n":3,"each":{"t":"attribute","any":["DARK"]},"max":5}]}""",
                """{"procs":[{"t":"link","min":1,"max":3,"also":{"t":"name-has","word":"Ex"}}]}""",
                """{"procs":[{"t":"ritual"}]}""",
                """{"procs":[{"t":"inherent","from":"GY","condition":{"t":"turn","whose":"YOU"},"cost":[{"op":{"t":"pay","n":500}}],"opt":{"t":"copy"},"pos":"DEFENSE"}]}""",
                """{"procs":[{"t":"inherent","from":"SKY"}]}""",
                """{"procs":[{"t":"pendulum","scale":4}]}""",
                """{"procs":[{"t":"?","raw":{"t":"pendulum"}}]}""",
                """{"normal":false,"mustFirstBe":"RITUAL","oncePerTurn":true,"tributes":3}""",
                """{"mustFirstBe":"WARP"}""",
            ).forEachIndexed { i, s -> add(codecCase("summon $i", summon(s))) }
            fun trig(t: String) = eff("\"trigger\"", t)
            listOf(
                """{"on":{"event":"DESTROYED","from":"MONSTER_ZONE","cause":"BATTLE","summon":["LINK"]},"self":false,"about":{"t":"face-up"},"timing":"WHEN","optional":false}""",
                """{"on":{"event":"SUMMONED"}}""", """{"on":{"event":"TELEPORTED"}}""", """{}""",
            ).forEachIndexed { i, t -> add(codecCase("trigger $i", trig(t))) }
            listOf(
                """{"seat":"THEM","about":{"t":"glow"},"includes":["SEARCH","NEGATE"]}""", """{}""", """{"includes":["TELEPORT"]}""",
            ).forEachIndexed { i, rsp -> add(codecCase("respond $i", eff("\"respond\"", rsp))) }
            listOf(
                """[{"ban":"SPECIAL_SUMMON_FROM_EXTRA","except":{"t":"frame","frame":"SYNCHRO"}}]""", """[{"ban":"NORMAL_SUMMON","except":"x","seat":"THEM","until":"duel"}]""",
                """[{"except":{"t":"any"}}]""",
            ).forEachIndexed { i, l -> add(codecCase("leaves $i", eff("\"leaves\"", l))) }
            // A pick's every word.
            listOf(
                """{"n":2,"upTo":true,"from":[{"rel":"ANY","area":"MATERIALS"}],"where":{"t":"face-up"},"who":"THEM","ref":"x","bind":"y","top":true,"all":true,"faceDown":true}""",
                """{"from":[{"area":"BENCH"}]}""", """{"n":"two"}""", """{}""", """{"from":[{}]}""",
            ).forEachIndexed { i, p -> add(codecCase("pick $i", eff("\"targets\"", "[$p]"))) }
            // Hashes of printed text and of sources.
            listOf("", "Printed words.", "  Printed words.\r\nTwo lines.  ", "\u00e9t\u00e9", "\u0000", "Line\r\nLine\rLine\n").forEach { t ->
                add(ParityCase("short and textOf ${t.length}", buildJsonObject { put("op", "hashes"); put("text", t) }, buildJsonObject { put("short", FxCodec.short(t)); put("textOf", FxCodec.textOf(t)) }))
            }
            // A tag and its memo as a duel file reads them: the filters read as the vocabulary reads them.
            listOf(
                """{"uid":3,"effect":"e1","part":"resolve","memo":{"grant":{"t":"level","span":{"max":4},"x":1}}}""",
                """{"uid":3,"effect":"e1","part":"resolve","memo":{"grant":{"t":"warp"}}}""",
                """{"uid":3,"effect":"e1","part":"resolve","memo":{"grant":"warp"}}""",
                """{"uid":3,"effect":"e1","part":"resolve","memo":{"grant":{"t":"?","raw":{"t":"warp"}}}}""",
                """{"uid":3,"effect":"e1","part":"resolve","memo":{"grant":{"t":"?","raw":7}}}""",
                """{"uid":3,"effect":"e1","part":"resolve","memo":{"grant":{"t":"?","raw":null}}}""",
                """{"uid":3,"effect":"e1","part":"resolve","memo":{"grant":{"t":"all","all":[{"t":"face-up"},{"t":"warp"}]}}}""",
                """{"uid":3,"effect":"e1","part":"resolve","memo":{"restriction":{"ban":"ACTIVATE","except":{"t":"name","card":"5"}}}}""",
                """{"uid":3,"effect":"e1","part":"resolve","memo":{"restriction":{"ban":"ACTIVATE","except":{"card":5,"t":"name","card":6}}}}""",
                """{"uid":3,"effect":"e1","part":"resolve","memo":{"restriction":{"ban":"ACTIVATE","except":{"t":"kind","type":"WHAT"}}}}""",
                """{"uid":3,"effect":"e1","part":"resolve","memo":{"restriction":{"ban":"ACTIVATE","except":{"t":"face-up","t":"face-down"}}}}""",
            ).forEachIndexed { i, t ->
                val read = runCatching { dj.decodeFromString(FxTag.serializer(), t) }.getOrNull()
                add(ParityCase("tag $i", buildJsonObject { put("op", "tag"); put("text", t) }, read?.let { ParityDuel.out(tagEl(it)) } ?: JsonNull))
            }
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // fx-book: the book of scripts, and the walks of the vocabulary
    // ---------------------------------------------------------------------------------------------------------

    private fun walkEl(e: Effect): JsonElement = buildJsonObject {
        put("steps", JsonArray(FxWalk.steps(e).map { s -> buildJsonObject { put("op", el(FxCodec.json.encodeToString(com.kaiharimoto.mastertool.core.duel.effects.LenientOp, s.op))); put("link", s.link.name) } }))
        put("depthCost", FxWalk.depth(e.cost)); put("depthDoes", FxWalk.depth(e.does)); put("depthCapped", FxWalk.depth(e.does, 3))
        put("tooDeep", FxWalk.tooDeep(e)); put("unread", FxWalk.unread(e)); put("includes", strs(FxWalk.includes(e).sortedBy { it.ordinal }.map { it.name }))
        put("firstPart", FxWalk.steps(FxSteps.firstPart(e.does)).size)
        put("andRuns", ints(e.does.indices.map { FxSteps.andRun(e.does, it) }))
    }

    private fun bookEl(b: ScriptBook, codes: List<Int>): JsonElement = buildJsonObject {
        put("size", b.size); put("verifiedOnly", b.verifiedOnly); put("trustedOnly", b.trustedOnly)
        put("cards", ints(b.cards))
        put("triggers", ints(b.triggers.sorted()))
        put("awaited", strs(Event.entries.filter { b.watchesEvent(it) }.map { it.name }))
        put("codes", buildJsonArray {
            codes.forEach { code ->
                val s = b.script(code)
                add(buildJsonObject {
                    put("code", code); put("canonical", b.canonical(code)); put("has", b.has(code)); put("hash", b.hash(code))
                    put("name", optS(s?.name)); put("effects", strs(s?.effects.orEmpty().map { it.id }))
                    put("unread", strs(s?.effects.orEmpty().filter { b.unread(code, it.id) }.map { it.id }))
                    put("unreadProcs", ints(s?.summon?.procs.orEmpty().indices.filter { b.unreadProc(code, it) }))
                    put("procs", s?.summon?.procs?.size ?: 0)
                    put("watches", b.watchesCode(code))
                    put("e1", optS(b.effect(code, "e1")?.label))
                })
            }
        })
    }

    private fun ScriptBook.watchesEvent(e: Event): Boolean = e in awaited
    private fun ScriptBook.watchesCode(code: Int): Boolean = watches(code)

    private fun book(): ParityLane = ParityLane(
        "fx-book",
        "ScriptBook.all, verified, trusted, canonical, script, has, effect, cards, unread, unreadProc, triggers, watches, awaited, hash, size; FxWalk.steps, depth, tooDeep, unread, includes; FxSteps.firstPart, andRun; FxVocab",
        buildList {
            val codes = FxRef.cards.flatMap { c -> c.passcodes.map { it.value } } + listOf(1, 0, -5, 900_000_999)
            fun bookCase(name: String, op: String, scripts: List<CardScript>, extra: JsonObject.() -> JsonObject = { this }, b: () -> ScriptBook) = add(
                ParityCase(name, buildJsonObject { put("op", op); put("scripts", strs(scripts.map { FxCodec.encode(it) })); }.extra(), bookEl(b(), codes)),
            )
            val all = FxRef.scripts + FxRef.bookWith().cards.map { FxRef.book.script(it)!! }.filter { it !in FxRef.scripts }
            bookCase("the reference book", "all", all) { ScriptBook.all(all, FxRef.facts::canonical) }
            bookCase("the variants", "all", all.filter { o -> variants.none { it.card == o.card } } + variants) { FxRef.bookWith(*variants.toTypedArray()) }
            bookCase("no canonical", "plain", all) { ScriptBook.all(all) }
            val twice = listOf(FxRef.script(FxRef.LAMP), FxRef.script(FxRef.LAMP).copy(name = "Second"), FxRef.script(FxRef.SCOUT).copy(card = FxRef.SCOUT_ALT, name = "Alt first"), FxRef.script(FxRef.SCOUT))
            bookCase("two scripts for one card", "all", twice) { ScriptBook.all(twice, FxRef.facts::canonical) }
            val newer = listOf(FxRef.script(FxRef.LAMP).copy(vocab = 2), FxRef.script(FxRef.LAMP).copy(name = "Kept"))
            bookCase("a newer vocabulary is never in it", "all", newer) { ScriptBook.all(newer, FxRef.facts::canonical) }
            bookCase("trusted", "trusted", all) { ScriptBook.trusted(all, FxRef.facts::canonical) }
            listOf(
                mapOf(FxRef.SCOUT_ALT to setOf("e2"), FxRef.LAMP to setOf(FxTag.PROC), FxRef.LORD to setOf("e1", FxTag.PROC, "e9"), FxRef.EDICT to emptySet()),
                mapOf(FxRef.WARDEN to setOf("e1"), FxRef.CHIMERA to emptySet(), FxRef.ECHO to setOf("e1")),
                emptyMap(),
            ).forEachIndexed { i, v ->
                val scripts = if (i == 1) all.filter { o -> variants.none { it.card == o.card } } + variants else all
                bookCase("verified $i", "verified", scripts, { JsonObject(this + ("verified" to buildJsonObject { v.forEach { (k, ids) -> put(k.toString(), strs(ids.sorted())) } })) }) {
                    ScriptBook.verified(scripts, v, FxRef.facts::canonical)
                }
            }
            add(ParityCase("empty", buildJsonObject { put("op", "empty") }, bookEl(ScriptBook.EMPTY, codes)))
            // FxRef as the port has it: every script as the library writes it and hashed, every card's facts.
            add(ParityCase("the reference cards and scripts", buildJsonObject { put("op", "reference") }, buildJsonObject {
                put("scripts", JsonArray(FxRef.book.cards.map { FxRef.book.script(it)!! }.map { buildJsonArray { add(FxCodec.file(it)); add(FxCodec.hash(it)) } }))
                put("cards", JsonArray(FxRef.cards.map { cardEl(FxRef.facts[it.id.value]) }))
                put("book", bookEl(FxRef.book, codes))
                put("script", JsonArray(FxRef.cards.map { c -> runCatching { FxRef.script(c.id.value) }.getOrNull()?.let { JsonPrimitive(FxCodec.hash(it)) } ?: JsonNull }))
                val full = FxRef.full(3).second
                put("uids", JsonArray(FxRef.cards.map { c -> buildJsonArray { add(ints(FxRef.uids(full, c.id.value, 0))); add(ints(FxRef.uids(full, c.id.value, 1))) } }))
            }))
            // A table laid out with no log behind it.
            val you = FxRef.Side(
                hand = listOf(FxRef.SCOUT, FxRef.ECHO), field = listOf(slot(FxRef.PAWN, 1), set(FxRef.SNARE, 2), slot(FxRef.TINKER, 3, CardPosition.FACE_DOWN_DEF)),
                gy = listOf(FxRef.ECHO), banished = listOf(FxRef.LAMP), deck = listOf(FxRef.PAWN, FxRef.SCOUT), extra = listOf(FxRef.REGENT),
            )
            val them = FxRef.Side(hand = listOf(FxRef.WARD), field = listOf(slot(FxRef.EMBER, 0)), deck = theirDeck)
            val laidT = FxRef.table(you, them, turn = 3, active = 0, phase = DuelPhase.MAIN2)
            add(ParityCase("a table with no log", buildJsonObject {
                put("op", "table")
                put("laid", buildJsonObject { put("you", sideEl(you)); put("them", sideEl(them)); put("turn", 3); put("active", 0); put("phase", DuelPhase.MAIN2.name) })
            }, buildJsonObject {
                put("state", ParityDuel.out(ParityDuel.stateJson(laidT.state)))
                put("fx", fxEl(laidT.fx))
                put("seed", laidT.seed)
            }))
            // Each effect's walk, the reference's and the variants'.
            (all + variants).forEach { s ->
                s.effects.forEach { e ->
                    add(ParityCase("walk ${s.card} ${e.id}${if (s in variants) " variant" else ""}", buildJsonObject { put("op", "walk"); put("script", FxCodec.encode(s)); put("effect", e.id) }, walkEl(e)))
                }
                s.summon?.procs?.forEachIndexed { i, p ->
                    add(ParityCase("proc ${s.card} $i${if (s in variants) " variant" else ""}", buildJsonObject { put("op", "proc"); put("script", FxCodec.encode(s)); put("proc", i) }, buildJsonObject { put("unread", FxWalk.unread(p)) }))
                }
            }
            // Nested past what a walk reads, filters and conditions too.
            fun deepFilter(n: Int): Filter = if (n == 0) Filter.Any else Filter.Not(deepFilter(n - 1))
            fun deepCond(n: Int): Cond = if (n == 0) Cond.ChainEmpty else Cond.All(listOf(deepCond(n - 1)))
            fun deepChoice(n: Int): List<Step> = if (n == 0) steps(Op.Draw()) else steps(Op.Choose(listOf(deepChoice(n - 1))))
            val nests = listOf(
                Effect("d1", kind = Kind.IGNITION, does = deep(15)), Effect("d2", kind = Kind.IGNITION, does = deep(16)),
                Effect("d3", kind = Kind.IGNITION, does = deepChoice(16)), Effect("d4", kind = Kind.IGNITION, cost = deep(17)),
                Effect("d5", kind = Kind.IGNITION, targets = listOf(Pick(where = deepFilter(32)))), Effect("d6", kind = Kind.IGNITION, targets = listOf(Pick(where = deepFilter(34)))),
                Effect("d7", kind = Kind.IGNITION, condition = deepCond(32)), Effect("d8", kind = Kind.IGNITION, condition = deepCond(34)),
                Effect("d9", kind = Kind.IGNITION, condition = Cond.Controls(deepFilter(33))), Effect("d10", kind = Kind.IGNITION, condition = Cond.Count(emptyList(), n = Num.Count(emptyList(), deepFilter(32)))),
                Effect("d11", kind = Kind.TRIGGER, trigger = Trigger(On(Event.DRAWN), about = deepFilter(33))), Effect("d12", kind = Kind.QUICK, respond = Respond(about = deepFilter(33))),
                Effect("d13", kind = Kind.IGNITION, leaves = listOf(Restriction(Ban.ACTIVATE, except = deepFilter(33)))),
                Effect("d14", kind = Kind.IGNITION, condition = Cond.Newest(about = deepFilter(33))),
                Effect("d15", kind = Kind.IGNITION, does = steps(Op.If(deepCond(33)))),
                Effect("d16", kind = Kind.IGNITION, does = steps(Op.ChangeLevel(Pick(), to = Num.Unknown()))),
                Effect("d17", kind = Kind.IGNITION, does = steps(Op.Restrict(Restriction(Ban.ACTIVATE, except = Filter.Unknown())))),
                Effect("d18", kind = Kind.IGNITION, does = steps(Op.Lp(Rel.YOU, Num.Count(emptyList(), Filter.Unknown())))),
                Effect("d19", kind = Kind.IGNITION, condition = Cond.Compare(Num.Const(1), Cmp.EQ, Num.Unknown())),
                Effect("d20", kind = Kind.IGNITION, does = listOf(Step(Op.Choose(listOf(steps(Op.Draw()), steps(Op.Unknown()))), Join.THEN))),
                Effect("d21", kind = Kind.IGNITION, does = listOf(Step(Op.Draw()), Step(Op.Lp(Rel.YOU, Num.Const(1))), Step(Op.Draw(), Join.THEN), Step(Op.Draw(), Join.AND), Step(Op.Draw(), Join.WITH), Step(Op.Draw(), Join.AND))),
                Effect("d22", kind = Kind.IGNITION, does = steps(Op.FusionSummon(Filter.Unknown()))),
                Effect("d23", kind = Kind.IGNITION, does = steps(Op.Declare(DeclareKind.NAME, among = Filter.Unknown()))),
                Effect("d24", kind = Kind.IGNITION, does = steps(Op.NormalSummonAgain(deepFilter(33)))),
                Effect("d25", kind = Kind.IGNITION, opt = Opt.Unknown()),
            )
            val nested = CardScript(
                900_000_090, name = "Nested",
                summon = SummonRule(procs = listOf(Proc.Inherent(cost = deep(17)), Proc.Inherent(condition = deepCond(33)), Proc.Link(each = deepFilter(33)), Proc.Xyz(each = Filter.Unknown()), Proc.Synchro(Mat(), Mat(where = Filter.Unknown())), Proc.Fusion(listOf(Mat(where = Filter.Unknown()))), Proc.Inherent(opt = Opt.Unknown()), Proc.Unknown())),
                effects = nests,
            )
            nests.forEach { e -> add(ParityCase("nested ${e.id}", buildJsonObject { put("op", "walk"); put("script", FxCodec.encode(nested.copy(summon = null, effects = listOf(e)))); put("effect", e.id) }, walkEl(e))) }
            nested.summon!!.procs.forEachIndexed { i, p ->
                add(ParityCase("nested proc $i", buildJsonObject { put("op", "proc"); put("script", FxCodec.encode(nested.copy(summon = SummonRule(procs = listOf(p)), effects = emptyList()))); put("proc", 0) }, buildJsonObject { put("unread", FxWalk.unread(p)) }))
            }
            bookCase("nested in a book", "plain", listOf(nested)) { ScriptBook.all(listOf(nested)) }
            listOf(899_999_999, 900_000_000, 900_000_001, 900_000_999, 901_000_000, 0, -1).forEach { c ->
                add(ParityCase("reserved $c", buildJsonObject { put("op", "reserved"); put("code", c) }, buildJsonObject { put("reserved", FxVocab.reserved(c)); put("version", FxVocab.VERSION); put("engine", FxVocab.ENGINE) }))
            }
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // fx-facts
    // ---------------------------------------------------------------------------------------------------------

    private fun derived(c: FxCard): JsonObject = buildJsonObject {
        put("card", cardEl(c)); put("monster", c.monster); put("tuner", c.tuner); put("pendulum", c.pendulum); put("extraDeck", c.extraDeck)
        put("normal", c.normal); put("frameProc", optS(c.frameProc?.name))
        put("subs", strs(listOf("Normal", "quick-play", "Field", "COUNTER", "Ritual", "").filter { c.isSpellSub(it) }))
    }

    fun cardInput(card: Card): JsonObject = buildJsonObject {
        put("id", card.id.value); put("name", card.name); put("type", card.type); put("frameType", card.frameType); put("race", optS(card.race))
        put("attribute", card.attribute.name); put("atk", opt(card.atk)); put("def", opt(card.def)); put("level", opt(card.level))
        put("linkValue", opt(card.linkValue)); put("linkMarkers", strs(card.linkMarkers)); put("pendulumScale", opt(card.pendulumScale))
        put("alternateIds", ints(card.alternateIds.map { it.value }))
    }

    private fun infoInput(i: DuelCardInfo): JsonObject = buildJsonObject {
        put("name", i.name); put("kind", i.kind.name); put("pendulum", i.pendulum); put("link", i.link); put("sub", optS(i.sub)); put("atk", opt(i.atk)); put("def", opt(i.def))
        put("level", opt(i.level)); put("xyz", i.xyz); put("linkRating", opt(i.linkRating)); put("attribute", optS(i.attribute)); put("race", optS(i.race))
        put("typeLine", optS(i.typeLine)); put("scale", opt(i.scale))
    }

    private fun infoEl(i: DuelCardInfo?): JsonElement = if (i == null) JsonNull else JsonObject(infoInput(i) + ("leavesOnResolve" to JsonPrimitive(i.leavesOnResolve)))

    private fun facts(): ParityLane = ParityLane(
        "fx-facts",
        "FxFacts.of(Card), of(code, DuelCardInfo), token, of(CardInst), over, catalog, canonical, get; FxCard's properties; LinkArrow.parse; FxFacts.catalog() into DuelCardInfo, leavesOnResolve",
        buildList {
            fun card(id: Int, name: String, type: String, frame: String, race: String? = null, attr: CardAttribute = CardAttribute.UNKNOWN, atk: Int? = null, def: Int? = null, level: Int? = null, link: Int? = null, arrows: List<String> = emptyList(), scale: Int? = null, alts: List<Int> = emptyList()) =
                Card(CardId(id), name, type, frame, race = race, attribute = attr, atk = atk, def = def, level = level, linkValue = link, linkMarkers = arrows, pendulumScale = scale, alternateIds = alts.map(::CardId))
            val made = FxRef.cards + listOf(
                card(900_000_060, "Made Fusion Pendulum", "Pendulum Effect Fusion Monster", "fusion_pendulum", "Dragon", CardAttribute.DARK, 2500, 2000, 8, scale = 1),
                card(900_000_061, "Made Synchro Tuner", "Synchro Tuner Monster", "synchro", "Machine", CardAttribute.WIND, 1000, 1000, 5),
                card(900_000_062, "Made Xyz Pendulum", "XYZ Pendulum Effect Monster", "xyz_pendulum", "Warrior", CardAttribute.EARTH, 2000, 0, 4, scale = 5),
                card(900_000_063, "Made Ritual Normal", "Ritual Monster", "ritual", "Aqua", CardAttribute.WATER, 1800, 1700, 5),
                card(900_000_064, "Made Normal Pendulum", "Pendulum Normal Monster", "normal_pendulum", "Fiend", CardAttribute.DARK, 1200, 1200, 3, scale = 8),
                card(900_000_065, "Made Token", "Token", "token", "Plant", CardAttribute.EARTH, 0, 0, 1),
                card(900_000_066, "Made Skill", "Skill Card", "skill", "Kai"),
                card(900_000_067, "Made Spell", "Spell Card", "spell", " "),
                card(900_000_068, "Made Trap", "Trap Card", "trap", null),
                card(900_000_069, "Made Link", "Link Effect Monster", "link", "Cyberse", CardAttribute.LIGHT, 2000, null, null, 4, listOf("top_left", "Bottom Right", "LEFT", "Middle", "Top-Right")),
                card(900_000_070, "Made Odd", "Spell Card Effect", "effect", "Spellcaster", CardAttribute.DIVINE, 0, 0, 12),
                card(900_000_071, "\u00c9clair Na\u00efve-Knight", "Tuner Normal Monster", "normal", "", CardAttribute.LIGHT, 100, 200, 1),
            )
            made.forEach { c -> add(ParityCase("of ${c.id.value}", buildJsonObject { put("op", "card"); put("card", cardInput(c)) }, derived(FxFacts.of(c)))) }
            // Facts over a pool: every printing to its card, a passcode the pool lacks to nothing.
            val pool = FxRef.facts
            listOf(FxRef.SCOUT, FxRef.SCOUT_ALT, FxRef.LAMP, 900_000_071, 1, 0).forEach { code ->
                add(ParityCase("over $code", buildJsonObject { put("op", "over"); put("code", code) }, buildJsonObject { put("canonical", pool.canonical(code)); put("card", cardEl(pool[code])) }))
            }
            // A card instance's facts: a token's from itself unless the pool knows its passcode.
            listOf(
                CardInst(1, FxRef.SCOUT, 0), CardInst(2, FxRef.SCOUT_ALT, 1), CardInst(3, 5, 0),
                CardInst(100_000, 0, 0, token = true, name = "Seed Token", atk = 0, def = 0),
                CardInst(100_001, 0, 1, token = true), CardInst(100_002, FxRef.PAWN, 0, token = true, name = "A pawn's copy", atk = 9, def = 9),
                CardInst(100_003, 77, 0, token = true, name = "Odd Token", atk = 5),
            ).forEach { inst ->
                add(ParityCase("instance ${inst.uid}", buildJsonObject { put("op", "inst"); put("inst", el(dj.encodeToString(CardInst.serializer(), inst))) }, buildJsonObject { put("of", cardEl(pool.of(inst))); put("token", cardEl(FxFacts.token(inst))) }))
            }
            // The duel's catalog read as facts, and the facts read as the catalog.
            listOf(
                DuelCardInfo("Cat Monster", CardKind.MONSTER, level = 4, attribute = "dark", race = "Fiend", typeLine = "Tuner Normal Monster", atk = 100, def = 200),
                DuelCardInfo("Cat Effect", CardKind.MONSTER, level = 3, attribute = "LIGHT", race = "Fairy", typeLine = "Effect Monster"),
                DuelCardInfo("Cat Synchro", CardKind.EXTRA_MONSTER, level = 7, typeLine = "Synchro Effect Monster", atk = 2500, def = 2000),
                DuelCardInfo("Cat Fusion", CardKind.EXTRA_MONSTER, level = 8, typeLine = "Fusion Monster"),
                DuelCardInfo("Cat Xyz", CardKind.EXTRA_MONSTER, level = 4, xyz = true, typeLine = "Xyz Effect Monster"),
                DuelCardInfo("Cat Link", CardKind.EXTRA_MONSTER, link = true, linkRating = 2, def = 0, typeLine = "Link Effect Monster"),
                DuelCardInfo("Cat Ritual", CardKind.MONSTER, level = 6, typeLine = "Ritual Effect Monster"),
                DuelCardInfo("Cat Pendulum", CardKind.MONSTER, pendulum = true, scale = 3, level = 4, typeLine = null),
                DuelCardInfo("Cat Token", CardKind.TOKEN, level = 1, typeLine = "Token"),
                DuelCardInfo("Cat Spell", CardKind.SPELL, sub = "Quick-Play"),
                DuelCardInfo("Cat Field", CardKind.FIELD_SPELL),
                DuelCardInfo("Cat Field Sub", CardKind.FIELD_SPELL, sub = "Normal"),
                DuelCardInfo("Cat Trap", CardKind.TRAP, sub = "Counter"),
                DuelCardInfo("Cat Pendulum Spell", CardKind.SPELL, pendulum = true, sub = "Normal"),
                DuelCardInfo("Cat Attr", CardKind.MONSTER, attribute = "Shadow"),
            ).forEachIndexed { i, info ->
                add(ParityCase("info $i", buildJsonObject { put("op", "info"); put("code", 900_000_080 + i); put("info", infoInput(info)) }, buildJsonObject { put("facts", derived(FxFacts.of(900_000_080 + i, info))); put("leaves", info.leavesOnResolve)
                    val cat = FxFacts.catalog { if (it == 900_000_080 + i) info else null }
                    put("catalog", buildJsonArray { add(cardEl(cat[900_000_080 + i])); add(cardEl(cat[900_000_081 + i])); add(cat.canonical(900_000_080 + i)) })
                }))
            }
            val cat = FxRef.facts.catalog()
            made.forEach { c ->
                add(ParityCase("catalog ${c.id.value}", buildJsonObject { put("op", "catalog"); put("card", cardInput(c)) }, infoEl(FxFacts.of(listOf(c)).catalog().info(c.id.value))))
            }
            listOf(FxRef.SCOUT_ALT, 3).forEach { code ->
                add(ParityCase("reference catalog $code", buildJsonObject { put("op", "reference catalog code"); put("code", code) }, infoEl(cat.info(code))))
            }
            add(ParityCase("catalog of none", buildJsonObject { put("op", "catalog none") }, infoEl(FxFacts.NONE.catalog().info(FxRef.SCOUT))))
            add(ParityCase("reference catalog", buildJsonObject { put("op", "reference catalog") }, JsonArray(FxRef.cards.map { infoEl(cat.info(it.id.value)) })))
            listOf("Top", "top", " TOP ", "Bottom-Left", "bottom_left", "BOTTOM RIGHT", "Top-Right", "Left", "right", "Bottom", "top left", "Middle", "", "Top--Left", "\u0130op").forEach { w ->
                add(ParityCase("arrow '$w'", buildJsonObject { put("op", "arrow"); put("word", w) }, LinkArrow.parse(w)?.let { JsonPrimitive(it.name) } ?: JsonNull))
            }
            add(ParityCase("arrows", buildJsonObject { put("op", "arrows") }, JsonArray(LinkArrow.entries.map { buildJsonArray { add(it.name); add(it.dx); add(it.dy) } })))
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // Tables for the filters, the rules and the state: FxRef's laid out, then walked a little
    // ---------------------------------------------------------------------------------------------------------

    /** A few tables from each laid reference table, taken as a walk goes. */
    private val snapshots: List<Pair<String, Table>> by lazy {
        buildList {
            for (laid in listOf(full(3)) + tables) {
                val start = laid.make()
                add("${laid.name} as laid" to Table(start.first, start.second, laid.variants))
                for ((seed, n) in listOf(22L to 14)) {
                    val (g, t) = walked(start, seed, n)
                    add("${laid.name}, walked $n by $seed" to Table(g, t, laid.variants))
                }
            }
        }
    }

    /**
     * A chain link the table put on itself: its own move, with no seat, so the engine folds no link for it and reads
     * the link's spell speed as its own default. Spells and Traps of spell speed 1, 2 and 3 on both sides are asked
     * whether they may answer it (`fx-rules`' `activate`).
     */
    private val handMade: List<Pair<String, Table>> by lazy {
        val (g0, t0) = FxRef.game(
            FxRef.Side(
                hand = listOf(FxRef.FLASH, FxRef.CALL), field = listOf(slot(FxRef.PAWN, 0), set(FxRef.SNARE, 0)),
                gy = listOf(FxRef.SCOUT), deck = listOf(FxRef.PAWN, FxRef.SCOUT),
            ),
            FxRef.Side(hand = listOf(FxRef.WARD), field = listOf(slot(FxRef.EMBER, 0), set(FxRef.SNARE, 1), set(FxRef.DENIAL, 2)), gy = listOf(FxRef.SCOUT), deck = theirDeck),
            seed = 61L,
        )
        val pawn = FxRef.uids(t0, FxRef.PAWN, 0).first { g0.state.placeOf(it) is Place.Zone }
        val c = g0.act(listOf(DuelAction.ChainAdd(0, pawn)), null)
        check(c.ok) { "the table's own chain link was refused: ${c.problem}" }
        listOf("a chain link the table put on by hand" to Table(c.game.copy(floor = c.game.cursor), t0, emptyList()))
    }

    // ---------------------------------------------------------------------------------------------------------
    // fx-filters
    // ---------------------------------------------------------------------------------------------------------

    private val probeFilters: List<Filter> by lazy {
        listOf(
            Filter.Any, Filter.Self, Filter.NotSelf, Filter.Name(FxRef.SCOUT_ALT), Filter.Name(FxRef.PAWN), Filter.NameHas("example"), Filter.NameHas(" EXAMPLE  "),
            Filter.NameHas("Exam"), Filter.NameHas("example scout"), Filter.NameHas("plain"), Filter.NameHas("kin"), Filter.NameHas(""), Filter.NameHas("token"),
            Filter.Kind(CardType.MONSTER), Filter.Kind(CardType.SPELL), Filter.Kind(CardType.TRAP), Filter.Kind(CardType.SPELL, "quick-play"), Filter.Kind(CardType.TRAP, "Counter"),
            Filter.Kind(CardType.SPELL, "Field"), Filter.Frame(CardFrame.TUNER), Filter.Frame(CardFrame.XYZ), Filter.Frame(CardFrame.EFFECT), Filter.Frame(CardFrame.TOKEN), Filter.Frame(CardFrame.NORMAL),
            Filter.Attribute(setOf(CardAttribute.LIGHT, CardAttribute.WIND)), Filter.Attribute(setOf(CardAttribute.DARK)), Filter.Race(setOf("warrior", "PLANT")),
            Filter.Level(Span(1, 4)), Filter.Level(Span(min = 5)), Filter.Level(Span(max = 2)), Filter.Rank(Span(4, 4)), Filter.LinkRating(Span(min = 1)),
            Filter.Atk(Span(min = 1500)), Filter.Atk(Span(max = 0)), Filter.Def(Span(1000, 1500)), Filter.FaceUp, Filter.FaceDown,
            Filter.Controller(Rel.YOU), Filter.Controller(Rel.THEM), Filter.Controller(Rel.ANY),
            Filter.Same(Stat.NAME, "b"), Filter.Same(Stat.LEVEL, "b"), Filter.Same(Stat.ATTRIBUTE, "b"), Filter.Same(Stat.RACE, "b"), Filter.Same(Stat.ATK, Pick.SELF), Filter.Same(Stat.DEF, "none"),
            Filter.Lowest(Stat.ATK), Filter.Highest(Stat.LEVEL), Filter.Lowest(Stat.NAME), Filter.Highest(Stat.DEF), Filter.Lowest(Stat.RANK), Filter.Highest(Stat.LINK),
            Filter.All(listOf(Filter.Kind(CardType.MONSTER), Filter.Lowest(Stat.ATK))), Filter.All(listOf(Filter.Highest(Stat.ATK), Filter.FaceUp, Filter.Lowest(Stat.LEVEL))),
            Filter.AnyOf(listOf(Filter.Kind(CardType.TRAP), Filter.Frame(CardFrame.LINK))), Filter.AnyOf(emptyList()), Filter.All(emptyList()),
            Filter.Not(Filter.FaceUp), Filter.Not(Filter.Unknown()), Filter.Not(Filter.Not(Filter.Unknown())), Filter.Declared("a"), Filter.Declared("n"), Filter.Declared("lv"), Filter.Declared("ty"), Filter.Declared("gone"),
            Filter.Unknown(),
        )
    }

    private val probeConds: List<Cond> by lazy {
        listOf(
            Cond.Controls(), Cond.Controls(Filter.Kind(CardType.SPELL), Num.Const(2), Rel.THEM), Cond.Controls(n = Num.Unknown()), Cond.NoMonsters(), Cond.NoMonsters(Rel.ANY),
            Cond.Count(listOf(Spot(Rel.ANY, Area.GY)), cmp = Cmp.GE, n = Num.Const(2)), Cond.Count(listOf(Spot(Rel.YOU, Area.HAND)), Filter.Kind(CardType.MONSTER), Cmp.EQ, Num.Count(listOf(Spot(Rel.THEM, Area.HAND)))),
            Cond.Count(listOf(Spot(Rel.YOU, Area.DECK)), cmp = Cmp.LT, n = Num.Const(5)), Cond.Count(listOf(Spot(Rel.YOU, Area.EXTRA)), cmp = Cmp.NE, n = Num.Const(0)),
            Cond.Count(listOf(Spot(Rel.ANY, Area.MATERIALS)), cmp = Cmp.GT, n = Num.Const(0)), Cond.Count(listOf(Spot(Rel.YOU, Area.BANISHED)), cmp = Cmp.LE, n = Num.Const(0)),
            Cond.Phase(setOf(DuelPhase.MAIN1)), Cond.Phase(setOf(DuelPhase.MAIN2, DuelPhase.END)), Cond.Turn(Rel.YOU), Cond.Turn(Rel.THEM), Cond.Turn(Rel.ANY), Cond.ChainEmpty,
            Cond.Newest(), Cond.Newest(Rel.THEM, Filter.Kind(CardType.SPELL)), Cond.Newest(includes = listOf(Includes.SEARCH)),
            Cond.ThisTurn(Event.SUMMONED), Cond.ThisTurn(Event.NORMAL_SUMMONED), Cond.ThisTurn(Event.SPECIAL_SUMMONED), Cond.ThisTurn(Event.FLIPPED), Cond.ThisTurn(Event.SENT_TO_GY), Cond.ThisTurn(Event.DRAWN),
            Cond.Lp(n = Num.Const(8000)), Cond.Lp(Rel.THEM, Cmp.LT, Num.Const(8000)), Cond.Lp(Rel.ANY, Cmp.GT, Num.Of(Stat.ATK)),
            Cond.Compare(Num.Of(Stat.LEVEL), Cmp.GE, Num.Const(4)), Cond.Compare(Num.Of(Stat.ATK, "b"), Cmp.LE, Num.Of(Stat.DEF, "b")), Cond.Compare(Num.Of(Stat.NAME), Cmp.EQ, Num.Const(0)),
            Cond.All(listOf(Cond.ChainEmpty, Cond.Turn(Rel.YOU))), Cond.AnyOf(listOf(Cond.Turn(Rel.THEM), Cond.NoMonsters())), Cond.All(emptyList()), Cond.AnyOf(emptyList()),
            Cond.Not(Cond.ChainEmpty), Cond.Not(Cond.Unknown()), Cond.All(listOf(Cond.Controls(Filter.Unknown()))), Cond.Unknown(),
        )
    }

    private val probeNums: List<Num> by lazy {
        listOf(
            Num.Const(-3), Num.Count(listOf(Spot(Rel.ANY, Area.FIELD))), Num.Count(listOf(Spot(Rel.YOU, Area.MONSTERS), Spot(Rel.ANY, Area.MONSTERS)), Filter.FaceUp),
            Num.Of(Stat.LEVEL), Num.Of(Stat.RANK), Num.Of(Stat.LINK), Num.Of(Stat.ATK, "b"), Num.Of(Stat.DEF, "b"), Num.Of(Stat.ATTRIBUTE), Num.Of(Stat.LEVEL, "none"), Num.Unknown(),
        )
    }

    private val probePicks: List<Pick> by lazy {
        listOf(
            Pick(from = listOf(Spot(Rel.YOU, Area.DECK))), Pick(n = 3, top = true, from = listOf(Spot(Rel.YOU, Area.DECK))), Pick(n = 99, top = true, from = listOf(Spot(Rel.THEM, Area.DECK))),
            Pick(all = true, from = listOf(Spot(Rel.ANY, Area.MONSTERS))), Pick(n = 2, upTo = true, from = listOf(Spot(Rel.ANY, Area.GY), Spot(Rel.YOU, Area.GY))),
            Pick(from = listOf(Spot(Rel.ANY, Area.BANISHED))), Pick(from = listOf(Spot(Rel.ANY, Area.BANISHED)), faceDown = true), Pick(ref = "b"), Pick(ref = "b", where = Filter.FaceUp),
            Pick(ref = Pick.SELF), Pick(ref = "none"), Pick(n = 0, from = listOf(Spot(Rel.THEM, Area.HAND))), Pick(n = 70, from = listOf(Spot(Rel.ANY, Area.DECK))), Pick(n = -2, upTo = true),
            Pick(from = listOf(Spot(Rel.ANY, Area.MATERIALS), Spot(Rel.ANY, Area.SPELLS), Spot(Rel.ANY, Area.EXTRA))), Pick(where = Filter.Lowest(Stat.LEVEL), from = listOf(Spot(Rel.ANY, Area.FIELD))),
        )
    }

    /** The scopes a probe is judged from: each seat, the first face-up monster of each as the source, with a binding. */
    private fun scopes(t: FxTable): List<Pair<JsonObject, FxScope>> {
        val s = t.state
        val uids = s.cards.keys.sorted()
        val bound = uids.filter { s.placeOf(it) is Place.Zone }.take(2)
        val declared = mapOf(
            "a" to com.kaiharimoto.mastertool.core.duel.effects.Declared(DeclareKind.ATTRIBUTE, word = "light"),
            "n" to com.kaiharimoto.mastertool.core.duel.effects.Declared(DeclareKind.NAME, value = FxRef.SCOUT_ALT, word = "Example Scout"),
            "lv" to com.kaiharimoto.mastertool.core.duel.effects.Declared(DeclareKind.LEVEL, value = 4, word = "4"),
            "ty" to com.kaiharimoto.mastertool.core.duel.effects.Declared(DeclareKind.TYPE, word = "WARRIOR"),
        )
        return listOf(0 to true, 1 to false, 1 to true).map { (seat, withBound) ->
            val self = uids.firstOrNull { s.placeOf(it) is Place.Zone && FxFilters.controller(it, s) == seat }
            val scopeIn = buildJsonObject { put("seat", seat); put("self", opt(self)); put("bound", withBound) }
            scopeIn to if (withBound) FxScope(t, seat, self, mapOf("b" to bound), declared) else FxScope(t, seat, self)
        }
    }

    private fun probesIn(): JsonObject = buildJsonObject {
        put("filters", JsonArray(probeFilters.map { filterEl(it) }))
        put("conds", JsonArray(probeConds.map { condEl(it) }))
        put("nums", JsonArray(probeNums.map { numEl(it) }))
        put("picks", JsonArray(probePicks.map { el(FxCodec.json.encodeToString(Pick.serializer(), it)) }))
    }

    /** What choosing targets came to: the bindings after, in their order, and whether every pick was met. */
    private fun targetEl(r: FxRun): JsonElement = when (r) {
        is FxRun.Done -> buildJsonObject {
            put("bound", JsonArray(r.bound.map { (k, v) -> buildJsonArray { add(k); add(ints(v)) } }))
            put("whole", r.whole)
            put("declared", JsonArray(r.declared.keys.map { JsonPrimitive(it) }))
        }
        is FxRun.Refused -> buildJsonObject { put("r", r.why) }
        FxRun.Cancelled -> JsonPrimitive("c")
    }

    private fun filters(): ParityLane = ParityLane(
        "fx-filters",
        "FxFilters.matches, printed, among, stat, named, controller, cards, area, candidates, bounds; FxConds.holds, value, compare; FxScope.seats, ref; FxTable.card, code, level, negated, script",
        buildList {
            snapshots.forEach { (name, table) ->
                val t = table.t
                val uids = t.state.cards.keys.sorted()
                add(ParityCase(name, JsonObject(table.input() + probesIn()), buildJsonObject {
                    put("scopes", JsonArray(scopes(t).mapIndexed { k, (scopeIn, scope) ->
                        buildJsonObject {
                            put("scope", scopeIn)
                            // What matches, for every scope; what `among` keeps, in its order, for the first.
                            put("filters", JsonArray(probeFilters.map { f ->
                                buildJsonArray {
                                    add(ints(uids.filter { FxFilters.matches(f, it, scope) }))
                                    if (k == 0) {
                                        add(ints(FxFilters.among(f, uids, scope)))
                                        add(ints(FxFilters.among(f, FxFilters.area(Area.FIELD, scope.seat, t.state), scope)))
                                    }
                                }
                            }))
                            put("conds", JsonArray(probeConds.map { JsonPrimitive(FxConds.holds(it, scope)) }))
                            put("nums", JsonArray(probeNums.map { opt(FxConds.value(it, scope)) }))
                            put("picks", JsonArray(probePicks.map { p ->
                                val c = FxFilters.candidates(p, scope)
                                val b = FxFilters.bounds(p, c.size)
                                buildJsonArray { add(ints(c)); add(b.first); add(b.last) }
                            }))
                            put("seats", JsonArray(Rel.entries.map { ints(scope.seats(it)) }))
                            put("refs", JsonArray(listOf(Pick.SELF, "b", "none").map { ints(scope.ref(it)) }))
                            // Targets chosen as an act of the scope's card is activated, the first answer taken.
                            val act = FxAct(scope.seat, scope.self ?: 0, scope.self?.let { t.code(it) } ?: 0, "e1", FxTag.ACTIVATE, bound = scope.bound, declared = scope.declared)
                            put("targets", JsonArray(probePicks.map { p -> targetEl(FxSteps.target(t, act, listOf(p), Chooser.FIRST)) }))
                        }
                    }))
                    put("areas", JsonArray(listOf(0, 1).flatMap { seat -> Area.entries.map { a -> ints(FxFilters.area(a, seat, t.state)) } }))
                    put("spots", JsonArray(listOf(0, 1).map { seat -> ints(FxFilters.cards(listOf(Spot(Rel.THEM, Area.HAND), Spot(Rel.ANY, Area.GY), Spot(Rel.YOU, Area.GY), Spot(Rel.ANY, Area.FIELD)), FxScope(t, seat))) }))
                    put("cards", JsonArray(uids.map { u ->
                        buildJsonArray {
                            add(u); add(opt(FxFilters.controller(u, t.state)))
                            Stat.entries.forEach { st -> add(opt(FxFilters.stat(st, u, FxScope(t, 0)))) }
                            add(FxFilters.named(u, " Example ", FxScope(t, 0))); add(FxFilters.named(u, "kin", FxScope(t, 1)))
                            // A card's facts are fx-facts'; a token's are the engine's own, from the memo that made it.
                            add(if (t.inst(u)?.token == true) cardEl(t.card(u)) else JsonPrimitive(t.card(u)?.name ?: "-"))
                            add(opt(t.code(u))); add(opt(t.level(u))); add(t.negated(u)); add(t.script(u)?.card?.let { JsonPrimitive(it) } ?: JsonNull)
                        }
                    }))
                    put("compare", JsonArray(Cmp.entries.map { c -> buildJsonArray { listOf(-1 to 0, 0 to 0, 1 to 0).forEach { (a, b) -> add(FxConds.compare(a, c, b)) } } }))
                }))
            }
            // A name off the table: printed facts alone.
            val t = FxRef.full(3).second
            val scope = FxScope(t, 0)
            add(ParityCase("printed", JsonObject(buildJsonObject { put("op", "printed") } + probesIn()), JsonArray(FxRef.cards.map { c ->
                val facts = FxRef.facts[c.id.value]!!
                ints(probeFilters.indices.filter { FxFilters.printed(probeFilters[it], facts, FxRef.book.script(c.id.value), scope) })
            })))
            add(ParityCase("printed, variants", JsonObject(buildJsonObject { put("op", "printed"); put("book", strs(variants.map { FxCodec.encode(it) })) } + probesIn()), JsonArray(FxRef.cards.map { c ->
                val facts = FxRef.facts[c.id.value]!!
                val b = bookOf(variants)
                ints(probeFilters.indices.filter { FxFilters.printed(probeFilters[it], facts, b.script(c.id.value), FxScope(FxTable(t.state, t.fx, b, t.facts), 0)) })
            })))
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // fx-rules
    // ---------------------------------------------------------------------------------------------------------

    private fun zones(zs: Iterable<Place?>): JsonArray = buildJsonArray { zs.forEach { add(placeEl(it)) } }

    private fun rules(): ParityLane = ParityLane(
        "fx-rules",
        "FxRules (every rule and its words); FxProcs.options, open, linkSets, synchroSets, xyzSets, fusionSets, ritualSets, at, position, actions, events; FxSteps.able, ableTargets, positions, lockWords; FxChain.refusal, next; FxEngine.refusal, next, stillLegal; Chooser.legal, FIRST",
        buildList {
            (snapshots + handMade).forEach { (name, table) ->
                val t = table.t.current()
                val s = t.state
                val uids = s.cards.keys.sorted()
                // The cards a seat may use or summon: what is not in a Deck.
                val out = uids.filter { u -> s.placeOf(u).let { p -> !(p is Place.Pile && (p.kind == PileKind.DECK)) } }
                add(ParityCase(name, JsonObject(table.input() + ("op" to JsonPrimitive("rules"))), buildJsonObject {
                    put("next", FxEngine.next(t)); put("nextChain", FxChain.next(t)); put("open", FxRules.open(t))
                    put("phases", JsonArray(listOf(0, 1).map { seat -> strs(FxRules.phases(t, seat).map { it.name }) }))
                    put("phaseWords", JsonArray(DuelPhase.entries.flatMap { listOf(FxRules.phaseRefusal(s, it), FxRules.phaseRefusal(s, it, false)) }.map { optS(it) }))
                    put("inForce", JsonArray(FxRules.inForce(t).map { r -> buildJsonArray { add(restrictionEl(r.restriction)); add(r.seat); add(r.source); add(r.turn); add(opt(r.lock)); add(opt(r.link)); add(FxRules.words(r)) } }))
                    put("activate", JsonArray(listOf(0, 1).flatMap { seat ->
                        out.filter { t.script(it) != null }.flatMap { u -> (t.script(u)!!.effects.map { it.id } + "e9").map { e -> buildJsonArray { add(seat); add(u); add(e); add(optS(FxEngine.refusal(t, seat, u, e))) } } }
                    }))
                    put("normal", JsonArray(listOf(0, 1).flatMap { seat ->
                        out.filter { s.placeOf(it).let { p -> p is Place.Pile && p.kind == PileKind.HAND } }.map { u -> buildJsonArray { add(seat); add(u); add(optS(FxRules.normalSummonRefusal(t, seat, u))); add(opt(FxRules.normalSlot(t, seat, u))) } }
                    }))
                    put("special", JsonArray(listOf(0, 1).flatMap { seat ->
                        out.filter { t.card(it)?.monster == true }.map { u -> buildJsonArray { add(seat); add(u); ProcKind.entries.forEach { k -> add(optS(FxRules.specialRefusal(t, seat, u, k))) } } }
                    }))
                    put("restricted", JsonArray(listOf(0, 1).flatMap { seat -> Ban.entries.map { b -> buildJsonArray { out.forEach { u -> add(opt(FxRules.restricted(t, seat, b, u)?.source)) } } } }))
                    put("cards", JsonArray(out.map { u ->
                        val e = t.script(u)?.effects?.firstOrNull()
                        buildJsonArray {
                            add(u)
                            add(optS(e?.let { FxRules.setTurnRefusal(t, u, it) }))
                            add(optS(FxRules.quickPlayRefusal(t, 0, u))); add(optS(FxRules.quickPlayRefusal(t, 1, u)))
                            add(zones(FxRules.spellZones(t, 0, u))); add(zones(FxRules.pointsTo(t, u))); add(zones(FxRules.pointsTo(t, u, 1)))
                            add(zones(FxRules.summonZones(t, 0, u))); add(zones(FxRules.summonZones(t, 1, u)))
                            add(zones(FxRules.summonZones(t, 0, u, uids.filter { s.placeOf(it) is Place.Zone }.take(3).toSet())))
                            add(optS(e?.let { FxRules.conditionRefusal(t, 0, u, it) })); add(optS(e?.let { FxRules.conditionRefusal(t, 1, u, it) }))
                            add(optS(e?.let { FxRules.optRefusal(t, 0, u, it.id, it.opt) }))
                            add(JsonPrimitive(e?.let { FxRules.speed(it, t.card(u)) } ?: -1))
                            add(ints(Where.entries.indices.filter { FxProcs.at(s.placeOf(u), Where.entries[it], 0) }))
                        }
                    }))
                    put("linked", JsonArray(listOf(0, 1).map { seat -> zones(FxRules.linkedZones(t, seat).sortedWith(compareBy({ it.kind }, { it.index }))) }))
                    put("closed", JsonArray(listOf(0, 1).flatMap { seat ->
                        listOf(s.freeZones(seat, ZoneKind.MONSTER), s.freeZones(seat, ZoneKind.SPELL), s.freeZones(seat, ZoneKind.EMZ), s.freeZones(seat, ZoneKind.MONSTER).take(1) + s.freeZones(seat, ZoneKind.EMZ), emptyList()).map { open ->
                            buildJsonArray { FxRules.closedZones(t, seat, open).forEach { (z, why) -> add(buildJsonArray { add(placeEl(z)); add(why) }) } }
                        }
                    }))
                    put("free", JsonArray(listOf(0, 1).flatMap { seat -> ZoneKind.entries.map { k -> zones(s.freeZones(seat, k)) } }))
                    put("procs", JsonArray(listOf(0, 1).flatMap { seat ->
                        out.filter { t.script(it)?.summon?.procs?.isNotEmpty() == true }.map { u ->
                            val script = t.script(u)!!
                            buildJsonObject {
                                put("seat", seat); put("uid", u); put("open", ints(FxProcs.open(t, seat, u)))
                                put("options", JsonArray(FxProcs.options(t, seat, u).map { o ->
                                    buildJsonObject {
                                        put("index", o.index); put("kind", o.kind.name); put("sets", JsonArray(o.sets.map { ints(it) })); put("zones", JsonArray(o.zones.map { zones(it) }))
                                        val z = o.zones.first().first()
                                        put("actions", JsonArray(FxProcs.actions(t, o.kind, u, o.sets.first(), z, CardPosition.FACE_UP_DEF).map { ParityDuel.actionJson(it) }))
                                        put("events", JsonArray(FxProcs.events(t, seat, o.kind, u, o.sets.first(), z).map { eventEl(it) }))
                                    }
                                }))
                                put("sets", JsonArray(script.summon!!.procs.map { p ->
                                    when (p) {
                                        is Proc.Link -> JsonArray(FxProcs.linkSets(t, seat, u, p).map { ints(it) })
                                        is Proc.Synchro -> JsonArray(FxProcs.synchroSets(t, seat, u, p).map { ints(it) })
                                        is Proc.Xyz -> JsonArray(FxProcs.xyzSets(t, seat, u, p).map { ints(it) })
                                        is Proc.Fusion -> JsonArray(FxProcs.fusionSets(t, seat, u, p, FxFilters.cards(listOf(Spot(Rel.YOU, Area.HAND), Spot(Rel.YOU, Area.MONSTERS), Spot(Rel.YOU, Area.DECK)), FxScope(t, seat))).map { ints(it) })
                                        Proc.Ritual -> JsonArray(LevelRule.entries.map { r -> JsonArray(FxProcs.ritualSets(t, seat, u, FxFilters.cards(listOf(Spot(Rel.YOU, Area.HAND), Spot(Rel.YOU, Area.MONSTERS)), FxScope(t, seat)), r).map { ints(it) }) })
                                        else -> JsonNull
                                    }
                                }))
                            }
                        }
                    }))
                    put("materials", JsonArray(listOf(0, 1).map { ints(FxProcs.fieldMaterials(t, it)) }))
                    put("able", JsonArray(listOf(0, 1).flatMap { seat ->
                        out.filter { t.script(it) != null && s.placeOf(it).let { p -> p is Place.Zone || p is Place.Pile && p.kind == PileKind.HAND } }.flatMap { u ->
                            t.script(u)!!.effects.map { e ->
                                val act = FxAct(seat, u, t.code(u) ?: 0, e.id, FxTag.COST, link = s.chain.size + 1, bound = mapOf(Pick.SELF to listOf(u)))
                                val all = FxWalk.steps(e)
                                buildJsonArray {
                                    add(seat); add(u); add(e.id)
                                    add(FxSteps.able(t, act, e.cost)); add(FxSteps.ableTargets(t, act, e.targets)); add(FxSteps.able(t, act, FxSteps.firstPart(e.does)))
                                    add(ints(all.indices.filter { FxSteps.able(t, act, all[it].op) }))
                                }
                            }
                        }
                    }))
                }))
            }
            add(ParityCase("positions", buildJsonObject { put("op", "positions") }, JsonArray(Pos.entries.flatMap { p ->
                listOf(false, true).map { link -> buildJsonArray { add(p.name); add(link); add(strs(FxSteps.positions(p, link).map { it.name })); add(FxProcs.position(p, link).name) } }
            })))
            add(ParityCase("words", buildJsonObject { put("op", "words") }, buildJsonObject {
                put("tributes", JsonArray((0..13).map { lv -> buildJsonArray { add(FxRules.tributes(lv)); add(FxRules.tributes(lv, SummonRule(tributes = 3))); add(FxRules.tributes(lv, SummonRule())) } }))
                put("tributeWords", JsonArray((3..8).flatMap { lv -> (0..3).map { paid -> optS(FxRules.tributeRefusal(lv, null, paid)) } } + listOf(optS(FxRules.tributeRefusal(4, SummonRule(tributes = 1), 0)))))
                put("procWords", strs(ProcKind.entries.map { FxRules.procWord(it) }))
                put("optKeys", JsonArray(listOf(Opt.ByName(), Opt.ByName(group = "g"), Opt.ByName(group = Opt.CARD), Opt.PerCopy, Opt.PerDuel, Opt.Unknown()).map { o -> optS(FxRules.optKey(9, "e1", o, 4, 2)) }))
                put("seatsOf", JsonArray(Rel.entries.flatMap { r -> listOf(0, 1).map { o -> ints(FxRules.seatsOf(r, o)) } }))
                put("lockWords", JsonArray(Ban.entries.flatMap { b -> listOf(null, Filter.Any).map { e -> JsonPrimitive(FxSteps.lockWords(Restriction(b, e), "Example Edict")) } }))
                put("normalRefusal", JsonArray(DuelPhase.entries.flatMap { ph -> listOf(0, 1, 2).map { used -> optS(FxRules.normalRefusal(FxRef.facts[FxRef.SCOUT], null, ph, used)) } }))
                put("normalKind", JsonArray(FxRef.cards.map { c -> listOf(null, SummonRule(normal = false)).map { rule -> optS(FxRules.normalKindRefusal(FxRef.facts[c.id.value], rule)) } }.flatten() + listOf(optS(FxRules.normalKindRefusal(null, null)))))
                put("speeds", JsonArray(FxRef.cards.flatMap { c -> Kind.entries.map { k -> JsonPrimitive(FxRules.speed(Effect("e", kind = k), FxRef.facts[c.id.value])) } } + Kind.entries.map { JsonPrimitive(FxRules.speed(Effect("e", kind = it), null)) }))
                put("targetKeys", strs((0..3).map { FxSteps.targetKey(it) }))
                put("main", JsonArray(DuelPhase.entries.map { JsonPrimitive(FxRules.main(it)) }))
            }))
            // A card choice's still-legal answers, and every decision's legal answers and its first.
            val d = Decision.Cards("Pick", listOf(5, 6, 7, 8), 1, 2)
            add(ParityCase("still legal", buildJsonObject { put("op", "still legal") }, JsonArray(listOf(listOf(), listOf(0), listOf(0, 1), listOf(3, 3), listOf(9), listOf(-1, 2)).map { ints(FxEngine.stillLegal(d, it)) })))
            val decisions = listOf(
                d, Decision.Cards("None", emptyList(), 0, 0), Decision.Cards("Two of two", listOf(1, 2), 2, 2), Decision.Zone(listOf(Place.Zone(0, ZoneKind.MONSTER, 1), Place.Zone(0, ZoneKind.MONSTER, 3))),
                Decision.Zone(emptyList()), Decision.Position(1, listOf(CardPosition.FACE_UP_ATK, CardPosition.FACE_UP_DEF)), Decision.Position(1, emptyList()),
                Decision.Order(listOf(pend(1), pend(2), pend(3))), Decision.YesNo("Use?"), Decision.Option(listOf("A", "B")), Decision.Option(emptyList()),
                Decision.Declare(DeclareKind.LEVEL, listOf("1", "2")), Decision.Declare(DeclareKind.NAME, emptyList(), open = true),
            )
            val answers = listOf(listOf(), listOf(0), listOf(1), listOf(0, 1), listOf(1, 0), listOf(2, 1, 0), listOf(0, 0), listOf(-1), listOf(4), listOf(1, 3), listOf(0, 2, 1))
            add(ParityCase("legal", buildJsonObject { put("op", "legal") }, JsonArray(decisions.map { dd ->
                buildJsonObject { put("d", decisionEl(dd)); put("legal", JsonArray(answers.map { JsonPrimitive(Chooser.legal(dd, it)) })); put("first", ints(Chooser.FIRST.choose(dd))) }
            })))
        },
    )

    private fun pend(uid: Int) = Pending(uid, FxRef.ECHO, "e1", 0, false, FxEvent(Event.SENT_TO_GY, uid, 0))

    // ---------------------------------------------------------------------------------------------------------
    // fx-state: the engine's state folded from a log, an entry at a time
    // ---------------------------------------------------------------------------------------------------------

    /** The fold of [table]'s log, its tags kept and taken away: the port is handed the tagged log, and strips it itself. */
    private fun stateCase(name: String, table: Table): ParityCase {
        val record = table.game.copy(entries = table.game.played, cursor = table.game.played.size).record()
        return ParityCase(
            name,
            buildJsonObject { put("op", "fold"); put("record", DuelCodec.encode(record)); put("book", strs(table.book.map { FxCodec.encode(it) })) },
            buildJsonObject { put("tagged", folding(table, false)); put("byHand", folding(table, true)) },
        )
    }

    private fun folding(table: Table, strip: Boolean): JsonObject {
        val game = table.game
        val book = bookOf(table.book)
        val entries = game.played.map { if (strip) it.copy(fx = null) else it }
        val header = game.header
        // Fold from the deal, as the port will, an entry at a time.
        var s = com.kaiharimoto.mastertool.core.duel.DuelSetup.initial(header)
        var fx = FxState.at(s)
        var was = fxEl(fx)
        val steps = buildJsonArray {
            for (e in entries) {
                val o = com.kaiharimoto.mastertool.core.duel.DuelRules.apply(s, e.action, e.seat) as? com.kaiharimoto.mastertool.core.duel.Outcome.Ok
                if (o == null) { add("skipped"); continue }
                val r = FxFold.read(fx, s, e, o.state, book, FxRef.facts)
                fx = r.fx
                s = o.state
                val now = fxEl(fx)
                add(buildJsonObject { put("fx", ParityDuel.diff(was, now)); put("events", JsonArray(r.events.map { eventEl(it) })) })
                was = now
            }
        }
        val folded = FxFold.fold(header, entries, book, FxRef.facts, game.state)
        return buildJsonObject { put("steps", steps); put("folded", fxEl(folded)); put("forTurn", fxEl(folded.forTurn(folded.turn + 1))) }
    }

    private fun state(): ParityLane = ParityLane(
        "fx-state",
        "FxFold.fold, step, read (events too), happening; FxState.forTurn, moved, life, normalsUsed, at; FxTable.current; logs the engine tagged, the same untagged (inferred), and made by hand",
        buildList {
            snapshots.forEach { (name, table) ->
                if (table.game.played.size > table.game.floor) add(stateCase(name, table))
            }
            // Logs made by hand: summons, flips, chains of known cards, locks, passes, turns ending.
            val (g0, t0) = FxRef.game(
                FxRef.Side(
                    hand = listOf(FxRef.SCOUT, FxRef.KNIGHT, FxRef.COLOSSUS, FxRef.CALL, FxRef.FLASH, FxRef.ECHO, FxRef.LAMP),
                    field = listOf(slot(FxRef.PAWN, 0), slot(FxRef.TINKER, 1, CardPosition.FACE_DOWN_DEF), slot(FxRef.MANDATE, 2), set(FxRef.SNARE, 0)),
                    gy = listOf(FxRef.ECHO), deck = listOf(FxRef.SCOUT, FxRef.ECHO, FxRef.PAWN, FxRef.LAMP), extra = listOf(FxRef.BRIDGE, FxRef.REGENT, FxRef.CHIMERA),
                ),
                FxRef.Side(hand = listOf(FxRef.WARD), field = listOf(slot(FxRef.EMBER, 0), set(FxRef.DENIAL, 0)), deck = theirDeck),
                seed = 31L,
            )
            fun u(code: Int, seat: Int = 0, k: Int = 0) = FxRef.uids(t0, code, seat)[k]
            val m = { i: Int -> Place.Zone(0, ZoneKind.MONSTER, i) }
            val hand: List<Pair<List<DuelAction>, Int?>> = listOf(
                listOf(DuelAction.Move(u(FxRef.SCOUT), m(3), CardPosition.FACE_UP_ATK, "normal")) to 0,
                listOf(DuelAction.ChainAdd(0, u(FxRef.SCOUT))) to 0,
                listOf(DuelAction.ChainAdd(0, u(FxRef.TINKER), targets = listOf(u(FxRef.PAWN)))) to 0,
                listOf(DuelAction.ChainAdd(1, u(FxRef.DENIAL, 1))) to 1,
                listOf(DuelAction.Answer(0, respond = false)) to 0,
                listOf(DuelAction.Answer(1, respond = false)) to 1,
                listOf(DuelAction.ChainResolve) to 0,
                listOf(DuelAction.ChainResolve, DuelAction.ChainResolve) to 0,
                listOf(DuelAction.Position(u(FxRef.TINKER), CardPosition.FACE_UP_ATK)) to 0,
                listOf(DuelAction.ChainAdd(0, u(FxRef.SCOUT, 0, 1))) to 0,
                listOf(DuelAction.ChainClear) to 0,
                listOf(DuelAction.Move(u(FxRef.KNIGHT), m(4), CardPosition.FACE_DOWN_DEF, "set")) to 0,
                listOf(DuelAction.Move(u(FxRef.PAWN), Place.Pile(0, PileKind.GY), how = "tribute"), DuelAction.Move(u(FxRef.MANDATE), Place.Pile(0, PileKind.GY), how = "destroy")) to 0,
                listOf(DuelAction.Move(u(FxRef.BRIDGE), Place.Zone(0, ZoneKind.EMZ, 0), CardPosition.FACE_UP_ATK, "special")) to 0,
                listOf(DuelAction.Move(u(FxRef.REGENT), Place.Zone(0, ZoneKind.MONSTER, 0), CardPosition.FACE_UP_ATK, "xyz")) to 0,
                listOf(DuelAction.Move(u(FxRef.ECHO), Place.Under(u(FxRef.REGENT)), how = "attach"), DuelAction.Move(u(FxRef.ECHO), Place.Pile(0, PileKind.GY), how = "detach")) to 0,
                listOf(DuelAction.Lock(0, "No Special Summons", Lock.UNTIL_TURN)) to 0,
                listOf(DuelAction.ChainAdd(0, u(FxRef.CALL))) to 0,
                listOf(DuelAction.Negate(1, 1)) to 1,
                listOf(DuelAction.ChainClear) to 0,
                listOf(DuelAction.Draw(0, 2), DuelAction.Shuffle(0)) to 0,
                listOf(DuelAction.Move(u(FxRef.LAMP), Place.Pile(0, PileKind.GY), how = "discard")) to 0,
                listOf(DuelAction.Move(u(FxRef.EMBER, 1), Place.Pile(1, PileKind.GY), how = "destroy")) to 1,
                listOf(DuelAction.Phase(DuelPhase.END)) to 0,
                listOf(DuelAction.EndTurn) to 0,
                listOf(DuelAction.Phase(DuelPhase.STANDBY), DuelAction.Token(1, Place.Zone(1, ZoneKind.MONSTER, 2), name = "Hand Token", atk = 1, def = 1)) to 1,
                listOf(DuelAction.EndTurn) to 1,
            )
            var g = g0
            hand.forEach { (actions, seat) ->
                val c = g.act(actions, seat)
                if (c.ok) g = c.game
            }
            add(stateCase("made by hand", Table(g, t0, emptyList())))
            // The same table, the engine's own entries with every kind of note and lock.
            val walkedLong = walked(FxRef.full(5), 41L, 40)
            add(stateCase("full, a long walk", Table(walkedLong.first, walkedLong.second, emptyList())))
            val v = tables.first { it.name == "variants" }
            val vw = walked(v.make(), 42L, 40)
            add(stateCase("variants, a long walk", Table(vw.first, vw.second, v.variants)))
            // The state on its own.
            add(ParityCase("state alone", buildJsonObject { put("op", "state") }, buildJsonObject {
                put("at", fxEl(FxState.at(FxRef.full(5).second.state)))
                put("moved", JsonArray(listOf(null, Place.Void, Place.Pile(0, PileKind.HAND), Place.Pile(0, PileKind.DECK), Place.Pile(1, PileKind.EXTRA), Place.Pile(0, PileKind.GY), Place.Pile(0, PileKind.BANISHED), Place.Zone(0, ZoneKind.MONSTER, 1), Place.Under(3)).map { p ->
                    val st = FxState(proper = setOf(5, 6), lives = mapOf(5 to 2)).moved(5, p)
                    buildJsonArray { add(ints(st.proper.sorted())); add(st.life(5)); add(st.life(6)) }
                }))
                put("normalsUsed", ints(listOf(0, 1, 2).map { FxState(normals = mapOf(1 to 2)).normalsUsed(it) }))
            }))
        },
    )

    // ---------------------------------------------------------------------------------------------------------
    // fx-moves: every legal move listed and made, then one of them played, along seeded walks
    // ---------------------------------------------------------------------------------------------------------

    private fun playEl(p: FxPlay): JsonElement = when (p) {
        is FxPlay.Done -> buildJsonObject { put("a", JsonArray(p.actions.map { ParityDuel.actionJson(it) })) }
        is FxPlay.Refused -> buildJsonObject { put("r", p.why) }
        FxPlay.Cancelled -> JsonPrimitive("c")
    }

    private fun movesCase(laid: Laid, seed: Long, steps: Int, cancelOneIn: Int): ParityCase {
        var (game, t) = laid.make()
        val r = DuelRandom.forEntry(seed, 0)
        val startState = ParityDuel.stateJson(t.state)
        var was = startState as JsonObject
        var fxWas = fxEl(t.fx)
        val picks = buildJsonArray { }.toMutableList()
        val out = buildJsonArray {
            for (i in 0 until steps) {
                val seat = FxEngine.next(t)
                val all = FxEngine.moves(t, seat)
                if (all.isEmpty()) break
                val effects = all.filter { it !is FxMove.Phase }
                val moves = if (effects.isNotEmpty() && r.nextInt(8) != 0) effects else all
                val move = moves[r.nextInt(moves.size)]
                val k = all.indexOf(move)
                val listed = all.map { m -> buildJsonArray { add(moveEl(m)); add(playEl(FxEngine.play(t, seat, m, Chooser.FIRST))) } }
                val noting = Noting(r, cancelOneIn)
                val p = FxEngine.play(t, seat, move, noting)
                picks += buildJsonObject { put("pick", k); put("answers", JsonArray(noting.put.map { ints(it) })) }
                add(buildJsonObject {
                    put("seat", seat)
                    put("moves", JsonArray(listed))
                    put("decisions", JsonArray(noting.seen))
                    when (p) {
                        is FxPlay.Done -> {
                            put("tags", JsonArray(p.tags.map { tagEl(it) }))
                            put("events", JsonArray(p.events.map { eventEl(it) }))
                            val now = ParityDuel.stateJson(p.state) as JsonObject
                            val fxNow = fxEl(p.fx)
                            put("table", ParityDuel.diff(was, now)); put("fx", ParityDuel.diff(fxWas, fxNow))
                            was = now; fxWas = fxNow
                            val c = game.act(p.actions, seat, fx = p.tags)
                            check(c.ok) { "the walk's commit was refused: ${c.problem}" }
                            game = c.game
                        }
                        is FxPlay.Refused -> put("refused", p.why)
                        FxPlay.Cancelled -> put("cancelled", true)
                    }
                })
                if (p is FxPlay.Done) {
                    t = FxTable(p.state, p.fx, t.book, t.facts, t.seed)
                    if (p.state.phase == DuelPhase.END) break
                }
            }
        }
        // The log folds to the engine's state, as FxFoldTest holds.
        val folded = FxFold.fold(game.header, game.played, t.book, t.facts, game.state)
        return ParityCase(
            "${laid.name} walked by $seed",
            buildJsonObject { put("table", laid.spec); put("steps", JsonArray(picks)) },
            buildJsonObject {
                put("start", ParityJson.sha256(dj.encodeToString(DuelState.serializer(), laid.make().second.state).encodeToByteArray()))
                put("fx", fxWas.let { fxEl(laid.make().second.fx) })
                put("walk", out)
                put("folded", fxEl(folded) == fxEl(t.fx))
            },
        )
    }

    private fun moves(): ParityLane = ParityLane(
        "fx-moves",
        "FxEngine.moves, play, next (FxSummons, FxProcs, FxChain, FxSteps, FxScribe, FxFold); FxRef.full, game, bookWith; every legal move listed and made with the first answers, and one played with answers from the walk",
        buildList {
            (1L..4L).forEach { seed -> add(movesCase(full(seed), seed, 24, cancelOneIn = if (seed % 2L == 0L) 25 else 0)) }
            tables.forEachIndexed { i, laid ->
                (1L..2L).forEach { k -> add(movesCase(laid, 100L * (i + 1) + k, 22, cancelOneIn = if (k == 2L) 25 else 0)) }
            }
            (901L..902L).forEach { seed -> add(movesCase(both, seed, 10, cancelOneIn = 0)) }
            addAll(ParityStir.made("fx-moves", 4) { i, r -> listOf(movesCase(strewn(r, "strewn $i"), 5_000L + i, 40, cancelOneIn = if (i % 8 == 0) 20 else 0)) })
        },
    )

    /**
     * One event, triggers on both sides: the other player's mandatory one goes on the chain before the turn player's optional
     * one (the simultaneous triggers' order, FxChain.segoc).
     */
    private val both: Laid by lazy {
        laid(
            "both sides' triggers",
            FxRef.Side(hand = listOf(FxRef.PURGE), field = listOf(slot(FxRef.EMBER, 0)), deck = listOf(FxRef.PAWN, FxRef.SCOUT)),
            FxRef.Side(field = listOf(slot(FxRef.MANDATE, 0)), deck = theirDeck),
            turn = 2, active = 0, phase = DuelPhase.MAIN1, seed = 51L,
        )
    }

    /** A table with the reference's cards strewn over it by a stir: any of them in any place that takes it, either seat's turn. */
    internal fun strewn(r: SplitMix, name: String): Laid {
        fun <X> pick(list: List<X>): X = list[r.below(list.size)]
        val extra = FxRef.cards.filter { c -> listOf("Link", "Fusion", "Synchro", "XYZ").any { it in c.type } }.map { it.id.value }
        val monsters = FxRef.cards.filter { "Monster" in it.type }.map { it.id.value } - extra.toSet()
        val others = FxRef.cards.map { it.id.value } - extra.toSet() - monsters.toSet()
        val main = monsters + others
        fun some(from: List<Int>, most: Int) = List(r.below(most + 1)) { pick(from) }
        fun side() = FxRef.Side(
            hand = some(main, 6), gy = some(main + extra, 6), banished = some(main, 2), deck = some(main, 9), extra = some(extra, 6),
            field = (0..4).filter { r.below(5) < 2 }.map { slot(if (r.below(4) == 0) pick(extra) else pick(monsters), it, pick(listOf(CardPosition.FACE_UP_ATK, CardPosition.FACE_UP_ATK, CardPosition.FACE_UP_DEF, CardPosition.FACE_DOWN_DEF))) } +
                (0..4).filter { r.below(5) < 2 }.map { if (r.below(3) == 0) slot(pick(others), it, kind = ZoneKind.SPELL) else set(pick(others), it) },
        )
        return laid(name, side(), side(), turn = 2 + r.below(3), active = r.below(2), phase = pick(listOf(DuelPhase.MAIN1, DuelPhase.MAIN1, DuelPhase.BATTLE, DuelPhase.MAIN2, DuelPhase.STANDBY)), seed = r.next())
    }

    /**
     * Every reference table `fx-moves` walks but [FxRef.full]: the laid ones and the table where one event raises both seats'
     * triggers, each with the spec its lane's input holds. `EngineTraceTest` walks them after the full table.
     */
    internal val walkTables: List<Laid> by lazy { tables + both }
}

package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelRandom
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.DuelVerb
import com.kaiharimoto.mastertool.core.duel.DuelVerbs
import com.kaiharimoto.mastertool.core.duel.Given
import com.kaiharimoto.mastertool.core.duel.Lock
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.ReplayChooser
import com.kaiharimoto.mastertool.core.duel.ShortcutAsking
import com.kaiharimoto.mastertool.core.duel.ShortcutResult
import com.kaiharimoto.mastertool.core.duel.ShortcutStep
import com.kaiharimoto.mastertool.core.duel.Shortcuts
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.effects.Area
import com.kaiharimoto.mastertool.core.duel.effects.CardScript
import com.kaiharimoto.mastertool.core.duel.effects.Chooser
import com.kaiharimoto.mastertool.core.duel.effects.Decision
import com.kaiharimoto.mastertool.core.duel.effects.DeclareKind
import com.kaiharimoto.mastertool.core.duel.effects.Dest
import com.kaiharimoto.mastertool.core.duel.effects.Effect
import com.kaiharimoto.mastertool.core.duel.effects.Event
import com.kaiharimoto.mastertool.core.duel.effects.FxCodec
import com.kaiharimoto.mastertool.core.duel.effects.FxFacts
import com.kaiharimoto.mastertool.core.duel.effects.FxEvent
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.FxSamples
import com.kaiharimoto.mastertool.core.duel.effects.FxSource
import com.kaiharimoto.mastertool.core.duel.effects.FxState
import com.kaiharimoto.mastertool.core.duel.effects.FxTag
import com.kaiharimoto.mastertool.core.duel.effects.Kind
import com.kaiharimoto.mastertool.core.duel.effects.Landing
import com.kaiharimoto.mastertool.core.duel.effects.Num
import com.kaiharimoto.mastertool.core.duel.effects.Op
import com.kaiharimoto.mastertool.core.duel.effects.Pending
import com.kaiharimoto.mastertool.core.duel.effects.Pick
import com.kaiharimoto.mastertool.core.duel.effects.Purpose
import com.kaiharimoto.mastertool.core.duel.effects.Rel
import com.kaiharimoto.mastertool.core.duel.effects.ScriptBook
import com.kaiharimoto.mastertool.core.duel.effects.Spot
import com.kaiharimoto.mastertool.core.duel.effects.Stat
import com.kaiharimoto.mastertool.core.duel.effects.Step
import com.kaiharimoto.mastertool.core.duel.effects.StepKind
import com.kaiharimoto.mastertool.core.duel.effects.catalog
import com.kaiharimoto.mastertool.core.duel.nameOf
import com.kaiharimoto.mastertool.core.duel.net.DuelHost
import com.kaiharimoto.mastertool.core.duel.text.AnswerChooser
import com.kaiharimoto.mastertool.core.duel.text.DuelNotation
import com.kaiharimoto.mastertool.core.duel.text.ShortcutAnswers
import com.kaiharimoto.mastertool.core.duel.text.ShortcutAsk
import com.kaiharimoto.mastertool.core.duel.text.ShortcutLine
import com.kaiharimoto.mastertool.core.duel.text.ShortcutWindow
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.layout.DuelLayout
import com.kaiharimoto.mastertool.core.layout.DuelLayouter
import com.kaiharimoto.mastertool.core.layout.DuelSpot
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.layout.Slot
import com.kaiharimoto.mastertool.core.parity.ParityDuelText.bits
import com.kaiharimoto.mastertool.core.parity.ParityDuelText.packed
import com.kaiharimoto.mastertool.core.parity.ParityDuelText.text
import com.kaiharimoto.mastertool.core.parity.ParityDuelVerbs.resultJson
import com.kaiharimoto.mastertool.core.parity.ParityEffects.decisionEl
import com.kaiharimoto.mastertool.core.parity.ParityEffects.fxEl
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
 * R7.3a, a card's written effect used at the table: what each card offers, a use made and asked back, the answers a line
 * gives, the chain resolved as written, and the words and the place of the window that asks. The tables are FxRef's, as the
 * effects engine's lanes lay them, and FxSamples' (the window's own pictures): every card is made up.
 */
internal object ParityDuelShortcuts {
    fun lanes(): List<ParityLane> = listOf(shortcuts(), window())

    private val T = ParityTables

    // ---- a table with written effects -----------------------------------------------------------------------------

    /** Made at a table after it was laid: the actions of one group, whose they are, and the engine's tags. */
    private class Group(val by: Int?, val actions: List<DuelAction>, val tags: List<FxTag?> = emptyList())

    private class Stage(
        val name: String,
        val spec: JsonObject,
        val base: DuelGame,
        val book: ScriptBook,
        val facts: FxFacts,
        val names: List<Pair<String, List<Int>>>,
        val groups: List<Group> = emptyList(),
        val networked: Boolean = false,
        val once: Boolean? = null,
        val verified: Boolean = false,
    ) {
        val catalog: DuelCatalog = facts.catalog()

        val game: DuelGame = groups.fold(base) { g, m ->
            val c = g.act(m.actions, m.by, fx = m.tags)
            check(c.ok) { "$name: ${c.problem}" }
            c.game
        }
        val state: DuelState get() = game.state

        private fun written() = Shortcuts.written(
            book, facts, verified = { code, effect -> verified && (code + effect.length) % 2 == 0 },
            names = { w -> names.firstOrNull { (n, _) -> n.equals(w.trim(), ignoreCase = true) }?.second.orEmpty() },
        )

        val shortcuts: Shortcuts = written().at(game, networked, once)
        /** The same at a table no duel's log was folded for. */
        val fresh: Shortcuts = written()

        fun then(name: String, vararg more: Group) = Stage(name, spec, base, book, facts, names, groups + more, networked, once, verified)
        fun with(name: String, networked: Boolean = false, once: Boolean? = null, verified: Boolean = false) = Stage(name, spec, base, book, facts, names, groups, networked, once, verified)

        fun uids(code: Int, seat: Int): List<Int> = state.cards.values.filter { it.owner == seat && book.canonical(it.code) == code }.map { it.uid }.sorted()

        /** The first Shortcut [seat] may use now, used with the first answers and left on the chain: its group. */
        fun move(seat: Int): Group {
            val sc = written().at(game, false, false)
            val r = state.cards.keys.filter { state.cards.getValue(it).controller == seat }.firstNotNullOfOrNull { u ->
                sc.options(state, seat, u).filter { it.legal }.map { sc.use(state, seat, u, it.effect, Chooser.FIRST) }.firstOrNull { it.ok && it.state!!.chain.size > state.chain.size }
            }
            checkNotNull(r) { "$name: nothing seat $seat may use" }
            return Group(seat, r.actions, r.tags)
        }

        fun input(into: kotlinx.serialization.json.JsonObjectBuilder) {
            into.put("table", spec)
            into.put("names", JsonArray(names.map { (n, codes) -> buildJsonObject { put("name", n); put("codes", T.ints(codes)) } }))
            into.put("groups", JsonArray(groups.map { m ->
                buildJsonObject {
                    put("by", m.by?.let { JsonPrimitive(it) } ?: JsonNull)
                    put("actions", JsonArray(m.actions.map { JsonPrimitive(ParityDuelText.actionText(it)) }))
                    put("tags", JsonArray(m.tags.map { t -> t?.let { JsonPrimitive(DuelCodec.json.encodeToString(FxTag.serializer(), it)) } ?: JsonNull }))
                }
            }))
            into.put("networked", networked)
            into.put("once", once?.let { JsonPrimitive(it) } ?: JsonNull)
            into.put("verified", verified)
        }
    }

    private fun of(l: ParityEffects.Laid): Stage {
        val (game, t) = l.make()
        return Stage(l.name, l.spec, game, t.book, t.facts, FxRef.cards.map { it.name to listOf(it.id.value) })
    }

    private fun sample(name: String, solo: Boolean, scripts: List<CardScript> = FxSamples.scripts): Stage {
        val g = FxSamples.game(solo)
        val spec = buildJsonObject {
            put("record", DuelCodec.encode(g.record()))
            put("scripts", T.words(scripts.map { FxCodec.encode(it) }))
            put("cards", JsonArray(FxSamples.cards.map { ParityEffects.cardInput(it) }))
        }
        // A duel read back begins where its log does: the same game, with nothing behind undo.
        val read = DuelGame.of(checkNotNull(DuelCodec.decode(DuelCodec.encode(g.record()))))
        val names = FxSamples.cards.map { it.name to listOf(it.id.value) } + listOf("Two of a Name" to listOf(FxSamples.VELL, FxSamples.ORU), "Twice Over" to listOf(FxSamples.ORU, FxSamples.ORU), "Nobody's Card" to listOf(900_000_599))
        return Stage(name, spec, read, ScriptBook.all(scripts, FxSamples.facts::canonical), FxSamples.facts, names)
    }

    private val samples by lazy { sample("the window's own table", solo = false).with("the window's own table", once = true, verified = true) }
    private val alone by lazy { sample("the window's own table, one player", solo = true) }
    /** A Spell whose one written effect applies on its own: nothing of it to use. */
    private val still by lazy {
        sample("a card whose effects only apply", solo = false, FxSamples.scripts.map { x -> if (x.card == FxSamples.TOLL) x.copy(effects = x.effects.map { it.copy(kind = Kind.CONTINUOUS) }) else x })
    }
    /** A Spell of one effect that asks which of two things it does. */
    private val either by lazy {
        val asks = listOf(Step(Op.Choose(listOf(listOf(Step(Op.Draw(1))), listOf(Step(Op.Lp(Rel.YOU, Num.Const(500))))), labels = listOf("Draw 1", "Gain 500"))))
        sample("a card whose one effect asks a choice", solo = true, FxSamples.scripts.map { x -> if (x.card == FxSamples.TOLL) x.copy(effects = x.effects.map { it.copy(does = asks) }) else x })
    }
    private val laid: List<Stage> by lazy { ParityEffects.tables.map { of(it) } + of(ParityEffects.full(7L)) }
    private fun laid(name: String) = laid.first { it.name == name }

    /**
     * Written cards out of their places: Herald under the other seat's control, a card of seat 0's set there, a token that
     * stands for Herald beside a plain one, a monster of the other seat's in an Extra Monster Zone, and Spells laid down.
     */
    private val strays: Stage by lazy {
        val u = FxSamples.U
        val monster = ZoneKind.MONSTER
        val set = CardPosition.FACE_DOWN_DEF
        val atk = CardPosition.FACE_UP_ATK
        samples.then(
            "written cards out of their places",
            Group(
                null,
                listOf(
                    DuelAction.Move(u.HERALD, Place.Zone(1, monster, 3), atk, "control"),
                    DuelAction.Move(u.ECHO_HAND, Place.Zone(0, monster, 4), set, "set"), DuelAction.Move(u.ECHO_HAND, Place.Zone(1, monster, 4), set, "control"),
                    DuelAction.Token(0, Place.Zone(0, monster, 2), atk, FxSamples.HERALD, "Vell Shade", 100, 100, null), DuelAction.Token(0, Place.Zone(0, monster, 1), atk, 0, "Example Token", 0, 0, null),
                    DuelAction.Move(u.SENTRY, Place.Zone(1, ZoneKind.EMZ, 0), atk, "special"),
                    DuelAction.Move(u.TOLL, Place.Zone(0, ZoneKind.SPELL, 1), CardPosition.FACE_DOWN_ATK, "set"), DuelAction.Move(u.GATE, Place.Zone(0, ZoneKind.FIELD, 0), atk, "place"),
                ),
            ),
        )
    }

    /** Chains: made by Shortcuts, by hand, and by both. */
    private val chains: List<Stage> by lazy {
        val theirs = laid("their turn")
        val one = theirs.then("a link made by a Shortcut", theirs.move(1))
        val denied = one.then("answered by a Shortcut", one.move(0))
        val full = laid("full")
        val flash = full.uids(FxRef.FLASH, 0).first()
        val plain = theirs.uids(FxRef.TINKER, 1).first()
        val byHand = listOf(DuelAction.Move(flash, Place.Zone(0, ZoneKind.SPELL, 2), CardPosition.FACE_UP_ATK, "activate"), DuelAction.ChainAdd(0, flash, targets = listOf(full.uids(FxRef.PAWN, 1).first())))
        val hand = full.then("a written card's link made by hand", Group(0, byHand))
        val bare = one.then("a hand-made link over a written one", Group(1, listOf(DuelAction.ChainAdd(1, plain, "made by hand"))))
        val blank = full.then("a link that names no card", Group(1, listOf(DuelAction.ChainAdd(1, null, "a made-up effect"))))
        val mixed = bare.then("a written link over a hand-made one", bare.move(0))
        listOf(
            one, denied, denied.then("two written links and one by hand", Group(1, listOf(DuelAction.ChainAdd(1, plain)))), hand, bare, blank, mixed,
            denied.with("answered by a Shortcut, networked", networked = true),
            full.then("a link tagged with an effect its card has not", Group(0, byHand, listOf(null, FxTag(flash, "e9", FxTag.ACTIVATE, link = 1)))),
            full.then("a card used up this turn", full.move(0)),
        )
    }

    // ---- how an answer is written -----------------------------------------------------------------------------------

    private fun sha(text: String): String = ParityJson.sha256(text.encodeToByteArray()).take(20)

    private fun fxText(fx: FxState?): JsonElement = if (fx == null) JsonNull else JsonPrimitive(sha(buildString { ParityEffects.canonical(ParityDuel.out(fxEl(fx)), this) }))

    private fun madeJson(st: Stage, seat: Int, r: ShortcutResult): JsonElement = buildJsonObject {
        if (r.actions.isNotEmpty()) put("do", T.actions(r.actions))
        r.problem?.let { put("no", it) }
        if (r.cancelled) put("cancelled", true)
        if (r.said.isNotEmpty()) put("said", r.said)
        r.note?.let { put("note", it) }
        r.state?.let { s -> put("chain", s.chain.size); put("lp", T.ints(s.seats.map { it.lp })) }
        if (r.fx != null) put("fx", fxText(r.fx))
        // Committed as one group: the whole log after it, and that the table is the one the use came to.
        val c = r.commit(st.game, seat, Provenance(by = Provenance.AI, aiSeat = seat), at = 5L)
        put("log", c.problem ?: if (c.game === st.game) "nothing" else sha(DuelCodec.encode(c.game.record())))
        if (r.ok) put("same", c.game.state == r.state)
        val v = r.verb()
        put("verb", T.ints(listOf(v.actions.size, v.fx.size, if (v.cancelled) 1 else 0)))
    }

    private fun stepJson(st: Stage, a: ShortcutAsking): JsonElement = when (val step = a.run(st.shortcuts, st.state, st.catalog)) {
        is ShortcutStep.Asking -> buildJsonObject {
            put("asks", decisionEl(step.decision)); put("asked", step.asked.size); put("which", step.which)
            put("placed", placedJson(a, step.asked))
        }
        is ShortcutStep.Done -> madeJson(st, a.seat, step.result)
        is ShortcutStep.Refused -> buildJsonObject { put("no", step.why) }
        ShortcutStep.Cancelled -> JsonPrimitive("cancelled")
    }

    // ---- what is asked of a table ---------------------------------------------------------------------------------

    private class Ask(val op: String, val seat: Int, val lines: List<JsonElement>, val answers: List<JsonElement>)

    private fun case(st: Stage, asks: List<Ask>) = ParityCase(
        st.name,
        buildJsonObject {
            put("op", "table"); st.input(this)
            put("asks", JsonArray(asks.map { a -> buildJsonObject { put("op", a.op); put("seat", a.seat); put("lines", JsonArray(a.lines)) } }))
        },
        JsonArray(asks.map { JsonArray(it.answers) }),
    )

    private fun askInto(a: ShortcutAsk, into: kotlinx.serialization.json.JsonObjectBuilder) {
        when (a) {
            is ShortcutAsk.Use -> { into.put("uid", a.uid); a.effect?.let { into.put("effect", it) }; if (!a.answers.isEmpty) into.put("answers", ParityDuelText.answersJson(a.answers)) }
            is ShortcutAsk.Resolve -> { into.put("all", a.all); if (!a.answers.isEmpty) into.put("answers", ParityDuelText.answersJson(a.answers)) }
        }
    }

    private fun givenJson(given: List<Given>): JsonArray = JsonArray(given.map { g ->
        when (g) {
            is Given.Pick -> T.ints(g.answer)
            is Given.Name -> JsonPrimitive(g.code)
        }
    })

    /** What each card of a seat's offers, and whether it plays itself. */
    private fun menu(st: Stage, seat: Int, fresh: Boolean = false): Ask {
        val sc = if (fresh) st.fresh else st.shortcuts
        val s = st.state
        // Each card once by what it is and where it lies: copies side by side offer the same.
        val uids = s.cards.values.distinctBy { c -> listOf(c.code, c.owner, c.controller, c.faceUp, c.token, s.placeOf(c.uid).let { p -> when (p) { is Place.Zone -> p.kind; is Place.Pile -> p.kind; else -> null } }) }.map { it.uid } + 9_999
        fun one(u: Int): JsonElement {
            val o = sc.options(s, seat, u)
            val plays = listOf<(Int) -> Boolean>({ true }, { false }, { it % 2 == 1 })
            return JsonArray(
                listOf(
                    JsonPrimitive(sc.has(s, seat, u)),
                    JsonPrimitive(plays.joinToString("") { p -> if (sc.playsItself(s, seat, u, st.catalog, p)) "1" else "0" }),
                    T.words(listOf(DuelVerbs.defaultWith(s, seat, u, st.catalog, sc, null).name, DuelVerbs.defaultWith(s, seat, u, st.catalog, sc) { true }.name, DuelVerbs.defaultWith(s, seat, u, st.catalog, null) { true }.name)),
                    JsonPrimitive(DuelVerbs.offered(s, seat, u, st.catalog, sc).take(3).joinToString(" ") { it.name }),
                ) + o.map { x -> JsonArray(listOf(JsonPrimitive(x.uid), JsonPrimitive(x.effect), JsonPrimitive(x.label), JsonPrimitive(x.legal), text(x.why), JsonPrimitive(x.verified), JsonPrimitive(x.needs), JsonPrimitive(x.words))) },
            )
        }
        return Ask(if (fresh) "fresh" else "menu", seat, uids.map { JsonPrimitive(it) }, uids.map { one(it) })
    }

    // ---- a use walked to its end -----------------------------------------------------------------------------------

    /** A use asked for step by step: each question that stood and the answer given it, and how it ended. */
    private class Walk(val ask: ShortcutAsk, val seat: Int, val given: List<Given>, val asked: List<Decision>, val steps: List<ShortcutStep.Asking>)

    private fun walk(st: Stage, seat: Int, ask: ShortcutAsk, seed: Long, named: Boolean = false): Walk {
        val r = DuelRandom.forEntry(seed, 0)
        var a = ShortcutAsking(ask, seat)
        val steps = mutableListOf<ShortcutStep.Asking>()
        while (steps.size < 14) {
            val step = a.run(st.shortcuts, st.state, st.catalog) as? ShortcutStep.Asking ?: break
            steps += step
            val d = step.decision
            a = if (d is Decision.Declare && d.open && (named || r.nextInt(2) == 0)) a.named(st.names[r.nextInt(st.names.size)].second.first())
            else a.answer(
                when (d) {
                    is Decision.Cards -> d.among.indices.shuffled(r).take(r.nextInt(d.min, minOf(d.max, d.among.size) + 1))
                    is Decision.Zone -> listOf(r.nextInt(d.among.size))
                    is Decision.Position -> listOf(r.nextInt(d.among.size))
                    is Decision.Order -> d.triggers.indices.shuffled(r)
                    is Decision.YesNo -> listOf(if (r.nextInt(4) == 0) 0 else 1)
                    is Decision.Option -> listOf(r.nextInt(d.among.size))
                    is Decision.Declare -> listOf(r.nextInt(d.among.size))
                },
            )
        }
        return Walk(ask, seat, a.given, steps.map { it.decision }, steps)
    }

    /** The first of [walks] that declares a name walked again by a card of the pool, and the first asked an option inside its effect, by no effect named. */
    private fun again(st: Stage, seat: Int, walks: List<Walk>): List<Walk> =
        walks.filter { w -> w.asked.any { it is Decision.Declare && it.open } }.take(1).map { walk(st, seat, it.ask, 7L, named = true) } +
            walks.filter { w -> w.asked.any { it is Decision.Option && it.effect != null } }.take(1).mapNotNull { w -> (w.ask as? ShortcutAsk.Use)?.let { walk(st, seat, it.copy(effect = null), 7L) } }

    /** Every use a seat may make now: each card by what it is, each of its effects, and by none when more than one is legal. */
    private fun uses(st: Stage, seat: Int): List<ShortcutAsk.Use> {
        val s = st.state
        val cards = s.cards.values.distinctBy { c -> listOf(st.book.canonical(c.code), s.placeOf(c.uid).let { p -> when (p) { is Place.Zone -> p.kind; is Place.Pile -> p.kind; else -> null } }) }
        return cards.flatMap { c ->
            val legal = st.shortcuts.options(s, seat, c.uid).filter { it.legal }
            legal.map { ShortcutAsk.Use(c.uid, it.effect, ShortcutAnswers()) } + if (legal.size > 1) listOf(ShortcutAsk.Use(c.uid, null, ShortcutAnswers())) else emptyList()
        }
    }

    /** The words that answer [w] as it was answered: by coordinate, or by name where [named]; [loud] says them otherwise. */
    private fun said(st: Stage, w: Walk, named: Boolean, loud: Boolean = false): ShortcutAnswers {
        val s = st.state
        val pick = mutableListOf<String>(); val target = mutableListOf<String>(); val zone = mutableListOf<String>()
        val option = mutableListOf<String>(); val declare = mutableListOf<String>(); val pos = mutableListOf<String>(); var order = emptyList<Int>()
        w.asked.forEachIndexed { i, d ->
            val g = w.given.getOrNull(i) ?: return@forEachIndexed
            if (g is Given.Name) { declare += st.names.first { g.code in it.second }.first; return@forEachIndexed }
            val a = (g as Given.Pick).answer
            when (d) {
                is Decision.Cards -> a.forEach { k ->
                    val u = d.among[k]
                    val coord = DuelNotation.coordOf(s, u, w.seat)
                    val word = if (named || coord == null) st.catalog.nameOf(s.cards.getValue(u)) else coord
                    (if (d.purpose == Purpose.TARGET) target else pick) += if (loud) word.uppercase() else word
                }
                is Decision.Zone -> zone += DuelNotation.slotCoord(d.among[a.single()], w.seat).orEmpty().let { if (loud) it.uppercase() else it }
                is Decision.Position -> pos += AnswerChooser.positionWord(d.among[a.single()]).let { p -> if (!loud) p else if (p == "atk") " Attack " else if (p == "def") "Defence" else "face-down" }
                is Decision.Order -> order = a.map { it + 1 }
                is Decision.YesNo -> option += if (a.single() == 1) (if (loud) "Y" else "yes") else if (loud) "0" else "no"
                is Decision.Option -> option += if (loud) "${a.single() + 1}" else d.among[a.single()]
                is Decision.Declare -> declare += d.among[a.single()].let { if (loud) " ${it.lowercase()} " else it }
            }
        }
        return ShortcutAnswers(pick, target, zone, option, declare, order, pos)
    }

    private fun ShortcutAsk.with(a: ShortcutAnswers): ShortcutAsk = when (this) {
        is ShortcutAsk.Use -> copy(answers = a)
        is ShortcutAsk.Resolve -> copy(answers = a)
    }

    /** The lines that say a walk: as it went, and gone wrong. [k] turns which mistakes a walk is given. What a line leaves open is asked back, given its first answer, or given up. */
    private fun tries(st: Stage, w: Walk, k: Int): List<Pair<ShortcutAnswers, Boolean?>> {
        val plain = said(st, w, named = false)
        val names = said(st, w, named = true)
        val loud = said(st, w, named = k % 2 == 0, loud = true)
        val short = plain.copy(pick = plain.pick.dropLast(1), target = plain.target.dropLast(if (plain.pick.isEmpty()) 1 else 0), option = plain.option.drop(1), pos = plain.pos.dropLast(1), zone = if (k % 2 == 0) plain.zone else plain.zone.drop(1))
        val vague = names.copy(pick = names.pick.map { it.substringBefore(' ') }, target = names.target.map { it.substringBefore(' ') }, declare = names.declare.map { it.take(1) })
        val lost = plain.copy(pick = listOf("zzz") + plain.pick.reversed(), target = plain.target.reversed() + "om9", zone = listOf("m9") + plain.zone.reversed(), pos = listOf("sideways") + plain.pos, option = listOf("77") + plain.option)
        val wrong = listOf(
            listOf(short to false, short to true), listOf(vague to false, vague to true), listOf(lost to false, lost.copy(pos = plain.pos) to true),
            listOf(ShortcutAnswers(option = listOf("no")) to true, names.copy(zone = plain.zone + "s1", pos = listOf("def") + names.pos) to false),
        )
        // No answer: a name without its first letter, and the first letters of its words.
        val inside = names.copy(pick = names.pick.map { it.drop(1) }, target = names.target.map { it.drop(1) })
        val letters = names.copy(pick = names.pick.map { n -> n.split(' ').joinToString("") { it.take(1) } }, target = names.target.map { n -> n.split(' ').joinToString("") { it.take(1) } })
        val parts = if (k % 3 == 0) listOf(inside to false, letters to false) else emptyList()
        return (listOf(plain to false, names to false, loud to false) + parts + wrong[k % wrong.size] + if (k % 2 == 0) listOf(short to null) else emptyList()).distinct()
    }

    private fun asking(st: Stage, walks: List<Walk>, seat: Int): Ask {
        // The end of each walk, and one question on the way to it.
        val lines = walks.flatMapIndexed { i, w ->
            val cut = if (w.given.isEmpty()) 0 else (i * 5 + 1) % w.given.size
            listOf(w.given, w.given.take(cut)).distinct().map { ShortcutAsking(w.ask, seat, it) }
        } + walks.take(4).flatMapIndexed { i, w ->
            // Typed answers first, then the window's; an answer out of the list, and a name where an index was asked.
            val a = said(st, w, named = false)
            listOf(
                ShortcutAsking(w.ask.with(a.copy(zone = emptyList(), pos = emptyList())), seat, if (i % 2 == 0) emptyList() else listOf(Given.Pick(listOf(0)))),
                ShortcutAsking(w.ask, seat, listOf(Given.Pick(listOf(99)))), ShortcutAsking(w.ask, seat, listOf(Given.Name(w.seat))),
                // Every answer typed, and a typed word nothing asks for beside the window's own.
                ShortcutAsking(w.ask.with(a), seat), ShortcutAsking(w.ask.with(ShortcutAnswers(order = listOf(9))), seat, w.given),
            )
        } + walks.drop(4).filter { w -> w.given.any { it is Given.Name } }.take(2).map { w -> ShortcutAsking(w.ask.with(ShortcutAnswers(order = listOf(9))), seat, w.given) }
        return Ask("asking", seat, lines.map { a -> buildJsonObject { askInto(a.ask, this); put("given", givenJson(a.given)) } }, lines.map { a -> JsonArray(listOf(stepJson(st, a), JsonPrimitive(a.uid), a.back()?.let { givenJson(it.given) } ?: JsonNull)) })
    }

    private fun answered(st: Stage, walks: List<Walk>, seat: Int, from: Int): Ask {
        val lines = walks.mapIndexed { i, w -> w to tries(st, w, i + from) }
        return Ask(
            "answered", seat,
            lines.map { (w, ts) -> buildJsonObject { askInto(w.ask, this); put("tries", JsonArray(ts.map { (a, first) -> buildJsonObject { put("answers", ParityDuelText.answersJson(a)); if (first == true) put("first", true); if (first == null) put("cancel", true) } })) } },
            lines.map { (w, ts) -> packed(ts.map { (a, first) -> madeJson(st, seat, ShortcutLine.answered(w.ask.with(a), st.shortcuts, st.state, seat, st.catalog, 0L, when (first) { true -> Chooser.FIRST; false -> null; null -> Chooser { Chooser.CANCEL } })) }) },
        )
    }

    /** Uses that cannot be made, by every word a line may name an effect with; and the verb itself. */
    private fun refused(st: Stage, seat: Int, words: List<Pair<Int, String?>>): Ask = Ask(
        "use", seat,
        words.map { (u, e) -> buildJsonObject { put("uid", u); e?.let { put("effect", it) } } },
        words.map { (u, e) ->
            packed(
                listOf(
                    madeJson(st, seat, st.shortcuts.use(st.state, seat, u, e, Chooser.FIRST)),
                    madeJson(st, seat, st.shortcuts.use(st.state, seat, u, e, Chooser { Chooser.CANCEL })),
                ) + resultJson(DuelVerbs.actions(st.state, seat, u, DuelVerb.SHORTCUT, st.catalog, shortcuts = st.shortcuts, effect = e, chooser = Chooser.FIRST)) +
                    resultJson(DuelVerbs.actions(st.state, seat, u, DuelVerb.SHORTCUT, st.catalog, shortcuts = st.shortcuts, effect = e)),
            )
        },
    )

    /** The chain resolved, by the Shortcuts of the duel in play or by those no log was folded for. */
    private fun resolving(st: Stage, seat: Int, fresh: Boolean = false): Ask {
        val lines = listOf(false to true, false to false, true to true, true to false)
        val sc = if (fresh) st.fresh else st.shortcuts
        return Ask(
            if (fresh) "resolve fresh" else "resolve", seat,
            lines.map { (all, first) -> buildJsonObject { put("all", all); put("first", first) } },
            lines.map { (all, first) -> madeJson(st, seat, sc.resolve(st.state, seat, st.catalog, if (first) Chooser.FIRST else Chooser { Chooser.CANCEL }, all)) },
        )
    }

    /** What a use may come to, made up in every mix: whether it is one, what the duel says of it committed, and the verb. */
    private fun results(st: Stage, seat: Int): Ask {
        val moves = listOf(DuelAction.Lp(0, delta = -100), DuelAction.Lp(1, delta = 5))
        val gone = listOf(DuelAction.Move(9_999, Place.Pile(0, PileKind.GY)))
        val all = listOf(
            ShortcutResult(moves, listOf(null, null)), ShortcutResult(moves, listOf(null, null), problem = "not now"), ShortcutResult(moves, listOf(null, null), cancelled = true), ShortcutResult(moves, problem = "both", cancelled = true),
            ShortcutResult(), ShortcutResult(problem = "nothing for it"), ShortcutResult(cancelled = true), ShortcutResult(problem = "given up", cancelled = true), ShortcutResult(gone, listOf(null)), ShortcutResult(moves, listOf(FxTag(1, "e1", FxTag.RESOLVE)), said = "Made up", note = "It waits"),
        )
        return Ask(
            "results", seat,
            all.map { r -> buildJsonObject {
                put("actions", JsonArray(r.actions.map { JsonPrimitive(ParityDuelText.actionText(it)) })); put("tags", JsonArray(r.tags.map { t -> t?.let { JsonPrimitive(DuelCodec.json.encodeToString(FxTag.serializer(), it)) } ?: JsonNull }))
                r.problem?.let { put("no", it) }; if (r.cancelled) put("cancelled", true); put("said", r.said); r.note?.let { put("note", it) }
            } },
            all.map { r -> JsonArray(listOf(JsonPrimitive(r.ok), madeJson(st, seat, r))) },
        )
    }

    /** The cards placed on the way to a question, read off the answers: which card, where, and how once it is known. */
    private fun placings(): ParityCase {
        val atk = CardPosition.FACE_UP_ATK
        val def = CardPosition.FACE_UP_DEF
        fun zone(card: Int?, vararg at: Int, how: List<CardPosition> = listOf(atk, def)) = Decision.Zone(at.map { Place.Zone(0, ZoneKind.MONSTER, it) }, card, how)
        fun position(card: Int) = Decision.Position(card, listOf(atk, def))
        fun g(vararg a: Int): Given = Given.Pick(a.toList())
        val lines: List<Pair<List<Decision>, List<Given>>> = listOf(
            listOf(zone(7, 2, 3), position(7)) to listOf(g(0), g(1)), listOf(zone(7, 2, 3)) to listOf(g(1)), listOf(zone(7, 1, 2), zone(8, 3, 4), position(7), position(8)) to listOf(g(0), g(1), g(1), g(0)),
            listOf(zone(7, 1), zone(7, 3), position(7)) to listOf(g(0), g(0), g(1)), listOf(zone(7, 1, how = listOf(def)), position(7)) to listOf(g(0), g(0)), listOf(zone(7, 1, how = listOf(def)), position(8)) to listOf(g(0), g(0)), listOf(zone(null, 1), position(7)) to listOf(g(0), g(0)),
            listOf(zone(7, 1, how = emptyList()), Decision.YesNo("again"), position(7)) to listOf(g(0), g(1), g(0)), listOf(zone(7, 1, 2), position(7)) to listOf(g(2), g(0)), listOf(zone(7, 1, 2), position(7)) to listOf(g(-1), g(0)), listOf(zone(7, 1, 2), position(7)) to listOf(g(0), g(2)),
            listOf(zone(7, 1, 2), position(7)) to listOf(g(0, 1), g(0)), listOf(zone(7, 1, 2), position(7)) to listOf(g(0), g(0, 1)), listOf(zone(7, 1, 2), position(7)) to listOf(Given.Name(0), g(0)), listOf(zone(7, 1, 2), position(7)) to listOf(g(0)), listOf(zone(7, 1, 2)) to listOf(g(0), g(1)), listOf(position(7), zone(7, 1)) to listOf(g(1), g(0)),
        )
        return ParityCase(
            "the cards placed on the way",
            buildJsonObject { put("op", "placed"); put("lines", JsonArray(lines.map { (ds, gs) -> buildJsonObject { put("asked", JsonArray(ds.map { decisionEl(it) })); put("given", givenJson(gs)) } })) },
            JsonArray(lines.map { (ds, gs) -> placedJson(ShortcutAsking(ShortcutAsk.Use(7, null, ShortcutAnswers()), 0, gs), ds) }),
        )
    }

    private fun placedJson(a: ShortcutAsking, asked: List<Decision>): JsonArray =
        JsonArray(a.placed(asked).map { p -> JsonArray(listOf(p.card?.let { JsonPrimitive(it) } ?: JsonNull, JsonPrimitive(ParityDuel.placeWord(p.zone)), text(p.position?.name))) })

    private fun links(st: Stage): Ask {
        val n = (0..st.state.chain.size + 1).toList()
        return Ask("written", 0, n.map { JsonPrimitive(it) }, n.map { JsonPrimitive(st.shortcuts.written(st.state, it)) })
    }

    private fun after(st: Stage, seat: Int, lists: List<List<DuelAction>>): Ask = Ask(
        "after", seat,
        lists.map { l -> JsonArray(l.map { JsonPrimitive(ParityDuelText.actionText(it)) }) },
        lists.map { l ->
            val made = st.shortcuts.byHand(st.state, st.shortcuts.table(st.state).fx, l, seat)
            JsonArray(listOf(made?.first?.let { JsonPrimitive(sha(DuelCodec.json.encodeToString(DuelState.serializer(), it))) } ?: JsonNull, fxText(made?.second), fxText(st.shortcuts.after(st.state, l, seat).fx), fxText(st.fresh.after(st.state, l, null).fx)))
        },
    )

    // ---- the answers read against made-up choices ------------------------------------------------------------------

    /** A choice put to a chooser, or settled without it ([told]). */
    private class Put(val d: Decision, val told: List<Int>? = null)

    private fun putsJson(puts: List<Put>): JsonArray = JsonArray(puts.map { p -> buildJsonObject { put("d", decisionEl(p.d)); p.told?.let { put("told", T.ints(it)) } } })

    /** Each choice put in turn, a name asked for first as the engine asks: what was answered, and the question left. */
    private fun putTo(c: Chooser, puts: List<Put>): List<JsonElement> = puts.map { p ->
        if (p.told != null) { c.told(p.d, p.told); JsonPrimitive("told") }
        else (p.d as? Decision.Declare)?.let { c.name(it) }?.let { JsonPrimitive(it) } ?: T.ints(c.choose(p.d))
    }

    private fun chooser(st: Stage, seat: Int, secret: Long, lines: List<Triple<ShortcutAnswers, List<Put>, Boolean>>): Ask = Ask(
        "chooser", seat,
        lines.map { (a, puts, first) -> buildJsonObject { put("answers", ParityDuelText.answersJson(a)); put("puts", putsJson(puts)); put("secret", secret); if (first) put("first", true) } },
        lines.map { (a, puts, first) ->
            val c = AnswerChooser(a, st.state, seat, st.catalog, secret, if (first) Chooser.FIRST else null) { w -> st.names.firstOrNull { it.first.equals(w, ignoreCase = true) }?.second.orEmpty() }
            JsonArray(putTo(c, puts) + text(c.question))
        },
    )

    private fun chooserLines(st: Stage): List<Triple<ShortcutAnswers, List<Put>, Boolean>> {
        val u = FxSamples.U
        fun cards(vararg among: Int, min: Int = 1, max: Int = 1, purpose: Purpose = Purpose.SEND) = Decision.Cards("Send \u00b7 Toll", among.toList(), min, max, purpose)
        fun m(i: Int, seat: Int = 0, kind: ZoneKind = ZoneKind.MONSTER) = Place.Zone(seat, kind, i)
        val atk = CardPosition.FACE_UP_ATK
        val def = CardPosition.FACE_UP_DEF
        val set = CardPosition.FACE_DOWN_DEF
        val zones = Decision.Zone(listOf(m(0), m(1), m(2), m(0, 1), m(0, kind = ZoneKind.EMZ)), u.VELL_HAND, listOf(atk, def))
        val fixed = Decision.Zone(listOf(m(1), m(2)), u.VELL_HAND, listOf(def))
        val spells = Decision.Zone(listOf(m(0, kind = ZoneKind.SPELL), m(1, kind = ZoneKind.SPELL), m(0, kind = ZoneKind.FIELD)), u.TOLL, listOf(atk))
        val position = Decision.Position(u.VELL_HAND, listOf(atk, def))
        val turned = Decision.Position(u.VELL_HAND, listOf(atk, def, set))
        val names = Decision.Declare(DeclareKind.NAME, listOf("Gatekeeper Vell", "Gatekeeper Oru", "Thornveil Sentry"), open = true)
        val types = Decision.Declare(DeclareKind.TYPE, listOf("Warrior", "Winged Beast", "Wyrm", "Water Wyrm"))
        val option = Decision.Option(listOf("Draw 1", "Gain 1000 LP", "Draw 2", "Gain 1000 LP"), FxSource(u.HERALD, "e1", "Call"))
        val yes = Decision.YesNo("use Gatekeeper Echo's Draw", by = 0)
        fun pending(uid: Int) = Pending(uid, FxSamples.ECHO, "e1", 0, false, FxEvent(Event.SENT_TO_GY, uid, 0))
        val order = Decision.Order(listOf(pending(u.ECHO_DECK_1), pending(u.SENTRY), pending(1 + DuelState.SEAT_UIDS + 4), pending(9_999)))
        val herald = cards(u.HERALD, u.VELL_HAND, u.ECHO_HAND, u.VELL_GY, u.ORU_BANISHED, u.ORU_DECK, u.VELL_DECK, max = 3)
        val theirs = cards(u.SENTRY, u.WARDEN, u.SENTRY_GY, u.WARDEN_BANISHED, 1 + DuelState.SEAT_UIDS + 4, purpose = Purpose.TARGET, max = 2)
        fun a(pick: String = "", target: String = "", zone: String = "", option: String = "", declare: String = "", order: List<Int> = emptyList(), pos: String = ""): ShortcutAnswers {
            fun w(s: String) = if (s.isEmpty()) emptyList() else s.split('|')
            return ShortcutAnswers(w(pick), w(target), w(zone), w(option), w(declare), order, w(pos))
        }
        fun ask(answers: ShortcutAnswers, vararg d: Any, first: Boolean = false) = Triple(answers, d.map { if (it is Put) it else Put(it as Decision) }, first)
        return listOf(
            ask(a(), herald, theirs, zones, position, yes, option, types, names, order, cards(u.HERALD, u.VELL_HAND, min = 2, max = 2), cards(u.HERALD, 9_999, min = 0, max = 2)),
            ask(a(pick = "gy1"), herald), ask(a(pick = "GY1|h1|vell"), herald, herald), ask(a(pick = "vell"), herald), ask(a(pick = "vell|vell|vell|vell"), herald, herald),
            ask(a(pick = "gatekeeper"), herald), ask(a(pick = "gatekeeper"), herald, first = true), ask(a(pick = "gatekeeper o"), herald), ask(a(pick = "oru|gatekeeper vell|echo|herald"), herald),
            ask(a(pick = "m1|h2|m9|gy9|ban1"), herald), ask(a(pick = "m9|gy9"), herald), ask(a(pick = "dk"), herald), ask(a(pick = "dk1|dk3"), herald),
            ask(a(target = "om1|sentry"), theirs, theirs), ask(a(target = "sentry|warden", pick = "warden"), theirs, theirs), ask(a(pick = "om2"), theirs), ask(a(target = "thornveil"), theirs), ask(a(target = "om2", pick = "vell"), herald, theirs, herald),
            ask(a(target = "oban1|ogy1|om1"), theirs, theirs), ask(a(target = "odk1"), theirs), ask(a(pick = "oru"), cards(u.ORU_DECK, u.ORU_BANISHED), cards(u.ORU_DECK, u.ORU_BANISHED)),
            ask(a(zone = "m3"), zones), ask(a(zone = "M2|e1|om1"), zones, zones, zones, zones), ask(a(zone = "s1|m3"), zones, spells), ask(a(zone = "fz"), spells), ask(a(zone = "m9|"), zones),
            ask(a(zone = "m3", pos = "def"), zones, position), ask(a(zone = "m3", pos = "sideways|atk"), zones, position, position), ask(a(zone = "m2", pos = "def|atk"), fixed, position), ask(a(zone = "m2", pos = "atk|def"), fixed, position, position),
            ask(a(zone = "m3|m2", pos = "def|atk"), zones, zones, position), ask(a(zone = "s1", pos = "def"), spells, position), ask(a(zone = "e1", pos = "set"), zones, position), ask(a(pos = "set|def"), turned, turned), ask(a(pos = " FD |defence|Attack|a|d|facedown"), turned, turned, turned, turned, turned, turned),
            ask(a(zone = "m3", pos = "def|atk"), Put(zones, listOf(2)), position, position), ask(a(zone = "m2", pos = "def|atk"), Put(fixed, listOf(0)), position), ask(a(zone = "m2", pos = "atk"), Put(fixed, listOf(0)), position), ask(a(zone = "m3"), Put(zones, listOf(0)), zones), ask(a(zone = "m1|m3"), Put(zones, listOf(0)), zones),
            ask(a(zone = "m3", pos = "def|atk"), Put(zones, listOf(2)), Put(position, listOf(1)), position), ask(a(pos = "def|atk"), Put(position, listOf(1)), position), ask(a(pos = "atk|def"), Put(position, listOf(1)), position), ask(a(zone = "m1", pos = "atk"), Put(zones, listOf(0, 1)), Put(zones, listOf(9)), Put(position, listOf(7)), zones, position),
            ask(a(pick = "vell|echo"), Put(cards(u.VELL_HAND, u.VELL_GY), listOf(0)), herald), ask(a(pick = "echo|vell"), Put(cards(u.ECHO_HAND, u.VELL_GY, max = 2), listOf(1, 0, 5)), herald), ask(a(target = "sentry", pick = "sentry|vell"), Put(theirs, listOf(0)), theirs, herald), ask(a(pick = "om1|vell"), Put(theirs, listOf(0)), herald),
            ask(a(pick = "h1"), Put(cards(u.VELL_HAND), listOf(0)), herald), ask(a(option = "yes"), Put(yes, listOf(1)), yes), ask(a(target = "odk1|om1"), Put(cards(1 + DuelState.SEAT_UIDS + 4, purpose = Purpose.TARGET), listOf(0)), theirs),
            ask(a(option = "yes|no|1|0|Y|N|maybe"), yes, yes, yes, yes, yes, yes, yes), ask(a(option = "maybe|no"), yes, option), ask(a(option = "2"), option), ask(a(option = "0"), option), ask(a(option = "5"), option), ask(a(option = "draw 1"), option), ask(a(option = "draw"), option), ask(a(option = "gain"), option), ask(a(option = "gain 1000 lp"), option), ask(a(option = "draw|2|zzz"), option, option), ask(a(option = "draw"), option, first = true),
            ask(a(declare = "Warrior"), types), ask(a(declare = "wyrm"), types), ask(a(declare = "w"), types), ask(a(declare = "winged"), types), ask(a(declare = "wat|wing"), types, types), ask(a(declare = "zzz"), types), ask(a(declare = " warrior "), types),
            ask(a(declare = "Gatekeeper Vell"), names), ask(a(declare = "vell"), names), ask(a(declare = "Gatekeeper Colossus"), names, names), ask(a(declare = "two of a name"), names), ask(a(declare = "Two of a Name"), names, first = true), ask(a(declare = " gatekeeper gate "), names), ask(a(declare = "nobody's card|Gatekeeper Oru"), names, names),
            ask(a(declare = "zzz|Gatekeeper Oru"), names), ask(a(declare = "Gatekeeper Gate"), types), ask(a(), names.copy(among = emptyList())), ask(a(), types.copy(among = (1..30).map { "Kind $it" })), ask(a(), types.copy(among = (1..24).map { "Kind $it" })), ask(a(), names.copy(among = (1..25).map { "Kind $it" })),
            ask(a(order = listOf(2, 1)), order.copy(triggers = order.triggers.take(2))), ask(a(order = listOf(4, 3, 2, 1)), order, order), ask(a(order = listOf(1)), order), ask(a(order = listOf(0, 1)), order.copy(triggers = order.triggers.take(2))), ask(a(order = listOf(Int.MIN_VALUE, 1)), order.copy(triggers = order.triggers.take(2)), first = true),
            // A position said for a zone it cannot be had in stays with that zone; a fixed one is spent only where it is said.
            ask(a(zone = "e1", pos = "set|def"), zones, position), ask(a(zone = "m3", pos = "set|def"), zones, position), ask(a(zone = "m2", pos = "def|atk"), fixed, position, position), ask(a(zone = "s1", pos = "set|def"), spells, position),
            // A name that could be two stops the choice, however clear the next; a word is spent by the card it names.
            ask(a(pick = "gatekeeper|echo"), herald), ask(a(pick = "echo|gatekeeper"), herald), ask(a(pick = "echo|vell"), Put(cards(u.VELL_HAND), listOf(0)), herald), ask(a(pick = "gatekeeper|vell"), Put(cards(u.VELL_HAND), listOf(0)), herald), ask(a(pick = "vell|echo"), Put(cards(9_999, u.VELL_HAND), listOf(0)), herald),
            // Numbers and words that are both: past the list a number is looked for among its words.
            ask(a(option = "7"), option.copy(among = listOf("7", "8", "9 lives"))), ask(a(option = "9"), option.copy(among = listOf("7", "8", "9 lives"))), ask(a(option = "3"), option.copy(among = listOf("x", "3"))), ask(a(option = "4"), option.copy(among = listOf("x", "3", "y"))),
            ask(a(option = "1000"), option), ask(a(option = "lp"), option.copy(among = listOf("Gain LP", "LP lost", "Take LP"))), ask(a(option = "lp"), option.copy(among = listOf("LP lost", "Take LP", "lp LOST"))), ask(a(option = "take"), option.copy(among = listOf("Take LP", "TAKE lp"))), ask(a(option = "gn"), option.copy(among = listOf("Gain Now", "x"))),
            ask(a(declare = "wyrm"), types.copy(among = listOf("Wyrm", "WYRM", "wyrm"))), ask(a(declare = "twice over"), names), ask(a(declare = "Twice Over|vell"), names, types),
            ask(a(pick = "gatekeeper", target = "gatekeeper"), theirs, herald, yes), ask(a(pick = "gatekeeper vell of the gate"), herald), ask(a(pick = "vell"), herald, first = true), ask(a(pick = ""), herald),
        )
    }

    /** Names at a table where a token's own name begins with a word that only ends another's, and a card lies unseen. */
    private fun strayLines(st: Stage): List<Triple<ShortcutAnswers, List<Put>, Boolean>> {
        val u = FxSamples.U
        val tokens = st.state.cards.values.filter { it.token }.map { it.uid }
        fun cards(among: List<Int>, max: Int = 1) = Decision.Cards("Send \u00b7 Toll", among, 1, max, Purpose.SEND)
        fun line(pick: String, vararg d: Put) = Triple(ShortcutAnswers(pick = pick.split('|')), d.toList(), false)
        val shade = tokens.first { st.state.cards.getValue(it).code != 0 }
        return listOf(
            line("vell", Put(cards(listOf(u.VELL_GY, shade, u.VELL_DECK)))), line("vell", Put(cards(listOf(shade, u.VELL_GY)))), line("shade", Put(cards(tokens))), line("token|vell", Put(cards(tokens, max = 2))),
            line("echo", Put(cards(listOf(u.ECHO_HAND, u.ECHO_DECK_1)))), line("echo", Put(cards(listOf(u.ECHO_HAND)))), line("om5|echo", Put(cards(listOf(u.ECHO_DECK_1, u.ECHO_HAND), max = 2))), line("echo|toll", Put(cards(listOf(u.ECHO_HAND)), listOf(0)), Put(cards(listOf(u.ECHO_DECK_2, u.TOLL)))),
            line("e1|om4", Put(cards(listOf(u.SENTRY, u.HERALD), max = 2))),
        )
    }

    /** The window's answers put in turn, a name where one is asked and where one is not. */
    private fun replays(): ParityCase {
        val open = Decision.Declare(DeclareKind.NAME, listOf("Gatekeeper Vell"), open = true)
        val yes = Decision.YesNo("use it")
        val closed = open.copy(open = false)
        val lines = listOf(
            emptyList<Given>() to listOf(yes, yes), listOf(Given.Pick(listOf(1))) to listOf(yes, yes, yes), listOf(Given.Name(7), Given.Pick(listOf(0))) to listOf(open, yes, open), listOf(Given.Name(7)) to listOf(yes, open), listOf(Given.Name(7)) to listOf(closed),
            emptyList<Given>() to listOf(yes, open), emptyList<Given>() to listOf(open, yes), listOf(Given.Pick(listOf(0)), Given.Name(7)) to listOf(open, open, yes), listOf(Given.Pick(emptyList()), Given.Pick(listOf(3, 1))) to listOf(open, closed, open, open),
        )
        return ParityCase(
            "answers replayed",
            buildJsonObject { put("op", "replay"); put("lines", JsonArray(lines.map { (g, ds) -> buildJsonObject { put("given", givenJson(g)); put("puts", putsJson(ds.map { Put(it) })) } })) },
            JsonArray(lines.map { (g, ds) ->
                val c = ReplayChooser(g)
                val answers = putTo(c, ds.map { Put(it) })
                JsonArray(answers + JsonPrimitive(c.asked.size) + (c.question?.let { decisionEl(it) } ?: JsonNull))
            }),
        )
    }

    // ---- an effect's name, and a line's answers --------------------------------------------------------------------

    private fun named(id: String, label: String = "") = Effect(id, label, Kind.IGNITION)
    private val lists = listOf(
        listOf(named("e1", "Search"), named("e2", "Send"), named("e3"), named("e4", "Search the Deck")), listOf(named("e2"), named("e1"), named("x")), listOf(named("e10", " "), named("e1", "Effect 10"), named("eel", "e1"), named("e", "Two")),
        listOf(named("E5", "Effect 5"), named("e5", "5")), listOf(named("e99999999999", "")), emptyList(),
        listOf(named("e1", "Twice"), named("e2", "twice"), named("e3", "Once")),
    )
    private val effectWords = listOf("twice", "once", "", " ", "e1", "E1", "e2", "search", "Search", "sea", "se", "s", "send", "effect", "effect 1", "effect 2", "Effect 3", "effect3", "3", "2", "10", "e10", "1", "5", "e5", "x", "two", "effect effect 2", "99999999999", " 2 ", "search the")

    private fun finding(): ParityCase = ParityCase(
        "an effect by its name",
        buildJsonObject {
            put("op", "find"); put("words", T.words(effectWords))
            put("scripts", T.words(lists.map { FxCodec.encode(CardScript(900_000_599, name = "Example Names", effects = it)) }))
        },
        buildJsonObject {
            put("labels", JsonArray(lists.map { l -> T.words(l.mapIndexed { i, e -> Shortcuts.label(e, i) }) }))
            put("found", JsonArray(lists.map { l -> T.words(effectWords.map { w -> Shortcuts.find(l, w)?.id ?: "-" }) }))
            put("says", T.words(listOf(Shortcuts.NO_SCRIPT, Shortcuts.NONE_AT_TABLE, Shortcuts.NOT_YOURS, Shortcuts.NOT_NOW, "${Shortcuts.MAX_LINKS}", DuelHost.NO_SHORTCUTS)))
        },
    )

    private val answerLines = listOf(
        "", "do h1", "pick=gy1", "h1 e1 pick=fallen of zalbaz,h2 zone=m3 pos=def", "Pick=a PICKS=b choose=c", "x target=om1 , om2 targets= om3", "order=2,1,x,3 order= 4", "option=\"yes\" opt=no", "pick= pick=, zone=", "=m3 pick=a=b", "zone=m3 zones=s1 position=atk positions=set declare=Night of the Gnome",
        "pickle=a", "pick=\u201cquoted name\u201d,'x' target=y", "pick=\" a \" b", "picky pick", "position= a , ,b", "order=99999999999,1 order=-1", "declare=a,b c,d option=1", "a=b", "zone",
    )

    private fun answers(): ParityCase = ParityCase(
        "the answers a line gives",
        buildJsonObject { put("op", "answers"); put("lines", T.words(answerLines)); put("positions", T.words(positionWords)) },
        buildJsonObject {
            put("keys", buildJsonArray { ShortcutAnswers.KEYS.forEach { (a, b) -> add("$a $b") } })
            put("split", JsonArray(answerLines.map { l ->
                val (before, a) = ShortcutAnswers.split(l.split(' '))
                JsonArray(listOf(T.words(before), ParityDuelText.answersJson(a), JsonPrimitive(a.words()), JsonPrimitive(a.isEmpty), JsonPrimitive(l.split(' ').joinToString("") { if (ShortcutAnswers.starts(it)) "1" else "0" })))
            }))
            put("positions", T.words(positionWords.map { AnswerChooser.positionOf(it)?.name ?: "-" }))
            put("said", T.words(CardPosition.entries.map { AnswerChooser.positionWord(it) }))
        },
    )

    private val positionWords = listOf("atk", "ATK", " attack ", "a", "def", "defense", "Defence", "d", "set", "facedown", "face-down", "fd", "FD", "", "at", "face down", "defend", "s")

    // ---- duel-shortcuts --------------------------------------------------------------------------------------------

    private fun shortcuts(): ParityLane = ParityLane(
        "duel-shortcuts",
        "Shortcuts has, options, use, playsItself, written, resolve, byHand, after, at, label, find; ShortcutOption.words, ShortcutResult.ok, commit, verb; DuelVerbs offered, defaultWith and actions with Shortcuts; ShortcutAsking run, answer, named, back, uid, placed; ReplayChooser; AnswerChooser, positionWord, positionOf; ShortcutLine run, answered; ShortcutAnswers KEYS, words, split, starts",
        buildList {
            add(finding()); add(answers()); add(replays()); add(placings())
            val bySeats = listOf(samples, alone) + laid
            bySeats.forEachIndexed { n, st ->
                val asks = buildList {
                    for (seat in 0..1) {
                        add(menu(st, seat))
                        val walks = uses(st, seat).mapIndexed { i, u -> walk(st, seat, u, 100L * n + 10 * seat + i) }.let { it + again(st, seat, it) }
                        if (walks.isNotEmpty()) { add(asking(st, walks, seat)); add(answered(st, walks, seat, n + seat)) }
                    }
                }
                add(case(st, asks))
            }
            val u = FxSamples.U
            val b = DuelState.SEAT_UIDS
            val words: List<Pair<Int, String?>> = listOf(9_999 to null, u.VELL_HAND to null, u.HERALD to null, u.HERALD to "", u.HERALD to " ", u.HERALD to "call", u.HERALD to "e2", u.HERALD to "Effect 2", u.HERALD to "9", u.HERALD_DECK to "call", u.HERALD_DECK to null, u.SENTRY to null, b + 5 to null, u.ECHO_HAND to null, u.TOLL to "e1", u.ARBITER to null, u.COLOSSUS_DECK to null)
            add(case(samples.then("uses that are refused"), listOf(refused(samples, 0, words), refused(samples, 1, words.take(6)), menu(samples, 0, fresh = true), resolving(samples, 0), results(samples, 0), results(samples, 1), chooser(samples, 0, 0L, chooserLines(samples)), chooser(samples, 1, 5L, chooserLines(samples).filterIndexed { i, _ -> i % 4 == 0 }))))
            val made = strays.state.cards.values.filter { it.token }.map { it.uid to null as String? }
            add(case(strays, listOf(menu(strays, 0), menu(strays, 1), refused(strays, 0, listOf(u.HERALD to null, u.HERALD to "e1", u.ECHO_HAND to null) + made), refused(strays, 1, listOf(u.HERALD to null, u.HERALD to "e1", u.HERALD to "e3", u.ECHO_HAND to null) + made), chooser(strays, 0, 0L, strayLines(strays)), chooser(strays, 1, 0L, strayLines(strays)))))
            val net = samples.with("a networked table", networked = true)
            add(case(net, listOf(menu(net, 0), refused(net, 0, words.take(6)), resolving(net, 0))))
            val waits = samples.with("a table where the other seat may answer", once = false)
            val walks = uses(waits, 0).mapIndexed { i, x -> walk(waits, 0, x, 900L + i) }
            add(case(waits, listOf(asking(waits, walks, 0))))
            add(case(still, listOf(menu(still, 0), refused(still, 0, listOf(u.TOLL to null, u.TOLL to "e1")))))
            val each = listOf(null, "e1").map { walk(either, 0, ShortcutAsk.Use(u.TOLL, it, ShortcutAnswers()), 3L) }
            add(case(either, listOf(asking(either, each, 0), answered(either, each, 0, 0))))
            val variants = laid("variants")
            val odd = variants.state.cards.values.filter { it.controller == 0 }.distinctBy { it.code }.map { it.uid to null as String? }
            val zones = laid("zones")
            val shown = zones.with("verified effects, and cards that only apply", verified = true)
            add(case(shown, listOf(menu(shown, 0), refused(shown, 0, shown.state.cards.values.filter { it.controller == 0 }.distinctBy { it.code }.map { it.uid to null }))))
            add(case(variants.then("a card's use left to be asked"), listOf(refused(variants, 0, odd))))
            // A chain longer than one resolving takes.
            val long = samples.then("a chain of sixty-six links", Group(1, (1..Shortcuts.MAX_LINKS + 2).map { DuelAction.ChainAdd(1, null, "a made-up effect") }))
            add(case(long, listOf(resolving(long, 0))))
            for (st in chains) {
                val moves = listOf(
                    emptyList(), listOf(DuelAction.Lp(0, delta = -100)), listOf(DuelAction.ChainResolve), listOf(DuelAction.Draw(0, 1), DuelAction.EndTurn), listOf(DuelAction.Lp(0, delta = -100), DuelAction.Move(9_999, Place.Pile(0, PileKind.GY))),
                    listOf(DuelAction.Lock(0, "Made-up monsters only", Lock.UNTIL_TURN)),
                )
                add(case(st, listOf(links(st), resolving(st, 0), resolving(st, 1), resolving(st, 0, fresh = true), after(st, 0, moves), menu(st, 1))))
            }
        },
    )

    // ---- duel-shortcut-window -------------------------------------------------------------------------------------

    /** A question as the window shows it, with the answers that led to it. */
    private class Shown(val d: Decision, val asked: List<Decision> = emptyList(), val which: Boolean = false, val given: List<Given> = emptyList())

    private fun shownInput(q: Shown): JsonElement = buildJsonObject {
        put("d", decisionEl(q.d))
        if (q.asked.isNotEmpty()) put("asked", JsonArray(q.asked.map { decisionEl(it) }))
        if (q.which) put("which", true)
        if (q.given.isNotEmpty()) put("given", givenJson(q.given))
    }

    private val chipNames = listOf(emptyList(), listOf("Example Oru"), listOf("Example Oru", "Example Vell"))

    private fun shownJson(st: Stage, seat: Int, secret: Long, q: Shown): JsonElement = buildJsonObject {
        val d = q.d
        val s = st.state
        val step = ShortcutStep.Asking(d, q.asked, q.which)
        put("body", ShortcutWindow.body(step).name); put("table", ShortcutWindow.onTable(d))
        put("sentence", ShortcutWindow.sentence(d, s, seat, st.catalog)); put("step", text(ShortcutWindow.step(d)))
        put("crumbs", JsonPrimitive(ShortcutWindow.crumbs(step).joinToString(" ") { "${it.word}:${it.state.name}" }))
        put("count", T.words((0..2).map { ShortcutWindow.count(d, it) }.distinct()))
        put("enter", T.words(chipNames.flatMap { n -> listOf(null to null, "M3" to null, null to CardPosition.FACE_UP_DEF, "S2" to CardPosition.FACE_DOWN_DEF).map { (z, p) -> ShortcutWindow.enter(d, n, z, p) } }.distinct()))
        val asking = ShortcutAsking(ShortcutAsk.Use(1, null, ShortcutAnswers()), seat, q.given)
        val last = ShortcutWindow.lastWords(asking, q.asked, s, seat, st.catalog)
        put("last", text(last)); put("back", T.words(listOf(ShortcutWindow.back(asking), ShortcutWindow.back(asking, last))))
        if (d is Decision.Zone) put("chips", JsonArray(listOf(false, true).map { link -> JsonPrimitive(ShortcutWindow.chips(d.positions, link).joinToString(" | ") { c -> "${c.word} ${c.key} ${c.allowed} ${c.why}" }) }))
        if (d is Decision.Cards) {
            put("verb", ShortcutWindow.verb(d)); put("many", ShortcutWindow.howMany(d))
            put("places", JsonArray(listOf(false, true).map { text(ShortcutWindow.places(d, s, seat, it)) }))
            put("ready", JsonPrimitive((0..4).joinToString("") { if (ShortcutWindow.ready(d, it)) "1" else "0" }))
            put("waiting", JsonArray((0..4).map { text(ShortcutWindow.waiting(d, it)) }))
            put("groups", JsonArray(ShortcutWindow.groups(d, s, seat).map { g -> JsonArray(listOf(text(g.place?.let { ParityDuel.placeWord(it) }), JsonPrimitive(g.head), text(g.coord), T.ints(g.indices), text(g.none))) }))
            put("coords", JsonArray(d.among.map { text(ShortcutWindow.coord(s, it, seat, secret)) }))
        }
    }

    private fun questions(st: Stage, seat: Int, secret: Long, list: List<Shown>) = Ask(
        "window", seat, list.map { q -> buildJsonObject { put("secret", secret); shownInput(q).let { (it as JsonObject).forEach { (k, v) -> put(k, v) } } } }, list.map { shownJson(st, seat, secret, it) },
    )

    /** Choices made up for the window: every purpose and every destination, choosers, counts, places and what is not there. */
    private fun madeUp(): List<Shown> {
        val u = FxSamples.U
        val b = 1 + DuelState.SEAT_UIDS
        val atk = CardPosition.FACE_UP_ATK
        val def = CardPosition.FACE_UP_DEF
        val set = CardPosition.FACE_DOWN_DEF
        val hand = Spot(Rel.YOU, Area.HAND)
        val spots = listOf(
            emptyList(), listOf(hand), listOf(Spot(Rel.THEM, Area.MONSTERS)), listOf(Spot(Rel.YOU, Area.MONSTERS), Spot(Rel.THEM, Area.MONSTERS)), listOf(Spot(Rel.ANY, Area.FIELD)), listOf(hand, Spot(Rel.YOU, Area.GY), Spot(Rel.THEM, Area.GY)),
            listOf(Spot(Rel.ANY, Area.GY), Spot(Rel.ANY, Area.BANISHED)), listOf(Spot(Rel.YOU, Area.FIELD), hand), listOf(Spot(Rel.YOU, Area.DECK), Spot(Rel.YOU, Area.EXTRA), hand), listOf(Spot(Rel.THEM, Area.SPELLS), Spot(Rel.THEM, Area.HAND)), listOf(Spot(Rel.YOU, Area.MATERIALS)), listOf(Spot(Rel.YOU, Area.SPELLS)), listOf(hand, hand),
        )
        fun cards(why: String, among: List<Int>, min: Int = 1, max: Int = 1, purpose: Purpose = Purpose.OTHER, to: Landing? = null, from: List<Place?> = emptyList(), step: String? = null, looked: List<Spot> = emptyList(), by: Int? = null, refused: Map<Int, String> = emptyMap(), kind: StepKind? = null) =
            Decision.Cards(why, among, min, max, purpose, to, from, null, step, false, looked, by, refused, kind)
        val some = listOf(u.VELL_HAND, u.VELL_GY)
        val every = listOf(u.HERALD, u.VELL_HAND, u.TOLL, u.VELL_GY, u.ORU_BANISHED, u.ORU_DECK, u.VELL_DECK, u.ARBITER, b, b + 1, b + 2, b + 3, b + 4)
        return buildList {
            // Every purpose, and every destination of a return.
            for (p in Purpose.entries) add(Shown(cards("${p.name.lowercase()} it \u00b7 Example", some, max = 1 + p.ordinal % 3, min = p.ordinal % 2, purpose = p, looked = spots[p.ordinal % spots.size], step = if (p.ordinal % 2 == 0) "2 of 3" else null, by = if (p.ordinal % 5 == 0) 1 else if (p.ordinal % 5 == 1) 0 else null)))
            for (t in Dest.entries) add(Shown(cards("Return \u00b7 Example", some, purpose = Purpose.RETURN, to = Landing(t, 0), looked = listOf(hand, Spot(Rel.YOU, Area.GY)))))
            for (t in listOf(Dest.HAND, Dest.GY, Dest.MONSTER_ZONE)) add(Shown(cards("Put \u00b7 X", some, purpose = Purpose.entries[t.ordinal], to = Landing(t, 1, listOf(atk)))))
            // The places an effect looks in, with and without anything there; a place it did not name.
            spots.forEachIndexed { i, l -> add(Shown(cards("Choose \u00b7 X", if (i % 2 == 0) every else some, 1, 2, if (i % 3 == 0) Purpose.TARGET else Purpose.ADD, looked = l, refused = mapOf(u.COLOSSUS_DECK to "its Level is 8", u.ARBITER to "a Link", b + 1 to "in Defense", u.OATH to "a Spell", u.TOLL to "another")))) }
            // Kinds: monsters alone, Spells, Traps, both, a card nobody knows, none.
            for (l in listOf(listOf(u.HERALD, b), listOf(u.TOLL, u.GATE), listOf(u.TOLL), listOf(u.TOLL, u.HERALD), listOf(9_999), emptyList(), listOf(u.HERALD, 9_999))) { add(Shown(cards("Send \u00b7 X", l, l.size.coerceAtMost(1), 1))); add(Shown(cards("Send \u00b7 X", l, 2, 2))) }
            // Counts and the words they give.
            for ((min, max) in listOf(0 to 0, 0 to 1, 1 to 1, 1 to 3, 2 to 2, 2 to 3, 3 to 3, 0 to 3)) for (p in listOf(Purpose.SEND, Purpose.TARGET, Purpose.COST, Purpose.SUMMON)) add(Shown(cards(if (p == Purpose.COST) "Discard \u00b7 X" else "\u00e9mince \u00b7 X \u00b7 Y", some + u.HERALD, min, max, p, kind = StepKind.entries[(min + max) % 3])))
            for (w in listOf("Your opponent chooses: Send \u00b7 X", "Your opponent chooses: ", "", " \u00b7 X", "  lower  ", "\u00df \u00b7 X")) for (by in listOf(null, 0, 1)) add(Shown(cards(w, some, purpose = if (by == 1) Purpose.COST else Purpose.SEND, by = by)))
            // Where the candidates are said to be, when it is not where they lie.
            add(Shown(cards("Attach \u00b7 X", every, purpose = Purpose.ATTACH, from = listOf(Place.Under(5), null, Place.Zone(0, ZoneKind.EMZ, 0), Place.Zone(1, ZoneKind.EMZ, 1), Place.Zone(1, ZoneKind.FIELD, 0), Place.Zone(1, ZoneKind.SPELL, 3), Place.Void, Place.Pile(0, PileKind.GY, 3)))))
            add(Shown(cards("Attach \u00b7 X", every, purpose = Purpose.TARGET, from = every.map { Place.Under(it) }, looked = listOf(Spot(Rel.YOU, Area.MATERIALS)))))
            // Zones, positions and the rest.
            val zone = Decision.Zone(listOf(Place.Zone(0, ZoneKind.MONSTER, 2)), u.VELL_GY, listOf(atk, def))
            for (z in listOf(zone, zone.copy(card = null, positions = listOf(atk)), zone.copy(card = 9_999, positions = listOf(def)), zone.copy(card = b + 4, positions = emptyList()), zone.copy(card = b + 2, positions = listOf(atk, def, set)), zone.copy(card = u.ORU_DECK, positions = listOf(set)), zone.copy(card = u.HERALD, positions = listOf(atk, set)), zone.copy(card = b + 3, positions = listOf(def, set)))) add(Shown(z))
            for (c in listOf(u.VELL_GY, b + 4, b, 9_999, u.ORU_DECK)) add(Shown(Decision.Position(c, listOf(atk, def))))
            for (w in listOf("use Gatekeeper Echo's Draw", "Really??", " spaced ? ", "", "\u00e9mince?", "?")) add(Shown(Decision.YesNo(w)))
            add(Shown(Decision.Option(listOf("A", "B")), which = true)); add(Shown(Decision.Option(listOf("A", "B")))); add(Shown(Decision.Option(listOf("A", "B"), FxSource(1, "e1"))))
            for (k in DeclareKind.entries) add(Shown(Decision.Declare(k, listOf("A"))))
            val event = FxEvent(Event.SENT_TO_GY, 5, 0)
            add(Shown(Decision.Order(listOf(Pending(5, FxSamples.ECHO, "e1", 0, false, event), Pending(6, FxSamples.ECHO, "e1", 0, true, event)))))
            // What was answered before it: the crumbs, and what Esc takes back.
            val which = Decision.Option(listOf("Call", "Rally"))
            val pick = cards("Special Summon \u00b7 X", some, purpose = Purpose.SUMMON, max = 2)
            val position = Decision.Position(u.VELL_GY, listOf(atk, def))
            val cost = cards("Discard \u00b7 X", every, purpose = Purpose.COST, kind = StepKind.COST)
            val target = cards("Target \u00b7 X", every, purpose = Purpose.OTHER, kind = StepKind.TARGET, max = 2)
            val does = cards("Send \u00b7 X", every, purpose = Purpose.TARGET, kind = StepKind.DOES)
            val g = { a: List<Int> -> Given.Pick(a) }
            add(Shown(pick, listOf(which), given = listOf(g(listOf(1))))); add(Shown(zone, listOf(which, pick), given = listOf(g(listOf(0)), g(listOf(1))))); add(Shown(position, listOf(which, pick, zone), given = listOf(g(listOf(0)), g(listOf(1)), g(listOf(0)))))
            add(Shown(zone, listOf(pick, zone, position), given = listOf(g(listOf(0, 1)), g(listOf(0)), g(listOf(1))))); add(Shown(zone, listOf(pick, zone.copy(card = u.ORU_DECK), position), given = listOf(g(listOf(0, 1)), g(listOf(0)), g(listOf(1)))))
            add(Shown(target, listOf(cost), given = listOf(g(listOf(1))))); add(Shown(does, listOf(cost, target), given = listOf(g(listOf(1)), g(listOf(12))))); add(Shown(cost, listOf(does, target, cost), given = listOf(g(listOf(1)), g(listOf(1)), g(emptyList()))))
            add(Shown(Decision.YesNo("again"), listOf(Decision.YesNo("use it")), given = listOf(g(listOf(1))))); add(Shown(Decision.YesNo("again"), listOf(Decision.YesNo("use it"), Decision.YesNo("use it")), given = listOf(g(listOf(1)), g(listOf(0)))))
            add(Shown(Decision.Option(listOf("A"), FxSource(1, "e1")), listOf(Decision.Option(listOf("X", "Y"), FxSource(1, "e1"))), given = listOf(g(listOf(1))))); add(Shown(pick, listOf(which), given = listOf(g(listOf(7))))); add(Shown(pick, listOf(which), given = listOf(g(listOf(0, 1)))))
            add(Shown(pick, listOf(zone), given = listOf(g(listOf(7))))); add(Shown(pick, listOf(zone.copy(among = listOf(Place.Zone(1, ZoneKind.SPELL, 1)), card = b + 4)), given = listOf(g(listOf(0))))); add(Shown(pick, listOf(zone.copy(among = listOf(Place.Zone(1, ZoneKind.EMZ, 1)), card = null)), given = listOf(g(listOf(0)))))
            add(Shown(pick, listOf(cost), given = listOf(g(listOf(99))))); add(Shown(pick, listOf(cost), given = listOf(g(listOf(12))))); add(Shown(pick, listOf(cost), given = listOf(Given.Name(5)))); add(Shown(pick, listOf(cost)))
            add(Shown(pick, listOf(zone, position), given = listOf(Given.Name(5), g(listOf(0))))); add(Shown(pick, listOf(position), given = listOf(g(listOf(0))))); add(Shown(pick, listOf(zone, position), given = listOf(g(listOf(0)), g(listOf(0)))))
            add(Shown(pick, listOf(Decision.Order(emptyList())), given = listOf(g(emptyList())))); add(Shown(pick, listOf(Decision.Declare(DeclareKind.TYPE, listOf("A"))), given = listOf(g(listOf(0)))))
            add(Shown(Decision.Declare(DeclareKind.LEVEL, listOf("4")), listOf(Decision.Order(emptyList()), Decision.Declare(DeclareKind.TYPE, listOf("A")), Decision.Option(listOf("A"), FxSource(1, "e1"))), given = listOf(g(emptyList()), g(listOf(0)), g(listOf(0)))))
        }
    }

    /** Choices among cards out of their places: tokens, what was refused where nothing is left, a zone both seats share. */
    private fun strayQuestions(st: Stage): List<Shown> {
        val u = FxSamples.U
        val tokens = st.state.cards.values.filter { it.token }.map { it.uid }
        fun cards(among: List<Int>, looked: List<Spot> = emptyList(), refused: Map<Int, String> = emptyMap(), from: List<Place?> = emptyList()) =
            Shown(Decision.Cards("Send \u00b7 X", among, 1, 1, Purpose.SEND, null, from, null, null, false, looked, null, refused, null))
        fun mine(area: Area) = listOf(Spot(Rel.YOU, area))
        fun theirs(area: Area) = listOf(Spot(Rel.THEM, area))
        val away = listOf(u.ORU_BANISHED)
        return tokens.map { cards(listOf(it)) } + listOf(
            cards(tokens), cards(tokens + u.TOLL), cards(listOf(u.SENTRY)), cards(listOf(u.SENTRY), from = listOf(Place.Zone(0, ZoneKind.EMZ, 0))), cards(listOf(u.SENTRY), from = listOf(Place.Zone(1, ZoneKind.EMZ, 0))), cards(listOf(u.SENTRY), from = listOf(Place.Zone(0, ZoneKind.EMZ, 1))),
            cards(away, mine(Area.HAND), mapOf(u.OATH to "a Spell", u.VELL_HAND to "another")), cards(away, mine(Area.HAND), mapOf(u.VELL_GY to "in the GY", u.VELL_HAND to "a monster")), cards(away, theirs(Area.HAND), mapOf(u.OATH to "yours")), cards(away, mine(Area.GY), mapOf(u.OATH to "in the hand")), cards(away, theirs(Area.GY), mapOf(u.VELL_GY to "in your GY", u.SENTRY_GY to "theirs")),
            cards(away, mine(Area.SPELLS), mapOf(u.TOLL to "face-down")), cards(away, mine(Area.SPELLS), mapOf(u.GATE to "in the Field Zone")), cards(away, mine(Area.SPELLS), mapOf(tokens.first() to "a token")), cards(away, mine(Area.MONSTERS), mapOf(u.TOLL to "a Spell")), cards(away, mine(Area.MONSTERS), mapOf(tokens.first() to "a token", tokens.last() to "another")), cards(away, theirs(Area.SPELLS), mapOf(u.TOLL to "yours")),
            cards(away, theirs(Area.MONSTERS), mapOf(tokens.first() to "yours", u.HERALD to "taken")), cards(away, mine(Area.FIELD), mapOf(u.GATE to "a Spell", u.SENTRY to "theirs")), cards(away, mine(Area.MATERIALS), mapOf(u.TOLL to "no material")),
            cards(listOf(u.HERALD, u.ECHO_HAND, u.TOLL, u.GATE)),
        )
    }

    /** Traps alone, and beside what is none. */
    private fun trapQuestions(st: Stage): List<Shown> {
        fun first(code: Int) = st.uids(code, 0).ifEmpty { st.uids(code, 1) }.first()
        val traps = listOf(FxRef.SNARE, FxRef.DENIAL).map { first(it) }
        return listOf(traps, traps.take(1), traps + first(FxRef.FLASH), listOf(first(FxRef.FLASH), first(FxRef.EDICT)), traps + first(FxRef.PAWN)).map { l -> Shown(Decision.Cards("Set \u00b7 X", l, 1, 2, Purpose.OTHER)) }
    }

    private fun slot(s: Slot): JsonElement = JsonPrimitive(listOf(s.left, s.top, s.width, s.height).joinToString(" ") { bits(it).content })
    private val JsonElement.content: String get() = (this as JsonPrimitive).content

    private fun layoutJson(l: DuelLayout): JsonObject = buildJsonObject {
        put("size", slot(Slot(0f, 0f, l.width, l.height))); put("field", slot(l.field))
        l.pile(l.bottom, PileKind.HAND)?.let { put("near", slot(it)) }
        l.pile(1 - l.bottom, PileKind.HAND)?.let { put("far", slot(it)) }
        if (l.twoSided) put("two", true)
        if (l.farHandFolded) put("folded", true)
    }

    /** Where the window stands, over ten table sizes and a few no table has. */
    private fun standing(): ParityCase {
        class Line(val l: DuelLayout, val lit: List<Slot>, val height: Float, val table: Boolean, val phone: Boolean)
        val sizes = listOf(
            Triple(390f, 844f, FormFactor.PHONE), Triple(844f, 390f, FormFactor.PHONE), Triple(412f, 915f, FormFactor.PHONE), Triple(1280f, 800f, FormFactor.TABLET), Triple(800f, 1280f, FormFactor.TABLET),
            Triple(1024f, 700f, FormFactor.DESK), Triple(1366f, 720f, FormFactor.DESK), Triple(1920f, 1032f, FormFactor.DESK), Triple(2560f, 1392f, FormFactor.DESK), Triple(3840f, 2112f, FormFactor.DESK),
        )
        val lines = mutableListOf<Line>()
        val layouts = sizes.flatMap { (w, h, form) -> (0..1).map { DuelLayouter.solve(w, h, true, form, it) } } + DuelLayouter.solve(1366f, 720f, false)
        layouts.forEachIndexed { i, l ->
            fun zones(seat: Int) = (0 until 5).mapNotNull { l.zone(Place.Zone(seat, ZoneKind.MONSTER, it)) }
            val near = l.bottom
            val far = 1 - near
            val tall = minOf(150f, l.field.height * 0.38f)
            val band = minOf(88f, l.field.height * 0.2f)
            val card = listOfNotNull(l.zone(Place.Zone(near, ZoneKind.MONSTER, 0)))
            val nearHand = listOfNotNull(l.pile(near, PileKind.HAND))
            val farHand = listOfNotNull(l.pile(far, PileKind.HAND))
            val piles = listOf(PileKind.DECK, PileKind.GY, PileKind.BANISHED, PileKind.EXTRA)
            val lits = listOf(
                piles.mapNotNull { l.pile(near, it) } + card, zones(near) + card, zones(far) + piles.mapNotNull { l.pile(far, it) } + card, emptyList(), nearHand, farHand + zones(far), nearHand + farHand + zones(near) + zones(far),
                l.spots.values.toList(), zones(near) + nearHand + zones(far),
            )
            lits.forEachIndexed { k, lit -> lines += Line(l, lit, if (k % 2 == 0) tall else band, table = k % 3 != 0, phone = false); if (k % 2 == i % 2) lines += Line(l, lit, tall, table = k % 3 == 0, phone = false) }
            if (i < 6) { lines += Line(l, emptyList(), 220f, false, phone = true); lines += Line(l, nearHand + card, 220f, true, phone = true); lines += Line(l, nearHand, 5_000f, false, phone = true); lines += Line(l, card, 220f, false, phone = true) }
            lines += Line(l, card, 5_000f, i % 2 == 0, phone = false)
        }
        // A table whose far hand is folded or not there, and one with no hands; a slot that only just meets the window.
        val l = layouts[14]
        val bare = l.copy(spots = emptyMap())
        val nearOnly = l.copy(spots = l.spots.filterKeys { it != DuelSpot.Hand(1 - l.bottom) })
        for (x in listOf(l.copy(farHandFolded = true), bare, nearOnly, l.copy(twoSided = false), l.copy(farHandFolded = false))) {
            for (t in listOf(false, true)) { lines += Line(x, listOf(x.field), 100f, t, false); lines += Line(x, listOf(Slot(x.field.left, x.height - 90f, x.field.width, 90f)), 100f, t, false); lines += Line(x, l.spots.values.toList(), 90f, t, false); lines += Line(x, emptyList(), 90f, t, true) }
        }
        val pairs = listOf(
            Slot(0f, 0f, 10f, 10f) to Slot(5f, 5f, 10f, 10f), Slot(0f, 0f, 10f, 10f) to Slot(10f, 0f, 10f, 10f), Slot(0f, 0f, 10f, 10f) to Slot(9.995f, 0f, 10f, 10f), Slot(0f, 0f, 10f, 10f) to Slot(9.98f, 0f, 10f, 10f), Slot(0f, 0f, 10f, 10f) to Slot(0f, 9.995f, 10f, 10f),
            Slot(0f, 0f, 10f, 10f) to Slot(0f, 9.98f, 10f, 10f), Slot(2f, 3f, 4f, 5f) to Slot(0f, 0f, 100f, 100f), Slot(20f, 20f, 4f, 5f) to Slot(0f, 0f, 10f, 10f), Slot(5f, 20f, 4f, 5f) to Slot(0f, 0f, 10f, 10f),
        )
        class Beside(val l: DuelLayout, val at: Slot, val w: Float, val h: Float, val inHand: Boolean, val gap: Float?)
        val beside = layouts.filterIndexed { i, _ -> i % 2 == 0 }.flatMapIndexed { i, x ->
            val anchors = (0 until 5).mapNotNull { x.zone(Place.Zone(x.bottom, ZoneKind.MONSTER, it)) } + listOfNotNull(x.pile(x.bottom, PileKind.GY), x.pile(1 - x.bottom, PileKind.DECK), x.pile(x.bottom, PileKind.HAND))
            anchors.flatMapIndexed { k, a -> listOf(Beside(x, a, 280f, 160f, k == anchors.size - 1, null), Beside(x, a, if (k % 2 == 0) 120f else 700f, if (k % 3 == 0) 5_000f else 90f, (k + i) % 4 == 0, 12.5f)) }
        } + listOf(Beside(l, Slot(l.width - 4f - 100f - 6f - 50f, 20f, 50f, 70f), 100f, 40f, false, null), Beside(l, Slot(l.width - 4f - 100f - 5f - 50f, 20f, 50f, 70f), 100f, 40f, false, null), Beside(l, Slot(106f, 20f, l.width - 200f, 70f), 100f, 40f, false, null), Beside(l, Slot(105f, 20f, l.width - 200f, 70f), 100f, 40f, false, null))
        // A card's menu on a phone upright and lying down, a desk, and a table with no room: with room at a side, at neither, over it and under it.
        val menus = listOf(Slot(0f, 0f, 360f, 640f), Slot(0f, 0f, 800f, 320f), Slot(0f, 0f, 1400f, 900f), Slot(0f, 0f, 90f, 90f)).flatMap { t ->
            listOf(0f, 60f, 154f, 170f, 178f, 182f, 300f, 700f, 1300f).flatMap { x -> listOf(0f, 60f, 200f, 320f, 560f, 820f).map { y -> Slot(x, y, 52f, 76f) } }.filter { it.left < t.width && it.top < t.height }
                .flatMap { card -> listOf(120f, 252f, 640f).map { h -> Triple(t, card, Slot(0f, 0f, 168f, h)) } }
        }
        val tables = (lines.map { it.l } + beside.map { it.l }).distinct()
        val among = listOf("DARK", "EARTH", "FIRE", "LIGHT", "WATER", "WIND")
        val typed = listOf(null, "", " ", "ar", "AR", "t", "wi", "light ", "zz")
        return ParityCase(
            "where the window stands",
            buildJsonObject {
                put("op", "stand"); put("tables", JsonArray(tables.map { layoutJson(it) }))
                put("place", JsonArray(lines.map { x -> buildJsonObject { put("t", tables.indexOf(x.l)); put("lit", JsonArray(x.lit.map { slot(it) })); put("height", bits(x.height)); if (x.table) put("table", true); if (x.phone) put("phone", true) } }))
                put("menus", JsonArray(menus.map { (table, card, menu) -> buildJsonObject { put("table", slot(table)); put("card", slot(card)); put("menu", slot(menu)) } }))
                put("beside", JsonArray(beside.map { x -> buildJsonObject { put("t", tables.indexOf(x.l)); put("at", slot(x.at)); put("width", bits(x.w)); put("height", bits(x.h)); if (x.inHand) put("hand", true); put("gap", bits(x.gap ?: 6f)) } }))
                put("pairs", JsonArray(pairs.map { (a, b) -> JsonArray(listOf(slot(a), slot(b))) }))
                put("among", JsonArray(among.map { JsonPrimitive(it) })); put("typed", JsonArray(typed.map { JsonPrimitive(it) }))
            },
            buildJsonObject {
                put("place", JsonArray(lines.map { x -> val p = ShortcutWindow.place(x.l, x.lit, x.height, x.table, x.phone); JsonPrimitive("${p.band.name} ${slot(p.slot).content}") }))
                put("menus", JsonArray(menus.map { (t, card, m) -> JsonArray(listOf(false, true).flatMap { hand -> listOf(1f, 2.625f).map { unit -> slot(ShortcutWindow.menu(t.width, t.height, card, m.width, m.height, hand, unit)) } }) }))
                put("beside", JsonArray(beside.map { x -> slot(if (x.gap == null) ShortcutWindow.beside(x.l, x.at, x.w, x.h, x.inHand) else ShortcutWindow.beside(x.l, x.at, x.w, x.h, x.inHand, x.gap)) }))
                put("pairs", JsonArray(pairs.map { (a, b) -> bits(ShortcutWindow.overlap(a, b)) }))
                val d = Decision.Declare(DeclareKind.ATTRIBUTE, among)
                put("declared", JsonArray(typed.map { t -> JsonPrimitive("${ShortcutWindow.offered(d, t)} ${among.indices.map { ShortcutWindow.declared(d, t, it) }}") }))
            },
        )
    }

    private val whoWords = listOf(null, "", " ", "Example Herald", "Call")
    private val zoneList = (0..1).flatMap { seat -> ZoneKind.entries.flatMap { k -> listOf(0, 1, 4).map { Place.Zone(seat, k, it) } } }

    /** What a card's effect needs, from scripts made for each cost and place. */
    private val needy: CardScript by lazy {
        fun pick(n: Int = 1, vararg from: Spot, all: Boolean = false, upTo: Boolean = false, ref: String? = null) = Pick(n = n, from = from.toList(), all = all, upTo = upTo, ref = ref)
        fun spot(rel: Rel, area: Area) = Spot(rel, area)
        val self = pick(ref = Pick.SELF)
        val targets = listOf(
            listOf(pick()), listOf(pick(2)), listOf(pick(3, spot(Rel.THEM, Area.MONSTERS), upTo = true)), listOf(pick(1, spot(Rel.YOU, Area.SPELLS), all = true)), listOf(pick(1, spot(Rel.YOU, Area.FIELD), spot(Rel.THEM, Area.MONSTERS))), listOf(pick(1, spot(Rel.ANY, Area.FIELD))),
            listOf(pick(1, spot(Rel.YOU, Area.HAND), spot(Rel.YOU, Area.GY), spot(Rel.THEM, Area.GY), spot(Rel.YOU, Area.GY), spot(Rel.ANY, Area.BANISHED))), listOf(pick(1, spot(Rel.THEM, Area.MONSTERS), spot(Rel.THEM, Area.SPELLS), spot(Rel.YOU, Area.DECK), spot(Rel.YOU, Area.EXTRA), spot(Rel.YOU, Area.MATERIALS))), listOf(pick(), pick(2, spot(Rel.YOU, Area.HAND))),
        )
        val costs = listOf(
            Op.Banish(self), Op.Banish(pick(2)), Op.Discard(self), Op.Discard(pick()), Op.Send(self), Op.Send(pick(3)), Op.Tribute(self), Op.Tribute(pick(2)), Op.Detach(2), Op.PayLp(Num.Const(800)), Op.PayLp(Num.Of(Stat.ATK)), Op.Draw(1), Op.Reveal(self), Op.Banish(pick(ref = "t")),
        )
        CardScript(
            900_000_598, name = "Example Needs",
            effects = targets.mapIndexed { i, t -> Effect("t${i + 1}", "", Kind.IGNITION, targets = t) } + costs.mapIndexed { i, c -> Effect("c${i + 1}", "", Kind.IGNITION, cost = listOf(Step(c))) } +
                Effect("m1", "", Kind.IGNITION, targets = listOf(pick(2)), cost = listOf(Step(Op.Discard(pick())), Step(Op.PayLp(Num.Const(5))))) + Effect("m2", "", Kind.IGNITION),
        )
    }

    private fun theWords(): ParityCase {
        val lists = listOf(emptyList(), listOf("a"), listOf("a", "b"), listOf("a", "b", "c"), listOf("a", "", "c", "d"))
        val allowed = CardPosition.entries.let { e -> listOf(emptyList(), listOf(e[0]), listOf(e[1]), listOf(e[2]), listOf(e[3]), listOf(e[0], e[1]), listOf(e[0], e[2]), listOf(e[1], e[2]), e.toList(), listOf(e[0], e[0]), listOf(e[1], e[0])) }
        val asks = zoneList.flatMap { z -> listOf(z.kind to z.index) }.distinct() + (ZoneKind.MONSTER to 7) + (ZoneKind.FIELD to 3)
        val amongs = listOf(zoneList, zoneList.reversed(), zoneList.filter { it.kind == ZoneKind.SPELL }, emptyList())
        val books = FxRef.scripts + ParityEffects.variants + needy
        return ParityCase(
            "the window's words",
            buildJsonObject {
                put("op", "words"); put("who", JsonArray(whoWords.map { text(it) })); put("lists", JsonArray(lists.map { T.words(it) }))
                put("allowed", JsonArray(allowed.map { l -> T.words(l.map { it.name }) })); put("zones", T.words(zoneList.map { ParityDuel.placeWord(it) }))
                put("from", T.words(fromPlaces.map { ParityDuel.placeWord(it) }))
                put("keys", JsonArray(asks.map { (k, i) -> JsonArray(listOf(JsonPrimitive(k.name), JsonPrimitive(i))) })); put("among", JsonArray(amongs.map { l -> T.words(l.map { ParityDuel.placeWord(it) }) }))
                put("scripts", T.words(books.map { FxCodec.encode(it) }))
            },
            buildJsonObject {
                put("who", JsonArray(whoWords.map { c -> T.words(whoWords.map { l -> ShortcutWindow.who(c, l) }) }))
                put("or", T.words(lists.map { ShortcutWindow.or(it) }))
                put("dest", T.words(Dest.entries.map { ShortcutWindow.destWords(it) }))
                put("chips", JsonArray(allowed.map { l -> T.words(listOf(false, true).map { link -> ShortcutWindow.chips(l, link).joinToString(" | ") { c -> "${c.position.name} ${c.word} ${c.key} ${c.allowed} ${c.why}" } }) }))
                put("zones", T.words(zoneList.map { z -> "${ShortcutWindow.zoneLabel(z, 0)} ${ShortcutWindow.zoneLabel(z, 1)} ${ShortcutWindow.zoneKey(z)}" }))
                put("from", JsonArray(fromPlaces.map { p -> JsonArray(listOf(text(ShortcutWindow.from(p, 0)), text(ShortcutWindow.from(p, 1)))) }))
                put("keys", JsonArray(asks.map { (k, i) -> T.ints(amongs.map { ShortcutWindow.zoneFor(it, k, i) ?: -1 }) }))
                put("foot", JsonArray(listOf(false, true).map { mac ->
                    val was = DeskShortcuts.macLabels
                    try {
                        DeskShortcuts.macLabels = mac
                        T.words(ShortcutWindow.Body.entries.map { ShortcutWindow.keys(it) })
                    } finally {
                        DeskShortcuts.macLabels = was
                    }
                }))
                put("needs", JsonArray(books.map { b -> T.words(b.effects.map { ShortcutWindow.needs(it) }) }))
            },
        )
    }

    private val fromPlaces: List<Place?> = listOf(null, Place.Void, Place.Under(3)) + zoneList.filter { it.index < 2 } + (0..1).flatMap { seat -> PileKind.entries.flatMap { k -> listOf(Place.Pile(seat, k), Place.Pile(seat, k, 2)) } }

    private fun window(): ParityLane = ParityLane(
        "duel-shortcut-window",
        "ShortcutWindow body, onTable, who, verb, sentence, howMany, from, destWords, places, or, step, crumbs, count, ready, waiting, enter, back, lastWords, zoneLabel, zoneKey, zoneFor, groups, coord, chips, needs, keys, place, overlap, beside, menu; Slot right, bottom, centerX",
        buildList {
            add(theWords()); add(standing())
            val all = madeUp()
            all.chunked(30).forEachIndexed { i, some -> add(case(samples.with("made-up questions ${i + 1}"), listOf(questions(samples, 0, 0L, some), questions(samples, 1, 3L, some.filterIndexed { k, _ -> k % 3 == i % 3 })))) }
            add(case(strays, listOf(questions(strays, 0, 0L, strayQuestions(strays)), questions(strays, 1, 0L, strayQuestions(strays)))))
            val full = laid("full")
            add(case(full.with("Traps, Spells and both"), listOf(questions(full, 0, 0L, trapQuestions(full)))))
            (listOf(samples) + laid).forEachIndexed { n, st ->
                val asks = (0..1).mapNotNull { seat ->
                    val steps = uses(st, seat).flatMapIndexed { i, u ->
                        val w = walk(st, seat, u, 5_000L + 100 * n + 10 * seat + i)
                        w.steps.mapIndexed { k, x -> Shown(x.decision, x.asked, x.which, w.given.take(k)) }.filterIndexed { k, _ -> (k + i) % 3 == 0 }
                    }
                    if (steps.isEmpty()) null else questions(st, seat, 0L, steps)
                }
                if (asks.isNotEmpty()) add(case(st, asks))
            }
        },
    )
}

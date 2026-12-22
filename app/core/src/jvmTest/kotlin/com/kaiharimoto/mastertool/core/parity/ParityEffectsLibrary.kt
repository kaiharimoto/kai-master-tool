package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.duel.Lock
import com.kaiharimoto.mastertool.core.duel.ai.Combo
import com.kaiharimoto.mastertool.core.duel.effects.Area
import com.kaiharimoto.mastertool.core.duel.effects.Ban
import com.kaiharimoto.mastertool.core.duel.effects.CardFrame
import com.kaiharimoto.mastertool.core.duel.effects.CardScript
import com.kaiharimoto.mastertool.core.duel.effects.CardType
import com.kaiharimoto.mastertool.core.duel.effects.Cause
import com.kaiharimoto.mastertool.core.duel.effects.Cmp
import com.kaiharimoto.mastertool.core.duel.effects.Cond
import com.kaiharimoto.mastertool.core.duel.effects.DeclareKind
import com.kaiharimoto.mastertool.core.duel.effects.Dest
import com.kaiharimoto.mastertool.core.duel.effects.Effect
import com.kaiharimoto.mastertool.core.duel.effects.Event
import com.kaiharimoto.mastertool.core.duel.effects.Filter
import com.kaiharimoto.mastertool.core.duel.effects.FxAsk
import com.kaiharimoto.mastertool.core.duel.effects.FxAsked
import com.kaiharimoto.mastertool.core.duel.effects.FxAsks
import com.kaiharimoto.mastertool.core.duel.effects.FxCheck
import com.kaiharimoto.mastertool.core.duel.effects.FxCodec
import com.kaiharimoto.mastertool.core.duel.effects.FxCost
import com.kaiharimoto.mastertool.core.duel.effects.FxEntry
import com.kaiharimoto.mastertool.core.duel.effects.FxFinding
import com.kaiharimoto.mastertool.core.duel.effects.FxFrom
import com.kaiharimoto.mastertool.core.duel.effects.FxLevel
import com.kaiharimoto.mastertool.core.duel.effects.FxLints
import com.kaiharimoto.mastertool.core.duel.effects.FxMarks
import com.kaiharimoto.mastertool.core.duel.effects.FxMeter
import com.kaiharimoto.mastertool.core.duel.effects.FxOffers
import com.kaiharimoto.mastertool.core.duel.effects.FxPaths
import com.kaiharimoto.mastertool.core.duel.effects.FxPlayed
import com.kaiharimoto.mastertool.core.duel.effects.FxPlayedUse
import com.kaiharimoto.mastertool.core.duel.effects.FxRead
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.FxSamples
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.effects.FxReport
import com.kaiharimoto.mastertool.core.duel.effects.FxRequest
import com.kaiharimoto.mastertool.core.duel.effects.FxReview
import com.kaiharimoto.mastertool.core.duel.effects.FxReviews
import com.kaiharimoto.mastertool.core.duel.effects.FxShelf
import com.kaiharimoto.mastertool.core.duel.effects.FxStatus
import com.kaiharimoto.mastertool.core.duel.effects.FxSuggest
import com.kaiharimoto.mastertool.core.duel.effects.FxTag
import com.kaiharimoto.mastertool.core.duel.effects.FxTrust
import com.kaiharimoto.mastertool.core.duel.effects.FxVocab
import com.kaiharimoto.mastertool.core.duel.effects.FxWords
import com.kaiharimoto.mastertool.core.duel.effects.Includes
import com.kaiharimoto.mastertool.core.duel.effects.Join
import com.kaiharimoto.mastertool.core.duel.effects.Kind
import com.kaiharimoto.mastertool.core.duel.effects.LevelRule
import com.kaiharimoto.mastertool.core.duel.effects.LinkRef
import com.kaiharimoto.mastertool.core.duel.effects.Mat
import com.kaiharimoto.mastertool.core.duel.effects.NegWhat
import com.kaiharimoto.mastertool.core.duel.effects.Num
import com.kaiharimoto.mastertool.core.duel.effects.On
import com.kaiharimoto.mastertool.core.duel.effects.Op
import com.kaiharimoto.mastertool.core.duel.effects.Opt
import com.kaiharimoto.mastertool.core.duel.effects.Pick
import com.kaiharimoto.mastertool.core.duel.effects.Pos
import com.kaiharimoto.mastertool.core.duel.effects.Proc
import com.kaiharimoto.mastertool.core.duel.effects.ProcKind
import com.kaiharimoto.mastertool.core.duel.effects.Rel
import com.kaiharimoto.mastertool.core.duel.effects.Respond
import com.kaiharimoto.mastertool.core.duel.effects.Restriction
import com.kaiharimoto.mastertool.core.duel.effects.Span
import com.kaiharimoto.mastertool.core.duel.effects.Spot
import com.kaiharimoto.mastertool.core.duel.effects.Stat
import com.kaiharimoto.mastertool.core.duel.effects.Step
import com.kaiharimoto.mastertool.core.duel.effects.SummonRule
import com.kaiharimoto.mastertool.core.duel.effects.Timing
import com.kaiharimoto.mastertool.core.duel.effects.Trigger
import com.kaiharimoto.mastertool.core.duel.effects.Where
import com.kaiharimoto.mastertool.core.model.Attribute as CardAttribute
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/*
 * R6.6a, the library of effects. `fx-check`: a script judged, its words, shape and references, whether it fits its card,
 * and the lints against the card's text.
 * `fx-words`: a script put into words. `fx-library`: what the library's files are called, what a card's effect comes to, what the goldfish trusts, who may ask for
 * an effect and have one written, and what it costs. The cards are the reference ones, some with a text or a frame of their own.
 */
internal object ParityEffectsLibrary {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane("fx-check", "core/duel/effects: FxCheck, FxLints", checks()),
        ParityLane("fx-library", "core/duel/effects: FxPaths, FxReviews, FxShelf, FxTrust, FxMarks, FxAsks, FxCost, FxOffers, FxSuggest", library()),
        ParityLane("fx-words", "core/duel/effects/FxWords.kt", worded()),
    )

    private fun case(name: String, op: String, input: JsonObjectBuilder.() -> Unit, expect: JsonElement): ParityCase =
        ParityCase(name, buildJsonObject { put("op", op); input() }, expect)
    private fun strings(xs: Collection<String?>): JsonArray = buildJsonArray { xs.forEach { add(it) } }

    // ---- judging a script -------------------------------------------------------------------------------------------

    /** A reference card, with a text, a type, a frame or no Level of its own. */
    private class Asked(val code: Int, val text: String? = null, val type: String? = null, val frame: String? = null, val level: Boolean = true, val race: String? = null) {
        val card: Card = FxRef.card(code).let { c -> c.copy(description = text ?: c.description, type = type ?: c.type, frameType = frame ?: c.frameType, level = if (level) c.level else null, race = race ?: c.race) }
        fun json(): JsonObject = buildJsonObject { put("code", code); put("text", text); put("type", type); put("frame", frame); put("level", level); put("race", race) }
    }

    private fun nameOf(code: Int): String? = FxRef.cards.firstOrNull { it.id.value == code }?.name

    private fun report(r: FxReport): JsonObject {
        val keys = r.warnings.map { it.key }
        val some = keys.filterIndexed { i, _ -> i % 2 == 0 }.toSet()
        return buildJsonObject {
            put("card", r.card); put("broken", r.broken); put("errors", r.errors.size); put("found", strings(r.findings.map { "${it.level} ${it.key}" }))
            put("words", r.words(some)); put("open", strings(r.open(some).map { it.key }))
        }
    }

    private fun checked(name: String, script: CardScript, card: Asked?, expected: Int? = script.card, bytes: Int? = null): ParityCase =
        case("check/$name", "check", { put("script", FxCodec.encode(script)); put("card", card?.json() ?: JsonNull); put("expected", expected); put("bytes", bytes) },
            report(if (bytes == null) FxCheck.full(script, card?.card, FxRef.facts::canonical, expected, nameOf = ::nameOf) else FxCheck.full(script, card?.card, FxRef.facts::canonical, expected, bytes, ::nameOf)))

    private fun you(a: Area) = Spot(Rel.YOU, a)
    private fun steps(vararg op: Op) = op.map { Step(it) }
    private val deck = listOf(you(Area.DECK))
    private fun deep(n: Int, inner: List<Step>): List<Step> = if (n == 0) inner else steps(Op.If(Cond.ChainEmpty, then = deep(n - 1, inner)))
    private fun deepFilter(n: Int, inner: Filter): Filter = if (n == 0) inner else Filter.Not(deepFilter(n - 1, inner))
    private fun deepCond(n: Int, inner: Cond): Cond = if (n == 0) inner else Cond.Not(deepCond(n - 1, inner))

    private val SCOUT = FxRef.script(FxRef.SCOUT)
    private val E1 = SCOUT.effects[0]
    private val E2 = SCOUT.effects[1]
    private fun scout(vararg e: Effect) = SCOUT.copy(effects = e.toList())
    private fun does(vararg op: Op) = scout(E1.copy(does = steps(*op)))
    private val own = Asked(FxRef.SCOUT)

    private const val SCOUT_TEXT = "If this card is Normal or Special Summoned: You can add 1 Level 4 or lower \"Example\" monster from your Deck to your hand. " +
        "During your opponent's turn (Quick Effect): You can banish this card from your GY, then target 1 face-up monster your opponent controls; " +
        "return it to the hand. You can only use each effect of \"Example Scout\" once per turn."

    private val TEXTS = listOf(
        "", "  \n", SCOUT_TEXT, SCOUT_TEXT.replace("\n", "\r\n"), SCOUT_TEXT.replace("each effect", "this effect"), SCOUT_TEXT.lowercase(), SCOUT_TEXT.uppercase(),
        "You can only use 1 \"Example Scout\" effect per turn, and only once that turn.", "You can only use 1 effect of \"Example Scout\" per turn.", "You can only use 1 of the following effects of \"Example Scout\" per turn.", "You can only activate 1 \"Example Call\" per turn.",
        "Once per turn: You can draw 1 card.", "Draw 1 card. Once per turn, you can do it.", "You can do this once per turn: draw.", "(Once per turn) It is said:\nOnce per turn: twice.", "xOnce per turn",
        "When this card is destroyed: Draw 1 card.", "When this card is destroyed; draw: 1.", "If this card is sent to the GY: Draw 1 card.", "Then, when it leaves: stay.\nWhen it is: go.", "During the End Phase: Return it.", "At the start of the Battle Phase: Draw.", "It draws.",
        "Discard 1 card; draw 2.", "Pay 1000 LP: draw; go on.", ": ;", ":a;", "This targets it.", "Retarget nothing, targeting all: draw 1; go.", "Cannot be Normal Summoned/Set. Must be Special Summoned.", "Cannot be normal summoned.",
        "Must first be Link Summoned.", "Must be Fusion Summoned: go.", "Must first be summoned.", "Must be Ritual Summoned", "It must first be Tribute Summoned.",
        "\"Example Lamp\", \" Example Lamp \" and \"example lamp\" are said; so is \"Gatekeeper\", \"Gatekeeper\" and \"\".", "\"${"long ".repeat(17)}\" is too long, \"${"x".repeat(80)}\" is not.", "\"Example Scout\" alone", "\"EXAMPLE\"", "\"Exam",
        "Level 4 or lower, Level 4 or lower, Level 12 or lower; Level 5 or higher and Level 123 or higher.", "LEVEL 3 OR LOWER", "A LIGHT, a DARKLY and an EARTH one; a wind one, DIVINE and UNKNOWN.",
        "Dragon monsters, a Beast monster and Beast-Warrior monsters; a Sea Serpent-Type and a DRAGON monster, Zombies monster, Winged Beast monster.", "a: b: c: d:e", "One thing: it does. Two things:\nit does.", "It is a dragon monster.", "An \"Exam\" card.", "Level 5 or higher.", "All but \"Gatekeeper\" cards.", "Caf\u00e9 \"Caf\u00e9 \u0130stanbul\": \u00c9: Go.", "Once per turn\u2003When it is\u00a0: x",
    )

    private fun checks(): List<ParityCase> = buildList {
        for (s in FxRef.scripts + FxRef.book.cards.filter { c -> FxRef.scripts.none { it.card == c } }.map(FxRef::script)) {
            add(checked("as written/${s.card}", s, Asked(s.card)))
            // The same script held to every reference card, a card of every kind and frame among them.
            add(case("against/${s.card}", "against", { put("script", FxCodec.encode(s)) }, buildJsonArray {
                FxRef.cards.forEach { c -> add(FxCheck.check(s, c, FxRef.facts::canonical, c.id.value).findings.joinToString("\n") { "${it.level} ${it.key} ${it.message}" }) }
            }))
        }
        shapes(); references(); fits(); lints()
        // Scripts shaken as the documents they are, those that still read.
        val texts = FxRef.scripts.map(FxCodec::encode) + ParityLanesSeeds.map(FxCodec::encode)
        val drawn = (0 until 260).map { k -> val mix = SplitMix(0xF1C5L * 31 + k); ParityStir.document(mix, texts[mix.below(texts.size)], 1 + mix.below(4)) } + ParityStir.documents("scripts", texts)
        drawn.distinct().forEachIndexed { i, t ->
            val s = (FxCodec.read(t) as? FxRead.Script)?.script ?: return@forEachIndexed
            val card = FxRef.cards.firstOrNull { it.id.value == s.card }?.let { Asked(it.id.value, TEXTS[i % TEXTS.size]) }
            add(checked("shaken/$i", s, card, FxRef.SCOUT))
        }
    }

    private fun MutableList<ParityCase>.shapes() {
        add(checked("newer", SCOUT.copy(vocab = FxVocab.VERSION + 1), own)); for (b in listOf(0, FxCodec.MAX_BYTES, FxCodec.MAX_BYTES + 1, 70_000)) add(checked("bytes/$b", SCOUT, own, bytes = b))
        for (n in listOf(0, 8, 9)) add(checked("effects/$n", SCOUT.copy(effects = (1..n).map { E1.copy(id = "e$it") }), own))
        for (id in listOf("", " ", "e", "E_1", "1e", "_e", "first effect", "e234567890123456", "e2345678901234567", "\u00e91", "e-1", "e\n")) add(checked("id/${id.trim()}/${id.length}", scout(E1.copy(id = id)), own))
        add(checked("twice", scout(E1, E2.copy(id = "e1"), E1.copy(id = "a"), E2.copy(id = "a"), E2), own))
        add(checked("unknown op", does(Op.Unknown(JsonObject(emptyMap()))), own)); add(checked("unknown opt", scout(E1.copy(opt = Opt.Unknown(JsonObject(emptyMap())))), own))
        add(checked("unknown proc", SCOUT.copy(summon = SummonRule(procs = listOf(Proc.Unknown(JsonObject(emptyMap()))))), own))
        for (n in 4..8) { add(checked("depth/$n", scout(E1.copy(does = deep(n, steps(Op.Draw(1))))), own)); add(checked("depth of a cost/$n", scout(E2.copy(cost = deep(n, steps(Op.Return(Pick(ref = "u"), Dest.HAND))))), own)) }
        for (n in listOf(0, 1, 60, 61, -3)) add(checked("pick/$n", scout(E2.copy(targets = listOf(Pick(n = n, bind = "t")), does = steps(Op.Return(Pick(n = n, ref = "t"), Dest.HAND)))), own))
        add(checked("from nowhere", scout(E1.copy(from = emptySet())), own)); for (n in listOf(0, 40, 41)) add(checked("label/$n", scout(E1.copy(label = "\u00e9".repeat(n))), own))
        for (k in Kind.entries) for (t in listOf(null, E1.trigger)) for (r in listOf(null, Respond())) for (from in listOf(setOf(Where.HAND), setOf(Where.MONSTER_ZONE, Where.GY)))
            add(checked("kind/$k/${t != null}/${r != null}/${from.first()}", scout(E1.copy(kind = k, trigger = t, respond = r, from = from, sameTurn = from.size == 1)), own))
        for ((i, e) in listOf(E1.copy(cost = steps(Op.Draw(1)), does = emptyList()), E1.copy(does = emptyList(), targets = listOf(Pick())), E1.copy(does = emptyList())).withIndex()) add(checked("continuous/$i", scout(e.copy(kind = Kind.CONTINUOUS, trigger = null)), own))
        for (o in listOf(null, Opt.PerCopy, Opt.PerDuel, Opt.ByName(), Opt.ByName(group = " "), Opt.ByName(group = ""), Opt.ByName(group = "g"), Opt.ByName(0), Opt.ByName(9), Opt.ByName(10, "card"))) {
            add(checked("opt/$o", scout(E1.copy(opt = o)), own)); add(checked("opt of a summon/$o", SCOUT.copy(summon = SummonRule(procs = listOf(Proc.Inherent(opt = o, cost = steps(Op.Send(Pick(ref = "z", bind = "a")), Op.Banish(Pick(ref = "a")))))), effects = emptyList()), own))
        }
    }

    private fun MutableList<ParityCase>.references() {
        // What only one way of a choice binds is not bound after it.
        val binds = Op.Send(Pick(from = deck, bind = "a")); val reads = Op.Banish(Pick(ref = "a"))
        for ((n, ways) in listOf("both" to listOf(steps(binds), steps(binds)), "the first" to listOf(steps(binds), steps(Op.Draw(1))), "the last" to listOf(steps(Op.Draw(1)), steps(binds)), "none" to listOf(steps(Op.Draw(1)), steps(Op.Draw(2))), "no ways" to emptyList())) { add(checked("bound by a choice/$n", does(Op.Choose(ways), reads), own)); if (ways.size == 2) add(checked("bound by a condition/$n", does(Op.If(Cond.ChainEmpty, ways[0], ways[1]), reads), own)) }
        add(checked("attached from nowhere", does(Op.Attach(Pick(ref = "q"), Pick.SELF)), own)); add(checked("attached to nothing", does(Op.Attach(Pick(), "q")), own)); for (n in listOf(102_400, 1_047_552, 66_559, 66_560)) add(checked("so many bytes/$n", SCOUT, own, bytes = n))

        val used = Op.Return(Pick(ref = "s"), Dest.HAND)
        val bind = Op.Send(Pick(from = deck, bind = "s"))
        val same = Filter.Same(Stat.NAME, "s")
        val declared = Filter.Declared("s")
        val plans = listOf<Pair<String, List<Op>>>(
            "unbound" to listOf(used), "bound" to listOf(bind, used), "after" to listOf(used, bind), "its own" to listOf(Op.Send(Pick(where = same, bind = "s"))), "self" to listOf(Op.Destroy(Pick(ref = Pick.SELF))), "targets without any" to listOf(Op.Destroy(Pick(ref = Pick.TARGETS))),
            "one branch" to listOf(Op.If(Cond.ChainEmpty, then = steps(bind)), used), "the other" to listOf(Op.If(Cond.ChainEmpty, otherwise = steps(bind)), used), "both" to listOf(Op.If(Cond.ChainEmpty, steps(bind), steps(bind)), used), "then for the other" to listOf(Op.If(Cond.ChainEmpty, steps(bind), steps(used))),
            "bound before both" to listOf(bind, Op.If(Cond.ChainEmpty, steps(used), steps(used)), used), "every option" to listOf(Op.Choose(listOf(steps(bind), steps(Op.Draw(1), bind))), used), "an option" to listOf(Op.Choose(listOf(steps(bind), steps(Op.Draw(1)))), used), "option to option" to listOf(Op.Choose(listOf(steps(bind), steps(used)))), "no options" to listOf(bind, Op.Choose(emptyList()), used),
            "negate binds" to listOf(Op.Negate(bind = "s"), used), "negate binds nothing" to listOf(Op.Negate(), used), "declare" to listOf(Op.Declare(DeclareKind.NAME, bind = "s"), Op.Add(Pick(where = declared))), "undeclared" to listOf(Op.Add(Pick(where = declared))), "declared by default" to listOf(Op.Declare(DeclareKind.TYPE), Op.Add(Pick(where = Filter.Declared(Op.Declare.DECLARED)))),
            "attach" to listOf(Op.Attach(Pick(bind = "s"), "s")), "attach to self" to listOf(Op.Attach(Pick())), "detach" to listOf(Op.Detach(1, "s")), "levels" to listOf(Op.ChangeLevel(Pick(where = same), Num.Of(Stat.LEVEL, "s"), Num.Count(deck, same))), "life" to listOf(Op.Lp(Rel.THEM, Num.Of(Stat.ATK, "s")), Op.PayLp(Num.Of(Stat.ATK, "s")), Op.PayLp(Num.Const(5))),
            "summons" to listOf(Op.FusionSummon(same), Op.RitualSummon(same), Op.SynchroSummon(same), Op.XyzSummon(same), Op.LinkSummon(same), Op.NormalSummonAgain(same), Op.Restrict(Restriction(Ban.ACTIVATE, same)), Op.Restrict(Restriction(Ban.ACTIVATE)), Op.Declare(DeclareKind.LEVEL, same)),
            "picks" to listOf(Op.Move(Pick(ref = "s"), Dest.HAND), Op.Add(Pick(ref = "s")), Op.Send(Pick(ref = "s")), Op.Discard(Pick(ref = "s")), Op.Destroy(Pick(ref = "s")), Op.Banish(Pick(ref = "s")), Op.Tribute(Pick(ref = "s")), Op.Reveal(Pick(ref = "s")), Op.SpecialSummon(Pick(ref = "s")), Op.NegateEffects(Pick(ref = "s")), Op.Counter(Pick(ref = "s"))),
            "each binds" to listOf(Op.Move(Pick(bind = "a"), Dest.HAND), Op.Add(Pick(bind = "b")), Op.Discard(Pick(bind = "c")), Op.Destroy(Pick(bind = "d")), Op.Banish(Pick(bind = "e")), Op.Tribute(Pick(bind = "f")), Op.Reveal(Pick(bind = "g")), Op.SpecialSummon(Pick(bind = "h")), Op.NegateEffects(Pick(bind = "i")), Op.Counter(Pick(bind = "j")), Op.ChangeLevel(Pick(bind = "k")), Op.Return(Pick(bind = "l"))) + "abcdefghijkl".map { Op.Destroy(Pick(ref = "$it")) },
            "filters" to listOf(Op.Add(Pick(where = Filter.All(listOf(same, Filter.AnyOf(listOf(Filter.Any, same)), Filter.Not(declared)))))), "deep filter" to listOf(Op.Add(Pick(where = deepFilter(31, same)))), "deeper filter" to listOf(Op.Add(Pick(where = deepFilter(32, same)))), "deepest filter" to listOf(Op.Add(Pick(where = deepFilter(33, same)))),
            "conditions" to listOf(Op.If(Cond.All(listOf(Cond.Controls(same, Num.Of(Stat.ATK, "s")), Cond.Count(deck, same, Cmp.GE, Num.Count(deck, same)), Cond.Lp(n = Num.Of(Stat.ATK, "s")), Cond.Compare(Num.Of(Stat.ATK, "s"), Cmp.EQ, Num.Of(Stat.DEF, "q")), Cond.Newest(about = same), Cond.Newest(), Cond.AnyOf(listOf(Cond.Not(Cond.Controls(same))))))) ),
            "deep condition" to listOf(Op.If(deepCond(32, Cond.Controls(same)))), "deeper condition" to listOf(Op.If(deepCond(33, Cond.Controls(same)))), "quiet" to listOf(Op.Draw(1), Op.Shuffle(), Op.Token("Made-up")),
        )
        for ((name, ops) in plans) {
            add(checked("does/$name", scout(E1.copy(does = steps(*ops.toTypedArray()))), own)); add(checked("cost/$name", scout(E2.copy(cost = steps(*ops.toTypedArray()), targets = listOf(Pick(bind = "s")))), own))
        }
        add(checked("target ref", scout(E2.copy(targets = listOf(Pick(ref = "x", bind = "t"), Pick(ref = Pick.SELF), Pick(where = Filter.Same(Stat.NAME, "t"), bind = "v"), Pick(where = Filter.Same(Stat.NAME, "w"))), does = steps(Op.Destroy(Pick(ref = Pick.TARGETS)), Op.Destroy(Pick(ref = "v"))))), own))
        add(checked("cost of a target", scout(E2.copy(cost = steps(Op.Banish(Pick(ref = "t")), Op.Banish(Pick(ref = Pick.TARGETS))))), own))
        add(checked("leaves", scout(E1.copy(leaves = listOf(Restriction(Ban.NORMAL_SUMMON), Restriction(Ban.ACTIVATE, same)))), own))
        add(checked("condition", scout(E1.copy(condition = Cond.Controls(same), trigger = Trigger(On(Event.DRAWN), about = same)), E2.copy(respond = Respond(about = declared))), own))
    }

    private fun MutableList<ParityCase>.fits() {
        add(checked("another file", SCOUT, own, FxRef.LAMP)); add(checked("no file", SCOUT, own, null)); add(checked("an alternate", SCOUT.copy(card = FxRef.SCOUT_ALT), own, FxRef.SCOUT_ALT)); add(checked("no card", SCOUT.copy(card = 900_000_998), null, null))
        val proc = { p: List<Proc> -> SummonRule(normal = false, procs = p) }
        val tuner = Filter.Frame(CardFrame.TUNER)
        val procs = listOf(
            Proc.Link(2, 2), Proc.Link(0, 2), Proc.Link(3, 2), Proc.Link(2, 9), Proc.Link(9, 9), Proc.Xyz(2, max = 1), Proc.Xyz(2, max = 2), Proc.Xyz(), Proc.Synchro(Mat(where = tuner), Mat()), Proc.Synchro(Mat(), Mat()), Proc.Synchro(Mat(where = Filter.All(listOf(Filter.Any, tuner))), Mat()), Proc.Synchro(Mat(where = Filter.AnyOf(listOf(Filter.Any, tuner))), Mat()),
            Proc.Synchro(Mat(where = Filter.AnyOf(listOf(tuner, Filter.All(listOf(tuner))))), Mat()), Proc.Synchro(Mat(where = Filter.AnyOf(emptyList())), Mat()), Proc.Synchro(Mat(where = Filter.Not(tuner)), Mat()), Proc.Fusion(listOf(Mat(2))), Proc.Ritual, Proc.Inherent(),
        )
        for (c in listOf(FxRef.BRIDGE, FxRef.REGENT, FxRef.PALADIN, FxRef.CHIMERA, FxRef.ORACLE, FxRef.SCOUT, FxRef.CALL)) procs.forEachIndexed { i, p -> add(checked("proc/$c/$i", CardScript(c, name = "Made-up", summon = proc(listOf(p))), Asked(c))) }
        for (c in listOf(FxRef.BRIDGE, FxRef.PALADIN, FxRef.CHIMERA, FxRef.PAWN)) for (n in listOf(true, false)) add(checked("summon/$c/$n", CardScript(c, name = "Made-up", summon = SummonRule(normal = n)), Asked(c, level = n)))
        val kinds = listOf(Asked(FxRef.SCOUT), Asked(FxRef.SCOUT, type = "Pendulum Effect Monster", frame = "effect_pendulum"), Asked(FxRef.PAWN), Asked(FxRef.CALL), Asked(FxRef.SNARE), Asked(FxRef.GROUNDS), Asked(FxRef.CALL, race = "Quick-Play"))
        for ((i, c) in kinds.withIndex()) for (k in listOf(Kind.ACTIVATION, Kind.QUICK)) for (w in Where.entries) add(checked("place/$i/$k/$w", CardScript(c.code, name = "Made-up", effects = listOf(Effect("e1", kind = k, from = setOf(w), does = steps(Op.Draw(1))))), c))
    }

    private fun MutableList<ParityCase>.lints() {
        val level = { min: Int?, max: Int? -> Op.Add(Pick(from = deck, where = Filter.Level(Span(min, max)))) }
        val scripts = listOf(
            "scout" to SCOUT, "bare" to scout(E1.copy(opt = null), E2.copy(opt = null)), "one group" to scout(E1.copy(opt = Opt.ByName(group = "g")), E2.copy(opt = Opt.ByName(group = "g"))), "two groups" to scout(E1.copy(opt = Opt.ByName(group = "g")), E2.copy(opt = Opt.ByName(group = "h"))), "no group" to scout(E1.copy(opt = Opt.ByName()), E2.copy(opt = Opt.ByName())),
            "a copy" to scout(E1.copy(opt = Opt.PerCopy), E2.copy(kind = Kind.IGNITION, from = setOf(Where.GY))), "when" to scout(E1.copy(trigger = E1.trigger!!.copy(timing = Timing.WHEN, optional = false))), "quick from the hand" to scout(E2.copy(from = setOf(Where.HAND), targets = emptyList(), cost = emptyList(), does = steps(Op.Draw(1)))), "resting" to scout(Effect("e1", kind = Kind.CONTINUOUS, from = setOf(Where.MONSTER_ZONE))),
            "its own summon" to SCOUT.copy(effects = emptyList(), summon = SummonRule(false, ProcKind.SPECIAL, listOf(Proc.Inherent(opt = Opt.PerCopy, cost = steps(Op.Discard(Pick())))))), "a free summon" to SCOUT.copy(effects = emptyList(), summon = SummonRule(procs = listOf(Proc.Inherent()))),
            "one group and none" to scout(E1.copy(opt = Opt.ByName(group = "g")), E2.copy(opt = null)), "a lower Level" to does(level(3, null), level(null, 9)), "but Gatekeepers" to scout(E1.copy(does = steps(Op.Restrict(Restriction(Ban.ACTIVATE, Filter.NameHas("Gatekeeper")))))),
            "levels" to does(level(null, 4), level(5, null), level(null, 12), level(123, null)), "names" to does(Op.Add(Pick(where = Filter.Name(FxRef.LAMP))), Op.Add(Pick(where = Filter.Attribute(setOf(CardAttribute.LIGHT, CardAttribute.EARTH)))), Op.Add(Pick(where = Filter.Race(setOf("dragon", "Beast"))))), "also named" to SCOUT.copy(alsoNamed = listOf("Gatekeeper", "x"), effects = listOf(E1.copy(does = emptyList()))),
            "unsupported" to SCOUT.copy(unsupported = listOf("the rest"), text = "0123456789ab"), "nothing" to SCOUT.copy(effects = emptyList(), text = " "),
        )
        // A name the text quotes, held by a filter wherever a script may hold one, and nowhere.
        val z = Filter.NameHas("Zephyr"); val quoted = "Add 1 \"Zephyr\" card from your Deck to your hand. \"Example Scout\" too."
        val count = Num.Count(deck, z)
        val places = linkedMapOf(
            "nowhere" to does(Op.Draw(1)), "a pick" to does(Op.Add(Pick(from = deck, where = z))), "one of two" to does(Op.Add(Pick(from = deck, where = Filter.AnyOf(listOf(Filter.Any, z))))), "not" to does(Op.Add(Pick(from = deck, where = Filter.Not(Filter.All(listOf(z)))))), "a target" to scout(E1.copy(targets = listOf(Pick(where = z)))), "a cost" to scout(E1.copy(cost = steps(Op.Send(Pick(where = z))))), "what is attached" to does(Op.Attach(Pick(where = z), Pick.SELF)),
            "a trigger" to scout(E1.copy(trigger = E1.trigger!!.copy(about = z))), "an answer" to scout(E2.copy(respond = Respond(about = z))), "fusion" to does(Op.FusionSummon(z, deck)), "ritual" to does(Op.RitualSummon(z, deck, LevelRule.EQUAL, deck)), "synchro" to does(Op.SynchroSummon(z)), "xyz" to does(Op.XyzSummon(z)), "link" to does(Op.LinkSummon(z)), "again" to does(Op.NormalSummonAgain(z)), "a ban" to does(Op.Restrict(Restriction(Ban.ACTIVATE, z))), "a ban left" to scout(E1.copy(leaves = listOf(Restriction(Ban.ACTIVATE, z)))), "declared" to does(Op.Declare(DeclareKind.NAME, z)),
            "a level to" to does(Op.ChangeLevel(Pick(), to = count)), "a level by" to does(Op.ChangeLevel(Pick(), by = count)), "materials" to SCOUT.copy(summon = SummonRule(procs = listOf(Proc.Fusion(listOf(Mat(1), Mat(1, z)))))), "a tuner" to SCOUT.copy(summon = SummonRule(procs = listOf(Proc.Synchro(Mat(1, z), Mat(1))))), "others" to SCOUT.copy(summon = SummonRule(procs = listOf(Proc.Synchro(Mat(1), Mat(1, z))))), "overlaid" to SCOUT.copy(summon = SummonRule(procs = listOf(Proc.Xyz(2, z)))), "linked" to SCOUT.copy(summon = SummonRule(procs = listOf(Proc.Link(1, 2, z)))), "one of the linked" to SCOUT.copy(summon = SummonRule(procs = listOf(Proc.Link(1, 2, Filter.Any, z)))),
        )
        val conds = linkedMapOf("controls" to Cond.Controls(z), "controls as many" to Cond.Controls(n = count), "a count" to Cond.Count(deck, z), "a count of" to Cond.Count(deck, Filter.Any, Cmp.GE, count), "the newest" to Cond.Newest(about = z), "all" to Cond.All(listOf(Cond.ChainEmpty, Cond.Controls(z))), "any" to Cond.AnyOf(listOf(Cond.ChainEmpty, Cond.Controls(z))), "not" to Cond.Not(Cond.Controls(z)))
        for ((n, c) in conds) { places["if $n"] = does(Op.If(c, steps(Op.Draw(1)))); places["only if $n"] = scout(E1.copy(condition = c)) }
        for ((n, s) in places) add(lint("quoted/$n", s, Asked(FxRef.SCOUT, quoted)))
        add(lint("the text it was written for", SCOUT.copy(text = FxCodec.textOf(quoted)), Asked(FxRef.SCOUT, quoted))); add(lint("never Normal Summoned, from the Extra Deck", FxRef.script(FxRef.PALADIN), Asked(FxRef.PALADIN, "Cannot be Normal Summoned/Set.")))
        for ((n, e) in listOf("the hand first" to listOf(E2.copy(from = setOf(Where.HAND)), E2.copy(id = "e3")), "the hand last" to listOf(E2.copy(id = "e3"), E2.copy(from = setOf(Where.HAND))))) add(lint("quick/$n", scout(*e.toTypedArray()), Asked(FxRef.SCOUT, "Add 1 card.")))
        for ((name, s) in scripts) TEXTS.forEachIndexed { i, t -> add(lint("$name/$i", s, Asked(FxRef.SCOUT, t))) }
        for (c in listOf(FxRef.CALL, FxRef.SNARE, FxRef.BRIDGE)) TEXTS.forEachIndexed { i, t -> add(lint("$c/$i", FxRef.script(c), Asked(c, t))) }
        for (t in ParityStir.texts("effect texts", TEXTS.filter { it.isNotBlank() }, TEXTS.filter { it.length in 1..60 } + listOf(": ", "; ", ". ", "\"", "Once per turn", "When ", "If ", "target ", "Level ", " or lower", "LIGHT", "Dragon monster", "(Quick Effect)", "you can", "Example"))) add(lint("shaken/${t.hashCode()}", SCOUT, Asked(FxRef.SCOUT, t)))
    }

    private fun lint(name: String, s: CardScript, card: Asked): ParityCase =
        case("lint/$name", "lint", { put("script", FxCodec.encode(s)); put("card", card.json()) }, strings(FxLints.lint(s, card.card, ::nameOf).map { "${it.key} ${it.message}" }))

    /** Scripts beside the reference ones, for what those do not say. */
    private val ParityLanesSeeds: List<CardScript> = listOf(
        scout(E1.copy(does = steps(Op.Choose(listOf(steps(Op.Send(Pick(from = deck, bind = "s"))), steps(Op.Draw(1)))), Op.If(Cond.ChainEmpty, steps(Op.Return(Pick(ref = "s"), Dest.HAND)), steps(Op.Declare(DeclareKind.NAME, bind = "n")))))),
        SCOUT.copy(card = FxRef.BRIDGE, summon = SummonRule(false, ProcKind.LINK, listOf(Proc.Link(2, 3, Filter.Frame(CardFrame.EFFECT), Filter.Kind(CardType.MONSTER)))), alsoNamed = listOf("Made-up")),
    )

    // ---- the library ------------------------------------------------------------------------------------------------

    private fun bits(x: Double?): JsonElement = x?.let(ParityJson::double) ?: JsonNull
    private fun ints(xs: Collection<Int>): JsonArray = buildJsonArray { xs.forEach { add(it) } }
    private fun canon(code: Int): Int = if (code in 900_000_100..900_000_199) code - 100 else code

    private val REVIEW = FxReview(card = 900_000_001, accepted = listOf(FxReview.Accepted("lint-cost@e1", "it is none", 5), FxReview.Accepted("label", "short enough")))
    private val REVIEWS = listOf(
        """{"card":900000001}""", FxReviews.encode(REVIEW), """{"version":2,"card":1,"later":[1],"accepted":[{"key":"a","why":"b","at":null}]}""", """{"card":1,"accepted":[{"key":"a","why":"b","note":7}]}""", """{"accepted":[]}""", """{"card":"900000001","accepted":[{"key":"a","why":"b","at":" 5"}]}""", "[]", "", " ", "{card:1}", """{"card":1.0}""", """{"card":null}""",
    )
    private val PLAYED = FxPlayed(marks = listOf(FxPlayed.Mark(900_000_002, "bbbbbbbbbbbb", 2, 9, listOf("e2", "proc")), FxPlayed.Mark(900_000_001, "aaaaaaaaaaaa", 1, 5, listOf("e1")), FxPlayed.Mark(900_000_003, "cccccccccccc", 0)))
    private val PLAYEDS = listOf(FxPlayed.serializer().let { FxMarks.encode(PLAYED) }, "{}", """{"version":3,"marks":[{"card":1,"script":"a","more":true}]}""", """{"marks":[{"card":1}]}""", """{"marks":null}""", "x", "")
    private val ASKED = FxAsked(
        asks = listOf(
            FxAsk(900_000_001, 10, FxFrom.VIEWER, "r1", "Made-up Scout", null, FxAsks.WRITTEN, 24_000, 0.36, "m1"), FxAsk(900_000_002, 11, FxFrom.CHAT, "r2", "a combo", "d", FxAsks.STARTED), FxAsk(900_000_003, 12, "elsewhere", "r2", "", "d", FxAsks.NOT_STARTED),
            FxAsk(900_000_004, 13, FxFrom.PANE, "r3", state = FxAsks.WRITTEN, tokens = 9_001, model = "m1"), FxAsk(900_000_005, 14, FxFrom.DUEL, "r4", asker = "profile:c1"), FxAsk(900_000_006, 15, FxFrom.DUEL, "r4", state = FxAsks.WRITTEN, tokens = 100, usd = 0.0, model = "m2", asker = "profile:c1"), FxAsk(900_000_007, 16, FxFrom.STRESS, "r5", state = "a later word", asker = "profile:c2"),
        ),
        requests = listOf(FxRequest("r1", 10, FxFrom.VIEWER, "Made-up Scout", null, listOf(900_000_001)), FxRequest("r2", 11, FxFrom.CHAT, "a combo", "d", listOf(900_000_002, 900_000_003), 60_000, 0.25)),
    )
    private val ASKEDS = listOf(FxAsks.encode(ASKED), "{}", """{"version":4,"asks":[{"card":1,"glow":2}],"requests":[{"id":"r"}],"more":{}}""", """{"asks":[{"at":1}]}""", """{"asks":[{"card":1,"state":null}]}""", """{"asks":[{"card":1,"usd":"0.5","tokens":"7"}]}""", "null", "", "[")

    private val PRICE = Prices.Price(3.0, 15.0, 0.3, 3.75)
    private fun usage(i: Long, o: Long, r: Long = 0, w: Long = 0, usd: Double? = null) = Usage(i, o, r, w, usd)
    private fun usageJson(u: Usage): JsonObject = buildJsonObject { put("input", u.input); put("output", u.output); put("read", u.cacheRead); put("write", u.cacheWrite); put("usd", bits(u.costUsd)) }

    /** Entries of every status, and what a card without one is. */
    private fun entries(): List<Pair<String, FxEntry>> {
        val ok = FxReport(1, emptyList())
        val warned = FxReport(1, listOf(FxFinding(FxLevel.WARNING, "label", "Long."), FxFinding(FxLevel.WARNING, "lint-cost", "None.", "e1")))
        val broken = FxReport(1, listOf(FxFinding(FxLevel.ERROR, "id", "Not one.", "e1")))
        fun read(s: CardScript) = FxRead.Script(s)
        val bare = CardScript(FxRef.SCOUT, name = "Made-up")
        return listOf(
            "none" to FxEntry(1), "a source alone" to FxEntry(1, "h"), "written" to FxEntry(1, "h", read(SCOUT), report = ok), "no report" to FxEntry(1, compiled = read(SCOUT)), "warned" to FxEntry(1, "h", read(SCOUT), report = warned), "half accepted" to FxEntry(1, "h", read(SCOUT), report = warned, review = REVIEW.copy(accepted = REVIEW.accepted.take(1))),
            "all accepted" to FxEntry(1, "h", read(SCOUT), report = warned, review = REVIEW), "an error accepted" to FxEntry(1, "h", read(SCOUT), report = broken, review = REVIEW.copy(accepted = listOf(FxReview.Accepted("id@e1", "no")))), "does not compile" to FxEntry(1, "h", read(SCOUT), "a word", ok), "does not compile, no script" to FxEntry(1, "h", compileError = "a word"),
            "newer" to FxEntry(1, "h", FxRead.Newer(9, JsonObject(emptyMap()))), "bad" to FxEntry(1, "h", FxRead.Bad("no")), "nothing it can play" to FxEntry(1, "h", read(bare.copy(unsupported = listOf("all")))), "nothing at all" to FxEntry(1, "h", read(bare)), "a procedure and the rest" to FxEntry(1, "h", read(bare.copy(unsupported = listOf("x"), summon = SummonRule(procs = listOf(Proc.Ritual))))),
            "a summon and the rest" to FxEntry(1, "h", read(bare.copy(unsupported = listOf("x"), summon = SummonRule(normal = false)))), "nothing it can play, warned" to FxEntry(1, "h", read(bare.copy(unsupported = listOf("all"))), report = warned),
        )
    }

    private fun entryJson(e: FxEntry): JsonObject = buildJsonObject {
        put("source", e.sourceHash); put("error", e.compileError); put("review", e.review?.let(FxReviews::encode))
        put("compiled", when (val c = e.compiled) { null -> null; is FxRead.Script -> FxCodec.encode(c.script); is FxRead.Newer -> "newer"; is FxRead.Bad -> "bad" })
        put("found", e.report?.let { r -> buildJsonArray { r.findings.forEach { add(strings(listOf(it.level.name, it.code, it.message, it.effect))) } } } ?: JsonNull)
    }

    private fun library(): List<ParityCase> = buildList {
        val names = listOf("900000001.js", "900000001.json", "900000001.review.json", "0.js", "01.js", "2147483647.js", "2147483648.js", "99999999999.js", "_a.js", "_.js", "_-a.js", "_${"a".repeat(48)}.js", "_${"a".repeat(49)}.js", "_a_b-c.js", "a.js", "x/900000001.js", "x/_a.js", "x/1.json", "asked.json", "played.json", ".js", "1.js ", "\u0661.js", "1.JS", "lib/effects/", "lib/effects/1.js", "lib/effect/1.js", "1.js.tmp", "")
        for (n in names) add(case("path/$n", "path", { put("name", n) }, buildJsonObject { put("source", FxPaths.sourceOf(n)); put("compiled", FxPaths.compiledOf(n)); put("review", FxPaths.reviewOf(n)); put("helper", FxPaths.helper(n)); put("writable", FxPaths.writable(n)); put("readable", FxPaths.readable(n)); put("mounted", FxPaths.mounted(n)); put("syncs", FxPaths.syncs(n)) }))
        add(case("constants", "constants", {}, buildJsonObject {
            put("fx_library.FOLDER", FxPaths.FOLDER); put("fx_library.CACHE", FxPaths.CACHE); put("fx_library.MOUNT", FxPaths.MOUNT); put("fx_library.MOST_SCRIPTS", FxPaths.MOST_SCRIPTS); put("fx_library.ASKED", FxPaths.ASKED); put("fx_library.PLAYED", FxPaths.PLAYED); put("fx_library.GOLDFISH", FxPaths.GOLDFISH)
            put("fx_library.names", strings(listOf(FxPaths.js(7), FxPaths.json(7), FxPaths.review(7)))); put("fx_library.PERSON", FxReviews.PERSON); put("fx_library.AI", FxReviews.AI); put("fx_library.new", strings(listOf(FxReviews.encode(FxReview(card = 7)), FxEntry(7).status.name)))
            put("fx_library.words", strings(FxStatus.entries.map { "${it.name} ${it.usable} ${it.words}" })); put("fx_trust.USED", strings(FxStatus.entries.filter { it in FxTrust.USED }.map { it.name })); put("fx_trust.INERT", strings(FxStatus.entries.filter { it in FxTrust.INERT }.map { it.name }))
            put("fx_asks.froms", strings(listOf(FxFrom.VIEWER, FxFrom.INSPECTOR, FxFrom.DUEL, FxFrom.PANE, FxFrom.COMBO, FxFrom.CHAT, FxFrom.STRESS, "other").flatMap { listOf(it, FxFrom.words(it)) })); put("fx_asks.states", strings(listOf(FxAsks.ASKED, FxAsks.STARTED, FxAsks.WRITTEN, FxAsks.NOT_STARTED, "other").flatMap { listOf(it, FxAsks.stateWords(it)) }))
            put("fx_asks.MOST_REQUESTS", FxAsks.MOST_REQUESTS); put("fx_asks.REFUSED", FxAsks.REFUSED); put("fx_asks.PROFILE", FxAsks.PROFILE); put("fx_asks.WRITING_STARTS", FxAsks.WRITING_STARTS); put("fx_asks.ASSUMED", FxCost.ASSUMED); put("fx_asks.MARK", FxOffers.MARK); put("fx_asks.MOST", FxOffers.MOST)
            put("fx_lints.TEXT_CHANGED", FxLints.TEXT_CHANGED); put("fx_lints.TYPES", strings(FxLints.TYPES)); put("fx_check.MOST_EFFECTS", FxCheck.MOST_EFFECTS); put("fx_check.MOST_DEPTH", FxCheck.MOST_DEPTH); put("fx_suggest.ENGINE_WORDS", strings(FxSuggest.ENGINE_WORDS))
        }))
        for ((i, t) in (REVIEWS + null + ParityStir.documents("fx reviews", REVIEWS)).withIndex()) add(case("review/$i", "review", { put("text", t) }, buildJsonObject { val r = FxReviews.decode(t); put("written", r?.let(FxReviews::encode)); put("keys", r?.let { strings(it.accepted.map { a -> a.key }) } ?: JsonNull) }))
        for ((i, a) in listOf(listOf("label", "now", "person"), listOf("new", "  a reason \n", "person"), listOf("new", "r", "ai"), listOf("new", " ", "person"), listOf(" ", "r", "person"), listOf("new", "\u00e9".repeat(501), "person")).withIndex()) add(case("accept/$i", "accept", { put("review", FxReviews.encode(REVIEW)); put("key", a[0]); put("why", a[1]); put("by", a[2]) }, buildJsonObject {
            put("accepted", FxReviews.accept(REVIEW, a[0], a[1], a[2], 77)?.let(FxReviews::encode)); put("withdrawn", FxReviews.encode(FxReviews.withdraw(REVIEW, a[0])))
        }))
        for ((name, e) in entries()) add(case("entry/$name", "entry", { put("entry", entryJson(e)) }, buildJsonObject { put("status", e.status.name); put("open", strings(e.open.map { it.key })); put("newer", e.newer); put("script", e.script?.card); put("compile", buildJsonArray { listOf(null, "h", SCOUT.source, "other").forEach { add(FxShelf.needsCompile(it, e.compiled)) } }) }))
        for (c in FxRef.cards) add(case("without/${c.id.value}", "without", { put("code", c.id.value) }, buildJsonObject { put("status", FxShelf.statusWithout(c).name) }))
        for (n in listOf(3, FxPaths.MOST_SCRIPTS, FxPaths.MOST_SCRIPTS + 2)) add(case("capped/$n", "capped", { put("n", n) }, FxShelf.capped((n downTo 1).toList()).let { (a, b) -> buildJsonObject { put("kept", ints(listOf(a.size, a.first(), a.last()))); put("past", ints(b)) } }))
        fills(); samples(); trust(); asks(); offers(); suggestions()
    }

    /** The sample cards, their scripts and the table laid out with them: what a window shows of them, their texts by hash. */
    private fun MutableList<ParityCase>.samples() {
        fun hash(t: String) = ParityJson.sha256(t.encodeToByteArray())
        add(case("samples/cards", "samples", { put("what", "cards") }, buildJsonObject {
            put("cards", strings(FxSamples.cards.map { c -> listOf(c.id.value, c.type, c.frameType, c.race, c.attribute.name, c.atk, c.def, c.level, c.linkValue, c.linkMarkers, hash(c.name), hash(c.description)).joinToString("|") }))
            put("scripts", strings(FxSamples.scripts.map { hash(FxCodec.encode(it)) }))
            val names = FxSamples.written().names!!
            put("names", strings(listOf("Gatekeeper Oru", " gatekeeper ECHO ", "Gatekeeper", "").map { names(it).joinToString() })); put("book", ints(FxSamples.book.cards.sorted()))
            put("uids", ints(listOf(FxSamples.U.HERALD, FxSamples.U.VELL_HAND, FxSamples.U.ECHO_HAND, FxSamples.U.VELL_GY, FxSamples.U.ORU_BANISHED, FxSamples.U.TOLL, FxSamples.U.GATE, FxSamples.U.OATH, FxSamples.U.ORU_DECK, FxSamples.U.COLOSSUS_DECK, FxSamples.U.VELL_DECK, FxSamples.U.ECHO_DECK_1, FxSamples.U.ECHO_DECK_2, FxSamples.U.HERALD_DECK, FxSamples.U.ARBITER, FxSamples.U.SENTRY, FxSamples.U.WARDEN, FxSamples.U.SENTRY_GY, FxSamples.U.WARDEN_BANISHED)))
        }))
        for (solo in listOf(false, true)) for (seed in listOf(7L, -1L)) add(case("samples/$solo/$seed", "samples", { put("what", "game"); put("solo", solo); put("seed", "$seed") }, buildJsonObject {
            val g = FxSamples.game(solo, seed)
            put("game", hash(DuelCodec.encode(g.record()))); put("at", "${g.floor} ${g.cursor}")
            put("offered", strings(g.state.cards.keys.filter { FxSamples.written().has(g.state, 0, it) }.map { u -> "$u: " + FxSamples.written().options(g.state, 0, u).joinToString { it.effect.toString() + " " + it.label } }))
        }))
    }

    private fun MutableList<ParityCase>.fills() {
        for (c in listOf(null, Asked(FxRef.SCOUT), Asked(FxRef.CALL), Asked(FxRef.SNARE), Asked(FxRef.GROUNDS), Asked(FxRef.CALL, race = "field"))) for ((i, s) in listOf(
            CardScript(900_000_001, name = " ", text = "old", effects = listOf(Effect("e1", kind = Kind.ACTIVATION), Effect("e2", kind = Kind.ACTIVATION, from = setOf(Where.GY)), Effect("e3", kind = Kind.QUICK))), CardScript(900_000_001, name = "Kept"),
        ).withIndex()) add(case("fill/${c?.code}/${c?.race}/$i", "fill", { put("script", FxCodec.encode(s)); put("card", c?.json() ?: JsonNull) }, buildJsonObject { put("filled", FxCodec.encode(FxShelf.fill(s, c?.card, "the source"))) }))
    }

    private fun MutableList<ParityCase>.trust() {
        val all = entries()
        // Each entry under a card of its own, its script that card's: an alternate printing asks for the same.
        val shelf = LinkedHashMap<Int, FxEntry>()
        all.reversed().forEachIndexed { i, (_, e) -> val code = 900_000_001 + i; shelf[code] = e.copy(card = code, compiled = (e.compiled as? FxRead.Script)?.let { FxRead.Script(it.script.copy(card = code)) } ?: e.compiled) }
        val hashes = shelf.mapNotNull { (c, e) -> e.script?.let { c to FxCodec.hash(it) } }
        val played = FxPlayed(marks = hashes.mapIndexed { i, (c, h) -> FxPlayed.Mark(c, if (i % 3 == 1) "another" else h, if (i % 3 == 2) 0 else 1) })
        for ((name, p) in listOf("played" to played, "never" to FxPlayed(), "all played" to FxPlayed(marks = hashes.map { (c, h) -> FxPlayed.Mark(c, h) }))) {
            val t = FxTrust(shelf, p, ::canon)
            val codes = shelf.keys.toList() + shelf.keys.map { it + 100 } + 900_000_090
            add(case("trust/$name", "trust", { put("entries", buildJsonArray { shelf.forEach { (c, e) -> add(buildJsonObject { put("card", c); put("entry", entryJson(e)) }) } }); put("played", FxMarks.encode(p)); put("codes", ints(codes)) }, buildJsonObject {
                put("each", strings(codes.map { c -> "${t.status(c)?.name} ${t.trusted(c)} ${t.openWarnings(c).size} ${t.hash(c)} ${t.playedByYou(c)} ${t.playsItself(c)}" }))
                put("cards", ints(t.cards)); put("book", ints(t.book.cards)); put("shelf", ints(FxShelf.book(shelf.values, ::canon).cards)); put("library", strings(listOf(t.library(codes), t.library(codes.reversed()), t.library(codes.drop(3)), t.library(emptyList()))))
            }))
        }
        for ((i, t) in (PLAYEDS + null + ParityStir.documents("fx marks", PLAYEDS)).withIndex()) add(case("marks/$i", "marks", { put("text", t) }, buildJsonObject { put("written", FxMarks.encode(FxMarks.decode(t))) }))
        val uses = listOf(FxPlayedUse(900_000_002, "bbbbbbbbbbbb", "e1"), FxPlayedUse(900_000_002, "bbbbbbbbbbbb", "e2"), FxPlayedUse(900_000_001, "zz", "e1"), FxPlayedUse(900_000_001, " ", "e1"), FxPlayedUse(900_000_003, "cccccccccccc", "proc"), FxPlayedUse(900_000_001, "aaaaaaaaaaaa", "E9"))
        for (n in 0..uses.size) add(case("mark/$n", "mark", { put("played", FxMarks.encode(PLAYED)); put("uses", buildJsonArray { uses.take(n).forEach { add(strings(listOf("${it.card}", it.script, it.effect))) } }) }, buildJsonObject {
            val m = FxMarks.mark(PLAYED, uses.take(n), 99); put("marked", FxMarks.encode(m)); put("unmarked", FxMarks.encode(FxMarks.unmark(m, uses.take(n)))); put("below", FxMarks.encode(FxMarks.unmark(PLAYED, uses.take(n)))); put("of", strings(uses.map { u -> PLAYED.of(u.card, u.script)?.uses?.toString() }))
        }))
        // Two scripts of one card, and one script's hash under two cards: each its own mark.
        val near = FxPlayed(marks = listOf(FxPlayed.Mark(900_000_001, "aa", 0, 1, listOf("e1")), FxPlayed.Mark(900_000_001, "bb", 1, 2, listOf("e2")), FxPlayed.Mark(900_000_002, "aa", 1, 3), FxPlayed.Mark(900_000_002, "bb", 3, 4), FxPlayed.Mark(900_000_001, "aa", 2, 5)))
        val more = listOf(FxPlayedUse(900_000_001, "aa", "e9"), FxPlayedUse(900_000_002, "bb", "e8"), FxPlayedUse(900_000_001, "bb", "e7"), FxPlayedUse(900_000_002, "aa", "e6"), FxPlayedUse(900_000_003, "aa", "e5"))
        for (n in 1..more.size) add(case("near/$n", "near", { put("played", FxMarks.encode(near)); put("uses", buildJsonArray { more.drop(n - 1).take(2).forEach { add(strings(listOf("${it.card}", it.script, it.effect))) } }) }, buildJsonObject {
            val u = more.drop(n - 1).take(2); put("marked", FxMarks.encode(FxMarks.mark(near, u, 99))); put("unmarked", FxMarks.encode(FxMarks.unmark(near, u))); put("of", strings(more.map { near.of(it.card, it.script)?.at?.toString() }))
        }))
        val tags = listOf(FxTag(1, "e1", FxTag.ACTIVATE, script = "a"), null, FxTag(1, "e1", FxTag.ACTIVATE, script = "a"), FxTag(2, "x", FxTag.PROC, script = "b"), FxTag(3, "e1", "other", script = "c"), FxTag(9, "e1", FxTag.ACTIVATE, script = "d"), FxTag(2, "e2", FxTag.ACTIVATE, script = "b"))
        add(case("uses", "uses", { put("tags", buildJsonArray { tags.forEach { t -> add(t?.let { strings(listOf("${it.uid}", it.effect, it.part, it.script)) } ?: JsonNull) } }) }, strings(FxMarks.uses(tags) { if (it < 9) 900_000_000 + it else null }.map { "${it.card} ${it.script} ${it.effect}" })))
    }

    private fun MutableList<ParityCase>.asks() {
        for ((i, t) in (ASKEDS + null + ParityStir.documents("fx asks", ASKEDS)).withIndex()) add(case("asked/$i", "asked", { put("text", t) }, buildJsonObject { put("written", FxAsks.encode(FxAsks.decode(t))) }))
        for ((d, doc) in listOf("full" to ASKED, "empty" to FxAsked(), "a newer build's" to ASKED.copy(version = 9)).toMap()) {
            for (card in listOf(null, 900_000_001, 900_000_005, 900_000_009)) for (by in listOf("ai", "person", "AI", "")) add(case("gate/$d/$card/$by", "gate", { put("doc", FxAsks.encode(doc)); put("card", card); put("by", by) }, buildJsonObject { put("gate", FxAsks.gate(doc, card, by)); put("asked", card != null && FxAsks.asked(doc, card)) }))
            val requests = listOf(FxRequest("r9", 50, FxFrom.PANE, "these", "d2", listOf(900_000_001, 900_000_002, 900_000_009, 900_000_009), 5, 0.5), FxRequest("r1", 51, FxFrom.INSPECTOR, cards = listOf(900_000_010)), FxRequest("r8"), FxRequest("r7", 52, cards = listOf(900_000_005, 900_000_006)))
            requests.forEachIndexed { i, r ->
                fun asking(name: String, op: String, input: JsonObjectBuilder.() -> Unit, expect: JsonElement) = add(case("$op/$d/$i/$name", op, { put("doc", FxAsks.encode(doc)); put("request", FxAsks.json.encodeToString(FxRequest.serializer(), r)); input() }, expect))
                for (by in listOf("person", "ai", "crew")) asking(by, "go", { put("by", by) }, buildJsonObject { put("doc", FxAsks.go(doc, r, by)?.let(FxAsks::encode)) })
                for (crew in listOf("c1", "c3")) for (budget in listOf(0, 1, 2, 3, 4, 9)) asking("$crew/$budget", "profile", { put("crew", crew); put("budget", budget) }, FxAsks.goProfile(doc, r, crew, budget).let { (made, words) -> buildJsonObject { put("doc", made?.let(FxAsks::encode)); put("words", words); put("spent", FxAsks.spentBy(doc, crew)) } })
            }
            for (card in listOf(900_000_001, 900_000_002, 900_000_004, 900_000_006, 900_000_009)) {
                add(case("started/$d/$card", "started", { put("doc", FxAsks.encode(doc)); put("card", card) }, buildJsonObject { put("doc", FxAsks.encode(FxAsks.started(doc, card))) }))
                for ((i, u) in listOf(usage(1000, 200), usage(10, 5, 900_000, 40, 0.125), usage(0, 0)).withIndex()) for (priced in listOf(true, false)) add(case("spent/$d/$card/$i/$priced", "spent", { put("doc", FxAsks.encode(doc)); put("card", card); put("usage", usageJson(u)); put("priced", priced); put("model", if (i == 0) null else "m9") }, buildJsonObject { put("doc", FxAsks.encode(FxAsks.spent(doc, card, u, PRICE.takeIf { priced }, if (i == 0) null else "m9"))) }))
            }
            for (r in listOf("r2", "r4", "none")) add(case("stopped/$d/$r", "stopped", { put("doc", FxAsks.encode(doc)); put("request", r) }, buildJsonObject { put("doc", FxAsks.encode(FxAsks.stopped(doc, r))) }))
        }
        // The latest two hundred requests are kept.
        val many = FxAsked(requests = (0 until 200).map { FxRequest("q$it") })
        add(case("go/many", "go", { put("doc", FxAsks.encode(many)); put("request", """{"id":"new","cards":[1]}"""); put("by", "person") }, buildJsonObject { put("doc", FxAsks.go(many, FxRequest("new", cards = listOf(1)), "person")?.let(FxAsks::encode)) }))
        for (a in ASKED.asks) add(case("words/${a.card}", "ask-words", { put("doc", FxAsks.encode(ASKED)); put("card", a.card) }, buildJsonObject { put("asked", FxCost.askedWords(a)); put("spent", FxCost.spentWords(a)); put("profile", FxAsks.byProfile(a)) }))
        for (m in listOf(null, "m1", "m2", "m3")) for (cards in listOf(0, 1, 2, 7)) for (priced in listOf(true, false)) { val per = FxCost.perCard(ASKED, m); val e = FxCost.estimate(cards, per, PRICE.takeIf { priced })
            add(case("cost/$m/$cards/$priced", "cost", { put("doc", FxAsks.encode(ASKED)); put("model", m); put("cards", cards); put("priced", priced) }, buildJsonObject { put("per", per.tokens); put("measured", per.measured); put("from", per.from); put("tokens", e.tokens); put("usd", bits(e.usd)); put("words", FxCost.words(e)) })) }
        for (n in listOf(0L, 5, 999, 1000, 123_456, 1_234_567, -5, -999, -1000, Long.MAX_VALUE)) add(case("tokens/$n", "tokens", { put("n", n) }, buildJsonObject { put("words", FxCost.tokens(n)) }))
        val reads = listOf(usage(10, 5, 100, 7), usage(30, 5, 90, 8, 0.25), usage(31, 9, 95, 9, 0.75), usage(40, 9, 95, 9, 0.5), usage(41, 10, 96, 9))
        val meter = FxMeter(usage(5, 5, 5, 5))
        add(case("meter", "meter", { put("reads", buildJsonArray { reads.forEach { add(usageJson(it)) } }) }, buildJsonArray { reads.forEach { add(usageJson(meter.since(it))) } }))
    }

    private fun MutableList<ParityCase>.offers() {
        val status = { c: Int -> FxStatus.entries[c % FxStatus.entries.size] }
        val lists = listOf(emptyList(), (900_000_001..900_000_009).toList(), listOf(900_000_110, 900_000_010, 900_000_006), (900_000_200..900_000_300).toList(), listOf(900_000_007, 900_000_001))
        lists.forEachIndexed { i, cards -> for (per in listOf(FxCost.PerCard(30_000, false), FxCost.PerCard(1_234, true, 1), FxCost.PerCard(999, true, 4))) for (priced in listOf(true, false)) {
            val o = FxOffers.of("o$i", if (i == 1) "" else "for a combo", "d".takeIf { i != 2 }, cards, ::canon, status, per, PRICE.takeIf { priced })
            add(case("offer/$i/${per.tokens}/$priced", "offer", { put("id", "o$i"); put("what", if (i == 1) "" else "for a combo"); put("deck", "d".takeIf { i != 2 }); put("cards", ints(cards)); put("tokens", per.tokens); put("measured", per.measured); put("from", per.from); put("priced", priced) }, buildJsonObject {
                put("embed", FxOffers.embed(o)); put("words", FxOffers.words(o) { "Made-up ${it - 900_000_000}" }); put("request", FxAsks.json.encodeToString(FxRequest.serializer(), FxOffers.request(o, 88))); put("again", FxOffers.read("Some words\n${FxOffers.embed(o)}\nmore") == o)
            }))
        } }
        val texts = listOf("", "no offer", "Request card: {}", "Request card: {\"id\":\"a\"}\nRequest card: {\"id\":\"b\",\"write\":[1],\"glow\":1}", "Request card: {\"id\":\"a\"}\r\nx", " Request card: {\"id\":\"a\"}", "Request card: {\"id\":\"a\"}\nRequest card: x", "Request card: {\"id\":\"a\",\"perCard\":5,\"usd\":1.5,\"measured\":true}")
        for ((i, t) in (texts + ParityStir.texts("fx offers", texts.filter { it.isNotEmpty() }, listOf("Request card: ", "\n", "{", "}", "\"id\":\"a\""))).withIndex()) add(case("read-offer/$i", "read-offer", { put("text", t) }, buildJsonObject { put("offer", FxOffers.read(t)?.let(FxOffers::embed)) }))
    }

    private fun MutableList<ParityCase>.suggestions() {
        for ((c, s) in listOf(3 to 40, 1 to 40, 0 to 40, 3 to 0, -1 to 5, 40 to 40, 3 to 4, 38 to 40, 2 to 41, 0 to 0, 5 to -1, 1 to 1)) for (h in listOf(0, 5, 6)) add(case("opens/$c/$s/$h", "opens", { put("copies", c); put("size", s); put("hand", h) }, buildJsonObject { put("opens", bits(FxSuggest.opens(c, s, h))) }))
        val groups = DeckGroups(listOf(DeckGroup("a", "My STARTERS", 0, 0), DeckGroup("b", "Bricks", 1, 1), DeckGroup("c", "Extender line", 2, 2)), linkedMapOf(CardId(900_000_103) to "c", CardId(900_000_001) to "a", CardId(900_000_002) to "b", CardId(900_000_003) to "a", CardId(900_000_004) to "gone"))
        for ((i, g) in listOf(groups, DeckGroups.EMPTY, groups.copy(groups = groups.groups.drop(1).take(1))).withIndex()) add(case("engine/$i", "engine", { put("groups", buildJsonArray { g.groups.forEach { add(strings(listOf(it.id, it.name))) } }); put("assigned", buildJsonArray { g.assignments.forEach { (k, v) -> add(strings(listOf("${k.value}", v))) } }) }, ints(FxSuggest.engine(g, ::canon))))
        val combos = listOf(Combo("c", "c", null, listOf("Example Lamp", "example sc", "ES", "EW", "nobody"), listOf("Summon example colossus", "then PAWN")), Combo("d", "d"), Combo("e", "e", null, listOf("Example"), listOf("Example Knight attacks; Example\nSprite")), Combo("f", "f", null, listOf("Example Scout", "example scout", "Example Lamp"), listOf("Example Scout attacks", "Example Lamp")), Combo("g", "g", null, listOf("Exmple Scout", "Examplescout", "Scout", "scuot"), listOf("e", "xa")))
        combos.forEachIndexed { i, c -> add(case("combo/$i", "combo", { put("needs", strings(c.needs)); put("steps", strings(c.steps)) }, ints(FxSuggest.comboCards(c, FxRef.cards)))) }
        val status = { c: Int -> FxStatus.entries[(c / 3 + c) % FxStatus.entries.size] }
        val mix = SplitMix(0x5D6E57L)
        for (n in 0 until 24) {
            val main = List(mix.below(45)) { 900_000_001 + mix.below(14) + (if (mix.below(7) == 0) 100 else 0) }
            val extra = List(mix.below(6)) { 900_000_020 + mix.below(5) }
            val cs = List(mix.below(4)) { List(mix.below(6)) { 900_000_001 + mix.below(26) + (if (mix.below(5) == 0) 100 else 0) } }
            val engine = List(mix.below(6)) { 900_000_001 + mix.below(20) }
            val limit = if (n % 3 == 0) 4 else 12
            add(case("suggest/$n", "suggest", { put("main", ints(main)); put("extra", ints(extra)); put("combos", buildJsonArray { cs.forEach { add(ints(it)) } }); put("engine", ints(engine)); put("limit", limit) }, buildJsonArray { FxSuggest.of(main, extra, cs, engine, status, ::canon, limit).forEach { p -> add(buildJsonArray { add(p.card); add(p.why.name); add(p.count); add(bits(p.opens)); add(p.words()) }) } }))
        }
    }

    // ---- in words ---------------------------------------------------------------------------------------------------

    private fun worded(): List<ParityCase> {
        val said = ArrayList<CardScript>()
        // Every script the checks are asked of, then every word of the vocabulary said in turn.
        checks().mapNotNullTo(said) { c -> (c.input as JsonObject)["script"]?.jsonPrimitive?.content?.let { (FxCodec.read(it) as? FxRead.Script)?.script } }
        fun effect(vararg op: Op) { said += scout(E1.copy(does = steps(*op))) }
        val lamp = Filter.Name(FxRef.LAMP)
        val filters = listOf(
            Filter.Any, Filter.Self, Filter.NotSelf, lamp, Filter.Name(900_000_998), Filter.NameHas("Example"), Filter.Kind(CardType.MONSTER), Filter.Kind(CardType.SPELL), Filter.Kind(CardType.TRAP, "Counter"), Filter.Kind(CardType.MONSTER, "x"), Filter.Attribute(setOf(CardAttribute.WIND, CardAttribute.DARK)), Filter.Race(setOf("Rock", "Aqua")),
            Filter.Level(Span(4, 4)), Filter.Level(Span(1, 4)), Filter.Rank(Span(4, null)), Filter.LinkRating(Span(null, 2)), Filter.Atk(Span()), Filter.Def(Span(0, 0)), Filter.FaceUp, Filter.FaceDown, Filter.Controller(Rel.YOU), Filter.Controller(Rel.THEM), Filter.Controller(Rel.ANY), Filter.Same(Stat.NAME, "t"), Filter.Same(Stat.RANK, "z"), Filter.Lowest(Stat.ATK), Filter.Highest(Stat.LEVEL),
            Filter.All(emptyList()), Filter.All(listOf(Filter.NameHas("Example"), Filter.Kind(CardType.MONSTER), Filter.Frame(CardFrame.TUNER), Filter.Lowest(Stat.DEF), Filter.FaceUp, Filter.Level(Span(null, 4)), Filter.All(listOf(Filter.Any, Filter.NotSelf)))), Filter.AnyOf(listOf(lamp, Filter.Frame(CardFrame.LINK))), Filter.AnyOf(emptyList()),
            Filter.Not(Filter.Frame(CardFrame.TOKEN)), Filter.Not(Filter.Attribute(setOf(CardAttribute.LIGHT))), Filter.Not(Filter.Race(setOf("Rock"))), Filter.Not(lamp), Filter.Declared(Op.Declare.DECLARED), Filter.Declared("n"), Filter.Unknown(JsonObject(emptyMap())), deepFilter(31, lamp), deepFilter(32, lamp), deepFilter(33, lamp),
        ) + CardFrame.entries.map { Filter.Frame(it) } + Stat.entries.map { Filter.Same(it, Pick.SELF) }
        for (f in filters) { effect(Op.Destroy(Pick(where = f)), Op.Destroy(Pick(n = 2, where = f, from = listOf(you(Area.MONSTERS))))); said += SCOUT.copy(effects = listOf(E1.copy(trigger = Trigger(On(Event.DESTROYED), self = false, about = f))), summon = SummonRule(procs = listOf(Proc.Link(1, 2, f, f), Proc.Xyz(2, f), Proc.Fusion(listOf(Mat(1, f), Mat(2, f)))))) }
        val spots = Area.entries.flatMap { a -> Rel.entries.map { listOf(Spot(it, a)) } } + listOf(listOf(you(Area.HAND), you(Area.DECK), you(Area.GY)), listOf(you(Area.MONSTERS), Spot(Rel.THEM, Area.MONSTERS)), listOf(you(Area.MONSTERS), you(Area.SPELLS)), listOf(Spot(Rel.THEM, Area.FIELD), Spot(Rel.THEM, Area.SPELLS)), listOf(you(Area.HAND), Spot(Rel.THEM, Area.GY), you(Area.GY)), listOf(you(Area.MONSTERS), you(Area.HAND)))
        for (from in spots) effect(Op.Send(Pick(from = from)), Op.Send(Pick(n = 3, from = from, top = true)), Op.Send(Pick(n = 2, upTo = true, from = from, who = Rel.THEM)), Op.Send(Pick(from = from, all = true)), Op.Shuffle(from[0].rel, from[0].area), Op.FusionSummon(lamp, from), Op.RitualSummon(lamp, from, LevelRule.EQUAL, from), Op.Lp(from[0].rel, Num.Count(from)))
        effect(Op.Send(Pick(all = true, top = true, upTo = true)), Op.RitualSummon(lamp, emptyList(), LevelRule.AT_LEAST, emptyList()))
        for (d in Dest.entries) effect(Op.Move(Pick(), d), Op.Move(Pick(), d, true), Op.Return(Pick(ref = "t"), d)); for (p in Pos.entries) effect(Op.SpecialSummon(Pick(), p), Op.Token("Made-up", null, null, null, 0, 0, 2, p, Rel.THEM), Op.Token("Made-up", CardAttribute.LIGHT, "Rock", 1, 500, 600, 1, p))
        for (r in Rel.entries) effect(Op.Draw(1, r), Op.Draw(2, r), Op.Lp(r, Num.Const(-500)), Op.Lp(r, Num.Const(500)), Op.Lp(r, Num.Const(Int.MIN_VALUE)), Op.Choose(listOf(steps(Op.Draw(1)), steps(Op.Draw(2), Op.Draw(3))), r, listOf("one")))
        for (n in listOf(-2, -1, 0, 1, 2, Int.MIN_VALUE)) effect(Op.Counter(Pick(), "", n), Op.Counter(Pick(), "Made-up", n), Op.Detach(n, "t"), Op.ChangeLevel(Pick(), by = Num.Const(n)), Op.ChangeLevel(Pick(), Num.Const(n), Num.Const(1), Lock.UNTIL_DUEL), Op.PayLp(Num.Of(Stat.ATK, "t")))
        effect(Op.ChangeLevel(Pick()), Op.ChangeLevel(Pick(), by = Num.Of(Stat.LEVEL)), Op.NegateEffects(Pick()), Op.NegateEffects(Pick(), Lock.UNTIL_DUEL), Op.Unknown(JsonObject(emptyMap())), Op.PayLp(Num.Unknown(JsonObject(emptyMap()))), Op.Banish(Pick(), true), Op.Banish(Pick()), Op.Attach(Pick(), Pick.TARGETS), Op.Discard(Pick()), Op.Tribute(Pick()), Op.Reveal(Pick()), Op.NormalSummonAgain(), Op.SynchroSummon(), Op.XyzSummon(), Op.LinkSummon())
        for (w in NegWhat.entries) for (l in LinkRef.entries) effect(Op.Negate(w, l)); for (k in DeclareKind.entries) effect(Op.Declare(k), Op.Declare(k, lamp)); for (j in Join.entries) said += scout(E1.copy(does = listOf(Step(Op.Draw(1), j), Step(Op.Draw(2), j))))
        for (b in Ban.entries) for (r in Rel.entries) for (u in listOf(Lock.UNTIL_TURN, Lock.UNTIL_CHAIN, Lock.UNTIL_DUEL, "dawn")) { val x = Restriction(b, if (r == Rel.ANY) lamp else null, r, u); said += scout(E1.copy(kind = Kind.CONTINUOUS, trigger = null, does = steps(Op.Restrict(x)), leaves = listOf(x)), E2.copy(leaves = listOf(x))) }
        val conds = Rel.entries.flatMap { r -> listOf(Cond.Controls(lamp, seat = r), Cond.Controls(n = Num.Const(2), seat = r), Cond.NoMonsters(r), Cond.Turn(r), Cond.Newest(r, lamp, listOf(Includes.DRAW)), Cond.Newest(r), Cond.Lp(r, Cmp.LE, Num.Const(1000))) } + Cmp.entries.flatMap { listOf(Cond.Count(deck, lamp, it, Num.Const(3)), Cond.Compare(Num.Const(1), it, Num.Of(Stat.DEF, "t"))) } + Event.entries.map { Cond.ThisTurn(it) } +
            listOf(Cond.Phase(setOf(DuelPhase.END, DuelPhase.DRAW)), Cond.Phase(DuelPhase.entries.toSet()), Cond.Phase(emptySet()), Cond.ChainEmpty, Cond.All(listOf(Cond.ChainEmpty, Cond.AnyOf(listOf(Cond.NoMonsters(), Cond.Not(Cond.ChainEmpty))))), Cond.Unknown(JsonObject(emptyMap())), deepCond(32, Cond.ChainEmpty), deepCond(33, Cond.ChainEmpty))
        for (c in conds) said += scout(E1.copy(condition = c, does = steps(Op.If(c, steps(Op.Draw(1))), Op.If(c, steps(Op.Draw(1)), steps(Op.Draw(2))))))
        for (e in Event.entries) for (t in Timing.entries) said += scout(E1.copy(trigger = Trigger(On(e, Where.HAND, Cause.COST, listOf(ProcKind.LINK, ProcKind.INHERENT)), timing = t)), E1.copy(trigger = Trigger(On(e), self = false, timing = t, optional = false), does = emptyList()), E1.copy(trigger = Trigger(On(e), timing = t), does = emptyList(), opt = null))
        for (c in Cause.entries) said += scout(E1.copy(trigger = Trigger(On(Event.SENT_TO_GY, cause = c)))); for (w in Where.entries) said += SCOUT.copy(effects = listOf(E1.copy(from = Where.entries.reversed().filter { it.ordinal <= w.ordinal }.toSet())), summon = SummonRule(procs = listOf(Proc.Inherent(w, conds[0], steps(Op.Draw(1)), Opt.PerDuel, Pos.ATTACK), Proc.Inherent(w))))
        for (k in ProcKind.entries) said += SCOUT.copy(effects = emptyList(), summon = SummonRule(false, k, listOf(Proc.Ritual, Proc.Unknown(JsonObject(emptyMap()))), true, k.ordinal)); for (i in Includes.entries) for (r in Rel.entries) said += scout(E2.copy(respond = Respond(r, lamp.takeIf { i.ordinal % 2 == 0 }, listOf(i, Includes.DRAW))))
        said += SCOUT.copy(summon = SummonRule(), unsupported = listOf("one", "two")); said += SCOUT.copy(summon = SummonRule(procs = listOf(Proc.Synchro(Mat(1, more = true), Mat(1, upTo = true)), Proc.Synchro(Mat(1), Mat(2)), Proc.Xyz(2, max = 5), Proc.Link(3, 3))))
        for (id in listOf("e7", "x", "ee3", "e", "7", "e-2", "e1x")) for (l in listOf("", " ", "Made-up")) said += scout(E1.copy(id = id, label = l), E2.copy(id = id))
        for (o in listOf(Opt.ByName(2), Opt.ByName(2, "g"), Opt.ByName(activate = true), Opt.ByName(group = "card", activate = true), Opt.ByName(group = "g", activate = true), Opt.Unknown(JsonObject(emptyMap())))) said += scout(E1.copy(opt = o, sameTurn = true, targets = listOf(Pick(bind = "a"), Pick(bind = "b")), does = steps(Op.Destroy(Pick(ref = Pick.TARGETS)), Op.Destroy(Pick(ref = "a")), Op.Destroy(Pick(ref = "q")))))
        effect(Op.Destroy(Pick(n = 2, all = true)), Op.Destroy(Pick(n = 3, where = lamp, from = deck, all = true)), Op.Lp(Rel.YOU, Num.Const(0)), Op.Lp(Rel.THEM, Num.Const(0)))
        val first = E1.copy(targets = listOf(Pick(bind = "a")), does = steps(Op.Destroy(Pick(ref = "a"))))
        said += scout(first, E2.copy(targets = emptyList(), does = steps(Op.Destroy(Pick(ref = "a"))))); said += scout(E1.copy(targets = listOf(Pick(bind = "a"), Pick(bind = "a")), does = steps(Op.Destroy(Pick(ref = Pick.TARGETS)))))
        for (w in listOf(Filter.NameHas("a  b"), Filter.NameHas("a    b"), Filter.Race(setOf("a  b")))) said += scout(E1.copy(condition = Cond.Controls(w)))
        return said.map(FxCodec::encode).distinct().mapIndexed { i, t ->
            val s = (FxCodec.read(t) as FxRead.Script).script
            ParityCase("words/$i", buildJsonObject { put("script", t) }, buildJsonObject { put("ids", strings(FxWords.of(s, ::nameOf).map { it.id })); put("text", FxWords.text(s, ::nameOf)) })
        }
    }
}

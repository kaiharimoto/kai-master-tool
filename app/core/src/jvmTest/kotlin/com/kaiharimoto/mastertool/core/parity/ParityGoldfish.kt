package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.playbook.LineCheck
import com.kaiharimoto.mastertool.core.ai.playbook.LineReach
import com.kaiharimoto.mastertool.core.ai.playbook.LineRead
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.Step as LineStepOf
import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelSetup
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.ai.Combo
import com.kaiharimoto.mastertool.core.duel.ai.ComboBook
import com.kaiharimoto.mastertool.core.duel.ai.ComboCodec
import com.kaiharimoto.mastertool.core.duel.ai.ComboRunner
import com.kaiharimoto.mastertool.core.duel.effects.Area
import com.kaiharimoto.mastertool.core.duel.effects.CardFrame
import com.kaiharimoto.mastertool.core.duel.effects.CardScript
import com.kaiharimoto.mastertool.core.duel.effects.CardType
import com.kaiharimoto.mastertool.core.duel.effects.Chooser
import com.kaiharimoto.mastertool.core.duel.effects.Cond
import com.kaiharimoto.mastertool.core.duel.effects.Effect
import com.kaiharimoto.mastertool.core.duel.effects.Event
import com.kaiharimoto.mastertool.core.duel.effects.Filter
import com.kaiharimoto.mastertool.core.duel.effects.FxCodec
import com.kaiharimoto.mastertool.core.duel.effects.FxEntry
import com.kaiharimoto.mastertool.core.duel.effects.FxFinding
import com.kaiharimoto.mastertool.core.duel.effects.FxFold
import com.kaiharimoto.mastertool.core.duel.effects.FxLevel
import com.kaiharimoto.mastertool.core.duel.effects.FxMarks
import com.kaiharimoto.mastertool.core.duel.effects.FxPlayed
import com.kaiharimoto.mastertool.core.duel.effects.FxRead
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.FxReport
import com.kaiharimoto.mastertool.core.duel.effects.FxReview
import com.kaiharimoto.mastertool.core.duel.effects.FxTable
import com.kaiharimoto.mastertool.core.duel.effects.FxTrust
import com.kaiharimoto.mastertool.core.duel.effects.Kind
import com.kaiharimoto.mastertool.core.duel.effects.On
import com.kaiharimoto.mastertool.core.duel.effects.Op
import com.kaiharimoto.mastertool.core.duel.effects.Opt
import com.kaiharimoto.mastertool.core.duel.effects.Pick
import com.kaiharimoto.mastertool.core.duel.effects.Proc
import com.kaiharimoto.mastertool.core.duel.effects.Rel
import com.kaiharimoto.mastertool.core.duel.effects.Span
import com.kaiharimoto.mastertool.core.duel.effects.Spot
import com.kaiharimoto.mastertool.core.duel.effects.Stat
import com.kaiharimoto.mastertool.core.duel.effects.Step
import com.kaiharimoto.mastertool.core.duel.effects.SummonRule
import com.kaiharimoto.mastertool.core.duel.effects.Trigger
import com.kaiharimoto.mastertool.core.duel.effects.Where
import com.kaiharimoto.mastertool.core.duel.Shortcuts
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.BoardCheck
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.BoardCond
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.BoardPlace
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.DraftSection
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.EndBoard
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.Goldfish
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishBrowse
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishCodec
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDeck
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDoc
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishHands
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishPlan
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishProgress
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishReplay
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishResult
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishSearch
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishSetup
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishWords
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.HandEnd
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.HandOutcome
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.HandPick
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.Interruptions
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.LineCount
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.Need
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.NeedKind
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.Needed
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.NotComputable
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.TargetDraft
import com.kaiharimoto.mastertool.core.duel.mapper.LineFollow
import com.kaiharimoto.mastertool.core.duel.mapper.MapDeal
import com.kaiharimoto.mastertool.core.duel.mapper.MapPlan
import com.kaiharimoto.mastertool.core.duel.mapper.StarterTable
import com.kaiharimoto.mastertool.core.duel.mapper.bare
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.Attribute as CardAttribute
import com.kaiharimoto.mastertool.core.model.CardId
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.6a, the goldfish. `goldfish-board`: a target judged on a table and said in words, and the target editor's draft.
 * `goldfish-combos`: a recorded combo's file, what it needs and its steps played. `goldfish-run`: a run whole, each hand
 * and what came of it, the hands played again, and what a run cannot be made of. `goldfish-store`: a deck's goldfish
 * file, its older shapes and shaken ones, and a run's words. `line-follow`: a written line followed card by card.
 * The cards are the reference ones and the pond's, made up; a kit travels with its case.
 */
internal object ParityGoldfish {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane("goldfish-board", "core/duel/effects/goldfish: BoardCheck, TargetDraft", board()),
        ParityLane("goldfish-combos", "core/duel/ai/Combos.kt: Combo, ComboCodec, ComboRunner.missing, plan", combos()),
        ParityLane("goldfish-run", "core/duel/effects/goldfish: Goldfish, GoldfishSearch, GoldfishPlan, GoldfishReplay, GoldfishHands", runs()),
        ParityLane("goldfish-store", "core/duel/effects/goldfish: GoldfishCodec, GoldfishWords, GoldfishBrowse", store()),
        ParityLane("line-follow", "core/duel/mapper/LineFollow.kt, core/ai/playbook/LineCheck.kt (run), LineReach.kt (run)", lines()),
    )

    /** The two that read other files, for the shaken runs. */
    fun kept(): List<ParityLane> = listOf(
        ParityLane("goldfish-combos", "", combos()), ParityLane("goldfish-store", "", store()),
    )

    private fun case(name: String, op: String, input: JsonObjectBuilder.() -> Unit, expect: JsonElement): ParityCase =
        ParityCase(name, buildJsonObject { put("op", op); input() }, expect)
    private fun strings(xs: Iterable<String?>): JsonArray = buildJsonArray { xs.forEach { add(it) } }
    private fun ints(xs: Iterable<Int>): JsonArray = buildJsonArray { xs.forEach { add(it) } }
    private fun sha(t: String) = ParityJson.sha256(t.encodeToByteArray())
    private fun <T> SplitMix.of(xs: List<T>): T = xs[below(xs.size)]

    // ---- cards and kits ---------------------------------------------------------------------------------------------

    private const val FROG = 900_000_600
    private const val CALLER = 900_000_601
    private const val STONE = 900_000_602
    private const val ELDER = 900_000_603
    private const val NET = 900_000_604
    private const val WALL = 900_000_605
    private const val SAGE = 900_000_606
    private const val WELL = 900_000_607
    private const val TIDE = 900_000_608
    private const val BANK = 900_000_609
    private const val DART = 900_000_610
    private const val REED = 900_000_611

    private fun fish(id: Int, name: String, frame: String, type: String, level: Int) =
        Card(CardId(id), name, type, frame, race = "Aqua", attribute = CardAttribute.WATER, atk = 1000, def = 1000, level = level)
    private fun other(id: Int, name: String, trap: Boolean, sub: String) = Card(CardId(id), name, if (trap) "Trap Card" else "Spell Card", if (trap) "trap" else "spell", race = sub)
    private val pondCards: List<Card> = listOf(
        fish(FROG, "Pond Frog", "normal", "Normal Monster", 3), other(CALLER, "Pond Caller", false, "Normal"), fish(STONE, "Dry Stone", "effect", "Effect Monster", 4), fish(ELDER, "Pond Elder", "effect", "Effect Monster", 4),
        other(NET, "Pond Net", false, "Normal"), other(WALL, "Pond Wall", true, "Normal"), fish(SAGE, "Pond Sage", "effect", "Effect Monster", 4), other(WELL, "Pond Well", false, "Normal"),
        fish(TIDE, "Pond Tide", "effect", "Effect Monster", 4), other(BANK, "Pond Bank", false, "Field"), other(DART, "Pond Dart", false, "Quick-Play"), fish(REED, "Pond Reed", "effect", "Tuner Effect Monster", 1),
    )
    private val pool = pondCards + FxRef.cards
    private val byId: Map<Int, Card> = HashMap<Int, Card>().also { m -> pool.forEach { c -> c.passcodes.forEach { m[it.value] = c } } }

    private val pond: Filter = Filter.NameHas("Pond")
    private val pondMonster: Filter = Filter.All(listOf(pond, Filter.Kind(CardType.MONSTER)))
    private val cast = setOf(Where.HAND, Where.SPELL_ZONE)
    private fun you(a: Area) = Spot(Rel.YOU, a)
    private fun one(card: Int, name: String, vararg e: Effect, summon: SummonRule? = null) = CardScript(card, name = name, effects = e.toList(), summon = summon)
    private fun steps(vararg op: Op) = op.map { Step(it) }
    private val callOut = Op.SpecialSummon(Pick(from = listOf(you(Area.DECK)), where = pondMonster))
    private fun discarding(where: Filter, from: Area = Area.HAND) = one(CALLER, "Pond Caller", Effect("e1", "Call", Kind.ACTIVATION, from = cast, cost = steps(Op.Discard(Pick(from = listOf(you(from)), where = where))), does = steps(callOut)))
    private val counting = one(CALLER, "Pond Caller", Effect("e1", "Call", Kind.ACTIVATION, from = cast, condition = Cond.Count(listOf(you(Area.HAND)), pondMonster), does = steps(callOut)))
    private val pondScripts: List<CardScript> = listOf(
        one(CALLER, "Pond Caller", Effect("e1", "Call", Kind.ACTIVATION, from = cast, does = steps(callOut))),
        one(NET, "Pond Net", Effect("e1", "Net", Kind.ACTIVATION, from = cast, does = steps(Op.Add(Pick(from = listOf(you(Area.DECK)), where = pond))))),
        one(WALL, "Pond Wall", Effect("e1", "Wall", Kind.ACTIVATION, from = setOf(Where.SPELL_ZONE), targets = listOf(Pick(from = listOf(Spot(Rel.THEM, Area.MONSTERS)), bind = "t")), does = steps(Op.Destroy(Pick(ref = "t"))))),
        one(SAGE, "Pond Sage", Effect("e1", "Hush", Kind.QUICK, from = setOf(Where.MONSTER_ZONE), opt = Opt.ByName(), does = steps(Op.Negate()))),
        one(WELL, "Pond Well", Effect("e1", "Well", Kind.ACTIVATION, from = cast, does = steps(Op.Draw(1)))),
        one(DART, "Pond Dart", Effect("e1", "Dart", Kind.ACTIVATION, from = cast, targets = listOf(Pick(from = listOf(Spot(Rel.THEM, Area.MONSTERS)), bind = "t")), does = steps(Op.Destroy(Pick(ref = "t"))))),
        one(BANK, "Pond Bank", Effect("e1", "Bank", Kind.ACTIVATION, from = setOf(Where.HAND, Where.FIELD_ZONE), does = steps(Op.Add(Pick(from = listOf(you(Area.DECK)), where = Filter.Name(FROG)))))),
        one(REED, "Pond Reed", Effect("e1", "Reed", Kind.IGNITION, from = setOf(Where.HAND), cost = steps(Op.Discard(Pick(ref = Pick.SELF))), opt = Opt.ByName(), does = steps(Op.SpecialSummon(Pick(from = listOf(you(Area.HAND)), where = pondMonster))))),
        // Comes to the field in the End Phase of the turn it was summoned: a target may wait for the turn to end.
        one(TIDE, "Pond Tide", Effect("e1", "Tide", Kind.TRIGGER, from = setOf(Where.MONSTER_ZONE), trigger = Trigger(On(Event.END_PHASE), self = false), opt = Opt.PerCopy, does = steps(Op.SpecialSummon(Pick(from = listOf(you(Area.DECK)), where = Filter.Name(SAGE)))))),
    )
    private val refScripts: List<CardScript> = FxRef.cards.mapNotNull { c -> runCatching { FxRef.script(c.id.value) }.getOrNull() }
    private val scripts = (pondScripts + refScripts).associateBy { it.card }

    /** A library: each script with how its card stands in it, and what was played of it. */
    private class Shelf(val scripts: List<CardScript>, val stands: Map<Int, String> = emptyMap(), val played: List<Int> = emptyList()) {
        private fun entry(s: CardScript): FxEntry {
            val warning = FxReport(s.card, listOf(FxFinding(FxLevel.WARNING, "lint-cost", "a warning", "e1")))
            val e = FxEntry(s.card, "h", FxRead.Script(s), report = FxReport(s.card, emptyList()))
            return when (stands[s.card]) {
                null -> e
                "warned" -> e.copy(report = warning)
                "accepted" -> e.copy(report = warning, review = FxReview(card = s.card, accepted = listOf(FxReview.Accepted("lint-cost@e1", "it is"))))
                "broken" -> e.copy(report = FxReport(s.card, listOf(FxFinding(FxLevel.ERROR, "id", "not one", "e1"))))
                "missing" -> FxEntry(s.card)
                "unsupported" -> e.copy(compiled = FxRead.Script(CardScript(s.card, name = s.name, unsupported = listOf("all of it"))))
                else -> error("no such standing")
            }
        }
        private val marks = FxPlayed(marks = played.map { FxPlayed.Mark(it, FxCodec.hash(scripts.first { s -> s.card == it })) })
        val kit: GoldfishKit = GoldfishKit.of(FxTrust(scripts.associate { it.card to entry(it) }, marks) { code -> byId[code]?.id?.value ?: code }, pool)
        val json: JsonObject = buildJsonObject {
            put("cards", buildJsonArray {
                pondCards.filter { c -> scripts.any { it.card == c.id.value } || c.id.value in listOf(FROG, STONE, ELDER) }.forEach { c -> add(buildJsonArray { add(c.id.value); add(c.name); add(c.type); add(c.frameType); add(c.race); add(c.level) }) }
            })
            put("scripts", strings(scripts.map(FxCodec::encode))); put("stands", buildJsonObject { stands.forEach { (c, s) -> put("$c", s) } }); put("played", FxMarks.encode(marks))
        }
    }

    private fun deck(vararg parts: Pair<Int, Int>): List<Int> = parts.flatMap { (code, n) -> List(n) { code } }
    private fun shelfFor(codes: Collection<Int>, stands: Map<Int, String> = emptyMap(), played: List<Int> = emptyList(), vararg instead: CardScript): Shelf {
        val own = instead.associateBy { it.card }
        return Shelf(codes.distinct().sorted().mapNotNull { own[it] ?: scripts[it] }, stands, played)
    }
    private fun deckEl(d: GoldfishDeck): JsonObject = buildJsonObject { put("main", ints(d.main)); put("extra", ints(d.extra)); put("id", d.id); put("fingerprint", d.fingerprint); put("name", d.name); put("also", strings(d.also)) }
    private fun target(name: String, vararg c: BoardCond) = EndBoard("t-$name", name, "toy", c.toList())
    private fun named(code: Int) = byId[code]?.name ?: "#$code"

    // ---- goldfish-board ---------------------------------------------------------------------------------------------

    private val conds: List<BoardCond> = run {
        val filters = listOf(
            Filter.Any, Filter.Name(FxRef.SCOUT), Filter.Name(FxRef.SCOUT_ALT), Filter.NameHas("Example"), Filter.NameHas("example l"), Filter.Kind(CardType.MONSTER), Filter.Kind(CardType.SPELL), Filter.Kind(CardType.TRAP), Filter.Level(Span(4, 4)), Filter.FaceUp, Filter.Controller(Rel.YOU), Filter.NotSelf, Filter.Self, Filter.Lowest(Stat.ATK), Filter.Unknown(JsonObject(emptyMap())),
            Filter.All(listOf(Filter.NameHas("Example"), Filter.Kind(CardType.MONSTER))), Filter.All(emptyList()), Filter.AnyOf(emptyList()), Filter.AnyOf(listOf(Filter.Name(FxRef.CALL), Filter.Frame(CardFrame.XYZ))), Filter.Not(Filter.Kind(CardType.SPELL)), Filter.AnyOf(NeedKind.EXTRA_FRAMES.map { Filter.Frame(it) }), Filter.AnyOf(NeedKind.EXTRA_FRAMES.reversed().map { Filter.Frame(it) }),
        ) + CardFrame.entries.map { Filter.Frame(it) }
        filters.flatMap { f -> listOf(BoardCond.Controls(f), BoardCond.Holds(f), BoardCond.InGy(f), BoardCond.Banished(f)) } + listOf(0, 2, 3, -1).flatMap { n -> listOf(BoardCond.Controls(Filter.Any, n), BoardCond.Holds(Filter.Kind(CardType.MONSTER), n), BoardCond.InGy(Filter.Any, n), BoardCond.Banished(Filter.Any, n), BoardCond.SetCards(n), BoardCond.Interruptions(n)) } +
            listOf(BoardCond.SetCards(), BoardCond.Interruptions(), BoardCond.SetCards(1), BoardCond.Interruptions(4), BoardCond.AnyOf(emptyList()), BoardCond.AnyOf(listOf(BoardCond.SetCards(9), BoardCond.Holds(Filter.Any))), BoardCond.AnyOf(listOf(BoardCond.SetCards(9), BoardCond.Unknown(JsonObject(emptyMap())))), BoardCond.AnyOf(listOf(BoardCond.AnyOf(listOf(BoardCond.InGy(Filter.Name(FxRef.LAMP)), BoardCond.Interruptions(2))))), BoardCond.Unknown(JsonObject(mapOf("t" to JsonPrimitive("later"), "n" to JsonPrimitive(3)))))
    }
    private fun slot(code: Int, index: Int, pos: CardPosition = CardPosition.FACE_UP_ATK, kind: ZoneKind = ZoneKind.MONSTER) = FxRef.Slot(code, index, pos, kind)
    private fun tables(): List<Pair<String, DuelGame>> {
        val r = FxRef
        val down = CardPosition.FACE_DOWN_DEF
        val busy = FxRef.Side(
            hand = listOf(r.SCOUT_ALT, r.CALL, r.LAMP), field = listOf(slot(r.SCOUT, 0), slot(r.KNIGHT, 1, down), slot(r.BRIDGE, 0, kind = ZoneKind.EMZ), slot(r.SNARE, 0, down, ZoneKind.SPELL), slot(r.FLASH, 1, down, ZoneKind.SPELL), slot(r.EDICT, 2, kind = ZoneKind.SPELL), slot(r.GROUNDS, 0, kind = ZoneKind.FIELD)),
            gy = listOf(r.LAMP, r.CALL, r.SNARE), banished = listOf(r.PAWN, r.CALL), deck = listOf(r.SCOUT, r.LAMP, r.CALL), extra = listOf(r.REGENT),
        )
        val theirs = FxRef.Side(hand = listOf(r.WARD), field = listOf(slot(r.WARDEN, 0), slot(r.REGENT, 1), slot(r.DENIAL, 0, down, ZoneKind.SPELL), slot(r.DENIAL, 1, down, ZoneKind.SPELL), slot(r.GROUNDS, 0, down, ZoneKind.FIELD)), gy = listOf(r.ORACLE), deck = listOf(r.PAWN, r.PAWN))
        return listOf("busy" to (busy to theirs), "bare" to (FxRef.Side(deck = listOf(r.PAWN)) to FxRef.Side(deck = listOf(r.PAWN))), "turned" to (theirs to busy)).flatMap { (n, s) -> listOf(1, 2).map { turn -> "$n/$turn" to r.game(s.first, s.second, turn = turn + 1, active = turn % 2).first } }
    }
    private fun drafts(): List<TargetDraft> {
        val needs = listOf(Need(Needed.Card(FxRef.SCOUT)), Need(Needed.Card(FxRef.LAMP), 2), Need(Needed.Kind(NeedKind.EXTRA_MONSTER)), Need(Needed.Kind(NeedKind.SPELL), 3), Need(Needed.Word("Example"), 1), Need(Needed.Word(" "), 5))
        val r = SplitMix(66)
        fun section() = DraftSection(needs.filter { r.below(3) == 0 }.map { it.copy(n = it.n + r.below(3)) }, r.below(3) == 0)
        return listOf(TargetDraft(), TargetDraft(name = " "), TargetDraft(name = " Two and a set ", set = 1), TargetDraft(interruptions = 2, set = 2), TargetDraft(set = -1, interruptions = -2), TargetDraft(name = "n".repeat(130), kept = conds.takeLast(1)), TargetDraft(field = DraftSection(needs.take(1), anyOne = true)), TargetDraft(field = DraftSection(needs), hand = DraftSection(needs), gy = DraftSection(needs.take(1), true)), TargetDraft(field = DraftSection(needs), hand = DraftSection(needs), gy = DraftSection(needs.take(1))), TargetDraft(field = DraftSection(needs, true), interruptions = 1)) +
            (0 until 60).map { TargetDraft(if (it % 3 == 0) "" else "made $it", section(), section(), section(), section(), r.below(4), r.below(3), if (it % 5 == 0) conds.takeLast(2) else emptyList()) }
    }
    private fun draftText(d: TargetDraft): String = buildString {
        fun need(n: Need) = when (val w = n.what) { is Needed.Card -> "card ${w.code}"; is Needed.Kind -> "kind ${w.kind.name}"; is Needed.Word -> "word [${w.word}]" } + " x${n.n}"
        append("[${d.name}] set ${d.set} interruptions ${d.interruptions} kept ${d.kept.size}")
        BoardPlace.entries.forEach { p -> d.section(p).let { s -> append("; ${p.name}${if (s.anyOne) " any" else ""}: ${s.needs.joinToString { need(it) }}") } }
    }

    private fun board(): List<ParityCase> = buildList {
        val all = strings(conds.map { GoldfishCodec.encodeTarget(target("c", it)) })
        for ((name, g) in tables()) for (seat in 0..1) {
            val t = FxTable(g.state, FxFold.fold(g.header, g.played, FxRef.book, FxRef.facts, g.state), FxRef.book, FxRef.facts, g.header.seed)
            val many = listOf(EndBoard("a", "a", "", emptyList()), EndBoard("b", "b", "", conds.take(9)), EndBoard("c", "c", "", listOf(BoardCond.SetCards(1), BoardCond.Interruptions(1))), EndBoard("d", "d", "", conds.takeLast(6)))
            add(case("holds/$name/$seat", "holds", { put("game", DuelCodec.encode(g.record())); put("seat", seat); put("conds", all); put("targets", strings(many.map(GoldfishCodec::encodeTarget))) }, buildJsonObject {
                put("each", conds.joinToString("") { if (BoardCheck.holds(t, seat, it)) "1" else "0" }); put("interruptions", Interruptions.count(t, seat)); put("field", ints(BoardCheck.field(t, seat))); put("set", ints(BoardCheck.set(t, seat)))
                put("met", strings(many.map { "${BoardCheck.met(t, seat, it)} ${BoardCheck.meets(t, seat, it)}" }))
            }))
        }
        for ((i, c) in conds.withIndex()) { val b = target("c", c); add(case("words/$i", "words", { put("target", GoldfishCodec.encodeTarget(b)) }, strings(listOf(BoardCheck.words(b), BoardCheck.words(b, ::named), BoardCheck.words(c, ::named), "${BoardCheck.unread(b)}", BoardCheck.filters(c).joinToString { (_, f) -> FxCodec.encode(CardScript(1, name = "x", effects = listOf(Effect("e1", kind = Kind.IGNITION, does = steps(Op.Send(Pick(where = f))))))) })))) }
        for ((i, b) in listOf(EndBoard("a", "a", ""), target("x", *conds.take(3).toTypedArray()), target("y", *conds.takeLast(4).toTypedArray())).withIndex()) add(case("words of many/$i", "words", { put("target", GoldfishCodec.encodeTarget(b)) }, strings(listOf(BoardCheck.words(b), BoardCheck.words(b, ::named), "", "${BoardCheck.unread(b)}", ""))))
        for ((i, d) in drafts().withIndex()) {
            val made = d.board("id$i", "deck", if (i % 2 == 0) "person" else "ai", 40L + i, ::named)
            add(case("draft/$i", "draft", { put("target", GoldfishCodec.encodeTarget(EndBoard("id$i", d.name, "deck", d.conds(), if (i % 2 == 0) "person" else "ai", 40L + i))) }, buildJsonObject {
                val back = TargetDraft.of(EndBoard("id$i", d.name, "deck", d.conds()))
                put("draft", draftText(back)); put("board", GoldfishCodec.encodeTarget(back.board("id$i", "deck", if (i % 2 == 0) "person" else "ai", 40L + i, ::named))); put("suggested", back.suggestedName(::named)); put("problem", back.problem()); put("conditions", back.conditions)
                check(made.id == "id$i")
            }))
        }
        // Targets the editor did not write: what one section cannot show stays as it is.
        val scout = Filter.Name(FxRef.SCOUT); val lamp = Filter.Name(FxRef.LAMP)
        for ((i, c) in listOf(
            listOf(BoardCond.SetCards(2), BoardCond.SetCards(3), BoardCond.Interruptions(1), BoardCond.Interruptions(2)), listOf(BoardCond.SetCards(0), BoardCond.SetCards(6), BoardCond.SetCards(5), BoardCond.Interruptions(0), BoardCond.Interruptions(6)), listOf(BoardCond.AnyOf(listOf(BoardCond.Controls(scout)))), listOf(BoardCond.AnyOf(listOf(BoardCond.Controls(scout), BoardCond.Holds(lamp)))), listOf(BoardCond.AnyOf(listOf(BoardCond.Controls(scout), BoardCond.Controls(scout, 2)))),
            listOf(BoardCond.AnyOf(listOf(BoardCond.Controls(scout), BoardCond.Controls(lamp))), BoardCond.Controls(Filter.Any)), listOf(BoardCond.Controls(Filter.Any), BoardCond.AnyOf(listOf(BoardCond.Controls(scout), BoardCond.Controls(lamp)))), listOf(BoardCond.AnyOf(listOf(BoardCond.InGy(scout), BoardCond.InGy(lamp))), BoardCond.AnyOf(listOf(BoardCond.InGy(scout), BoardCond.InGy(Filter.Any)))), listOf(BoardCond.AnyOf(listOf(BoardCond.Holds(scout), BoardCond.Holds(Filter.FaceUp)))), listOf(BoardCond.Holds(scout, 5), BoardCond.Holds(lamp, 6), BoardCond.Holds(lamp, 0), BoardCond.Holds(scout)),
        ).withIndex()) { val b = EndBoard("k$i", "kept $i", "deck", c); add(case("kept/$i", "draft", { put("target", GoldfishCodec.encodeTarget(b)) }, buildJsonObject { val d = TargetDraft.of(b); put("draft", draftText(d)); put("board", GoldfishCodec.encodeTarget(d.board(b.id, b.deck, b.by, b.at, ::named))); put("suggested", d.suggestedName(::named)); put("problem", d.problem()); put("conditions", d.conditions) })) }
        for (n in 0..4) for (any in listOf(false, true)) for (kept in 0..1) {
            val d = TargetDraft(field = DraftSection(listOf(FxRef.SCOUT, FxRef.LAMP, FxRef.CALL, FxRef.PAWN).take(n).map { Need(Needed.Card(it)) }, any), kept = conds.takeLast(kept))
            add(case("raw/$n/$any/$kept", "raw", { put("cards", ints(listOf(FxRef.SCOUT, FxRef.LAMP, FxRef.CALL, FxRef.PAWN).take(n))); put("any", any); put("kept", kept) }, buildJsonObject { put("conditions", d.conditions); put("conds", GoldfishCodec.encodeTarget(EndBoard("r", "r", "", d.conds()))); put("suggested", d.suggestedName(::named)); put("problem", d.problem()) }))
        }
        val r = SplitMix(67)
        val whats = listOf(Needed.Card(FxRef.SCOUT), Needed.Card(FxRef.LAMP), Needed.Word("Example"), Needed.Kind(NeedKind.LINK), Needed.Kind(NeedKind.ANY))
        repeat(63) { i ->
            val edits = if (i == 62) listOf("add HAND 0 0", "add HAND 1 0", "count HAND 0 1", "count HAND 1 0", "count HAND 0 -1") else if (i >= 60) listOf("add FIELD 0 0", "add FIELD 1 0", "any FIELD 0 0", if (i == 60) "remove FIELD 1 0" else "count FIELD 0 0", "add FIELD 2 0", "any FIELD 0 0", "count FIELD 0 9") else List(3 + r.below(9)) { listOf("add", "add", "count", "remove", "any", "any off")[r.below(6)] + " " + BoardPlace.entries[if (r.below(3) > 0) 0 else r.below(4)].name + " " + r.below(whats.size) + " " + (r.below(9) - 1) }
            var d = TargetDraft()
            val seen = edits.map { e ->
                val (op, place, what, n) = e.replace("any off", "off").split(" ")
                val p = BoardPlace.valueOf(place)
                d = when (op) { "add" -> d.add(p, whats[what.toInt()]); "count" -> d.count(p, whats[what.toInt()], n.toInt()); "remove" -> d.remove(p, whats[what.toInt()]); "any" -> d.anyOne(p, true); else -> d.anyOne(p, false) }
                draftText(d) + " = ${d.conditions}"
            }
            add(case("edits/$i", "edits", { put("edits", strings(edits.map { it.replace("any off", "off") })) }, strings(seen)))
        }
        add(case("offered", "offered", {}, buildJsonObject {
            put("places", strings(BoardPlace.entries.map { "${it.name} ${it.words}: ${NeedKind.offered(it).joinToString { k -> k.name }}" })); put("kinds", strings(NeedKind.entries.map { "${it.name} ${it.words} ${it.plural} ${BoardCheck.words(target("k", BoardCond.Holds(it.filter)))} ${NeedKind.of(it.filter)?.name}" }))
        }))
    }

    // ---- goldfish-combos --------------------------------------------------------------------------------------------

    private fun comboSeeds() = listOf(
        ComboCodec.encode(ComboBook(listOf(Combo("c1", "Frog and Call", "pond", listOf("Pond Frog", "Pond Caller"), listOf("summon Pond Frog to m1", "u Pond Caller e1"), "a note", 7), Combo("c2", "Bare")))),
        "{}", """{"combos":[{"id":"a","name":"n","glow":1}],"later":true}""", """{"combos":[{"name":"n"}]}""", """{"version":4,"combos":[]}""", "{combos:[{id:a,name:'n',needs:[Frog]}]}", """{"combos":[{"id":"a","name":"n","deckId":null,"steps":["x"],"created":"8"}]}""", """{"combos":null}""", "", "[]", """{"combos":[{"id":1,"name":2}]}""",
    )
    private fun combos(): List<ParityCase> = buildList {
        for ((i, t) in (comboSeeds() + ParityStir.documents("combo book", comboSeeds())).withIndex()) add(case("book/$i", "book", { put("text", t) }, JsonPrimitive(ComboCodec.encode(ComboCodec.decode(t)))))
        for (id in listOf("deck-1", "a b/c", "", "..", "\u00e9_7", "\u0394", "/", "a.json")) add(case("path/$id", "path", { put("id", id) }, JsonPrimitive(ComboCodec.path(id))))
        val main = deck(FROG to 3, CALLER to 3, NET to 3, SAGE to 3, WELL to 2, STONE to 26, ELDER to 1)
        val shelf = shelfFor(main)
        val hands = listOf(listOf(FROG, CALLER, NET, STONE, SAGE), listOf(FROG, FROG, CALLER, WELL, ELDER))
        val asks = listOf(
            listOf("summon Pond Frog to m1", "u Pond Caller e1"), listOf("summon Pond Frog; u Pond Caller e1"), listOf("s Pond Frog m2", "Pond Caller to gy"), listOf("summon Pond Sage", "u Pond Caller e1", "set Pond Net; draw"), listOf("draw 2", "shuffle"), listOf("nonsense"), listOf("summon Pond Frog", "?gy"), listOf("summon Pond Frog", "ruling Pond Frog: it may"), listOf("u Dry Stone e1"),
            listOf("u Pond Caller e9"), listOf("u Pond Net e1", "u Pond Caller e1"), listOf("u Pond Net e1: Pond Sage"), listOf("summon Pond Frog", "summon Pond Frog to m1"), listOf("summon Pond Frog; summon Pond Frog"), listOf("summon Pond Frog", "Pond Frog to gy; Pond Caller to gy; Nobody to gy"), emptyList(), listOf(""), listOf("lp -500", "note done", "end"), listOf("u Pond Caller e1", "dance"), listOf("summon Pond Frog to m1; set Pond Net", "m1 to gy", "Pond Net to gy"), listOf("activate Pond Caller", "resolve"), listOf("table"), listOf("summon Pond Frog", "tribute Pond Frog", "u Pond Caller e1", "u Pond Net e1"),
            // As the log's combos were kept until B1078 and B1079.
            listOf("activate Pond Net from hand to s3", "link Pond Net"), listOf("activate Pond Net from hand to s3", "link Pond Net", "link Pond Net"), listOf("activate Pond Net from hand to s3", "draw", "link Pond Net"),
            listOf("ss Pond Sage from deck def to m2"), listOf("Pond Frog to gy", "bfd Pond Frog from gy"),
        )
        // The engine's memory of the turn, two copies of a name, and a line of several moves before a Shortcut.
        val tried = deck(REED to 3, SAGE to 4, FROG to 3, CALLER to 3, FxRef.TINKER to 2, STONE to 20)
        val taught = shelfFor(tried)
        for ((i, x) in listOf(
            listOf(REED, REED, SAGE, SAGE, FROG) to listOf("u Pond Reed e1", "u Pond Reed e1"), listOf(FROG, CALLER, SAGE, REED, FROG) to listOf("summon Pond Frog; Pond Frog to m3", "u Pond Caller e1"), listOf(FROG, CALLER, SAGE, REED, FROG) to listOf("summon Pond Sage to m1; Pond Sage to m2; Pond Sage to m3", "u Pond Caller e1", "u Pond Reed e1"),
            listOf(FxRef.TINKER, FROG, SAGE, CALLER, STONE) to listOf("summon Example Tinker", "u Example Tinker e1", "u Example Tinker e1"), listOf(FxRef.TINKER, FROG, SAGE, CALLER, STONE) to listOf("summon Example Tinker to m3", "u m3 e1", "m3 to hand", "h5 to m2", "u m2 e1"), listOf(FxRef.TINKER, FROG, SAGE, CALLER, STONE) to listOf("summon Example Tinker to m3", "u Example Tinker e1", "m3 to hand; h5 to m2", "u Example Tinker e1"), listOf(FROG, FROG, FROG, SAGE, SAGE) to listOf("h1 to m1", "h1 to m2", "Pond Frog to gy"), listOf(FROG, FROG, FROG, SAGE, SAGE) to listOf("h1 to m1", "h1 to m2", "h1 to m3", "Pond Frog to gy; Pond Frog to gy"),
        ).withIndex()) for (mode in listOf("none", "written", "first")) {
            val g = MapDealt.game(x.first, tried, taught.kit); val t = GoldfishHands.table(g, taught.kit)
            add(planCase("remembered/$i/$mode", taught, g, t, x.second, mode))
        }
        for ((h, hand) in hands.withIndex()) {
            val g = MapDealt.game(hand, main, shelf.kit)
            val t = GoldfishHands.table(g, shelf.kit)
            for ((n, needs) in listOf(listOf("Pond Frog", "Pond Caller"), listOf("frog", "frog"), listOf("Pond Frog", "Pond Frog", "Pond Frog"), emptyList(), listOf(""), listOf("Nobody", "stone"), listOf("pond", "Pond Frog", "Pond Caller"), listOf("Pond Caller", "pond", "Pond Frog"), listOf("pond", "pond", "pond", "pond", "pond")).withIndex())
                add(case("missing/$h/$n", "missing", { put("kit", shelf.json); put("game", DuelCodec.encode(g.record())); put("needs", strings(needs)) }, strings(ComboRunner.missing(t.state, 0, Combo("a", "a", needs = needs), shelf.kit.catalog))))
            for ((i, steps) in asks.withIndex()) for (mode in listOf("none", "written", "first")) add(planCase("plan/$h/$i/$mode", shelf, g, t, steps, mode))
        }
    }
    private fun planCase(name: String, shelf: Shelf, g: DuelGame, t: FxTable, steps: List<String>, mode: String): ParityCase {
        val sc = if (mode == "none") null else Shortcuts(shelf.kit.book, shelf.kit.facts, t.fx, resolveAtOnce = true)
        val run = ComboRunner.plan(t.state, 0, steps, shelf.kit.catalog, g.header.seed, sc, if (mode == "first") Chooser.FIRST else null)
        return case(name, "plan", { put("kit", shelf.json); put("game", DuelCodec.encode(g.record())); put("steps", strings(steps)); put("mode", mode) }, buildJsonObject {
            put("steps", strings(run.steps.map { (s, a) -> "$s = ${ParityDuel.actionJson(a.firstOrNull() ?: return@map "$s = nothing")} of ${a.size}" })); put("stopped", run.stoppedAt); put("problem", run.problem)
            put("tags", strings(run.steps.indices.map { k -> run.tags(k).joinToString { "${it?.uid}/${it?.effect}/${it?.part}" } })); put("ok", run.ok)
        })
    }

    /** A hand chosen, dealt as the goldfish deals: the rest of the deck under it as listed. */
    private object MapDealt {
        fun game(hand: List<Int>, main: List<Int>, kit: GoldfishKit): DuelGame {
            val rest = main.toMutableList().also { r -> hand.forEach { r.remove(it) } }
            // The first deal dealt is the deck as listed: a run's own, laid the hand on top of.
            val header = DuelHeader(id = "combo", seed = 11L, seats = listOf(SeatSetup(main = (hand + rest).map(kit::canonical)), SeatSetup()), first = 0, solo = true, handSize = 0)
            val base = DuelGame(header, emptyList(), 0, DuelSetup.initial(header), 0)
            return base.act(listOf(DuelAction.Draw(0, hand.size), DuelAction.Phase(DuelPhase.MAIN1)), null).game
        }
    }

    // ---- goldfish-run -----------------------------------------------------------------------------------------------

    private val two = target("two", BoardCond.Controls(pondMonster, 2))
    private val mainPond = deck(FROG to 3, CALLER to 3, STONE to 34)
    private class Run(val name: String, val setup: GoldfishSetup, val shelf: Shelf, val replays: List<Int> = listOf(0, 1, 2))
    private fun pondRun(name: String, main: List<Int>, t: EndBoard, hands: Int = 30, seed: Long = 7, stands: Map<Int, String> = emptyMap(), played: List<Int> = emptyList(), vararg instead: CardScript, setup: (GoldfishSetup) -> GoldfishSetup = { it }) =
        Run(name, setup(GoldfishSetup(GoldfishDeck(main, id = "pond", fingerprint = "print", name = "Pond"), t, hands = hands, seed = seed, budget = 2_000)), shelfFor(main, stands, played, *instead))

    private fun combo(vararg steps: String, needs: List<String> = listOf("Pond Frog", "Pond Caller"), id: String = "c1", name: String = "Frog and Call") = Combo(id, name, "pond", needs, steps.toList())

    private fun chosenRuns(): List<Run> = buildList {
        add(pondRun("first", mainPond, two)); add(pondRun("second", mainPond, two) { it.copy(first = false) }); add(pondRun("plain", mainPond, two) { it.copy(reduce = false) }); add(pondRun("deal one", mainPond, two) { it.copy(deal = 1) })
        add(pondRun("no fewer than one hand", mainPond, two) { it.copy(hands = 0) }); add(pondRun("a seed below nought", mainPond, two, seed = -3)); add(pondRun("a card taken in turn", mainPond, target("frog", BoardCond.Controls(Filter.Name(FROG)))))
        for (budget in listOf(1, 3, 6, 20)) add(pondRun("budget $budget", mainPond, two, hands = 12) { it.copy(budget = budget) }); for (depth in listOf(0, 1, 2, 4)) add(pondRun("depth $depth", mainPond, two, hands = 12) { it.copy(depth = depth) })
        val walls = deck(WALL to 6, DART to 4, BANK to 3, STONE to 27)
        add(pondRun("an interruption set", walls, target("one", BoardCond.Interruptions(1)))); add(pondRun("two interruptions set", walls, target("two set", BoardCond.Interruptions(2)))); add(pondRun("three set", walls, target("three", BoardCond.SetCards(3)))); add(pondRun("one or the other", walls, target("or", BoardCond.AnyOf(listOf(BoardCond.SetCards(2), BoardCond.Holds(Filter.Name(BANK), 2)))))); add(pondRun("nothing to set for", walls, target("wall", BoardCond.InGy(Filter.Name(WALL)))))
        add(pondRun("a field spell", deck(BANK to 6, FROG to 6, STONE to 28), target("held", BoardCond.Holds(Filter.Name(FROG), 2), BoardCond.Controls(Filter.Name(BANK)))))
        add(pondRun("the order read", deck(FROG to 3, CALLER to 3, WELL to 5, STONE to 29), two, hands = 14)); add(pondRun("the end of the turn", deck(TIDE to 6, SAGE to 3, STONE to 31), target("sage", BoardCond.Controls(Filter.Name(SAGE)), BoardCond.Interruptions(1)), hands = 16))
        add(pondRun("the end of the turn waits for more", deck(TIDE to 8, SAGE to 3, CALLER to 6, STONE to 23), target("sages", BoardCond.Controls(Filter.Name(SAGE), 2)), hands = 10))
        val busy = deck(FROG to 3, CALLER to 3, NET to 4, SAGE to 3, REED to 3, WALL to 3, STONE to 21)
        val both = target("a hush and two", BoardCond.Interruptions(1), BoardCond.Controls(pondMonster, 2))
        add(pondRun("a deck", busy, both, hands = 40)); add(pondRun("a deck, second", busy, both, hands = 30, seed = 19) { it.copy(first = false) }); add(pondRun("a deck, warned and played", busy, both, stands = mapOf(CALLER to "warned", NET to "accepted"), played = listOf(NET, SAGE))); add(pondRun("a deck, some written badly", busy, both, stands = mapOf(NET to "broken", REED to "unsupported", SAGE to "missing"))); add(pondRun("a deck, held out", busy, target("held", BoardCond.Holds(pondMonster, 3)), hands = 8))
        add(pondRun("any card discarded", busy, two, instead = arrayOf(discarding(Filter.Any)))); add(pondRun("a pond card discarded", deck(CALLER to 4, ELDER to 10, SAGE to 3, STONE to 23), target("sage", BoardCond.Controls(Filter.Name(SAGE))), instead = arrayOf(discarding(pond)))); add(pondRun("monsters counted", deck(CALLER to 4, ELDER to 10, SAGE to 3, STONE to 23), target("sage", BoardCond.Controls(Filter.Name(SAGE))), instead = arrayOf(counting)))
        val three = one(NET, "Pond Net", Effect("e1", "Net", Kind.ACTIVATION, from = cast, does = steps(Op.Add(Pick(n = 3, from = listOf(you(Area.DECK)), where = pond)))))
        val shed = one(NET, "Pond Net", Effect("e1", "Net", Kind.ACTIVATION, from = cast, does = steps(Op.Send(Pick(n = 2, upTo = true, from = listOf(you(Area.HAND)), where = pond)))))
        val wide = pondCards.map { it.id.value }.filter { it != STONE }.flatMap { listOf(it, it) } + deck(STONE to 6)
        add(pondRun("more answers than are tried", wide, target("never", BoardCond.Banished(pond)), hands = 5, instead = arrayOf(three)) { it.copy(budget = 300, reduce = false) }); add(pondRun("fewer cards nearer the target", deck(NET to 5, FROG to 8, SAGE to 5, STONE to 6), target("sent", BoardCond.InGy(Filter.Name(FROG), 2)), hands = 12, instead = arrayOf(shed)))
        add(pondRun("one choice of more answers than are tried", deck(NET to 2) + pondCards.map { it.id.value }.filter { it != NET && it != STONE }.flatMap { listOf(it, it) } + deck(STONE to 4), target("never", BoardCond.Banished(pond)), hands = 6, stands = pondScripts.map { it.card }.filter { it != NET }.associateWith { "missing" }, instead = arrayOf(three)) { it.copy(budget = 3_000) })
        add(pondRun("an inert card the only choice", deck(REED to 5, ELDER to 6, STONE to 10), target("four", BoardCond.Controls(Filter.Level(Span(4, 4)))), hands = 14)); add(pondRun("a Set monster", deck(SAGE to 6, FROG to 3, STONE to 12), target("any", BoardCond.Holds(pond))) { it.copy(combo = combo("set Pond Sage", needs = listOf("Pond Sage")), hands = 8) })
        // Recorded lines, on a deck that holds little else.
        val lean = deck(FROG to 5, CALLER to 5, WALL to 3, NET to 3, STONE to 8, SAGE to 2)
        fun played(name: String, c: Combo, t: EndBoard = two, main: List<Int> = lean, hands: Int = 16, stands: Map<Int, String> = emptyMap(), budget: Int = 2_000, extra: List<Int> = emptyList()) = add(Run("combo, $name", GoldfishSetup(GoldfishDeck(main, extra, id = "pond", fingerprint = "print", name = "Pond"), t, hands = hands, seed = 9, combo = c, budget = budget), shelfFor(main + extra, stands)))
        val scoutsAndCalls = deck(FxRef.SCOUT to 8, FxRef.CALL to 8, FxRef.LAMP to 4)
        played("two steps", combo("summon Pond Frog to m1", "u Pond Caller e1")); played("by hand", combo("summon Pond Frog", "activate Pond Caller", "special Pond Sage from deck to m2")); played("moved again", combo("summon Pond Frog to m1; Pond Frog to m3", "u Pond Caller e1")); played("a link said again", combo("summon Pond Frog to m1", "activate Pond Caller from hand to s3", "link Pond Caller", "special Pond Sage from deck to m2")); played("one line", combo("summon Pond Frog to m1; set Pond Wall", needs = listOf("Pond Frog", "Pond Wall")), target("set", BoardCond.SetCards(1))); played("set at the end", combo("summon Pond Frog", needs = listOf("Pond Frog", "Pond Wall")), target("frog", BoardCond.Controls(Filter.Name(FROG)), BoardCond.Interruptions(1)))
        for (budget in listOf(1, 3, 4, 5, 6, 7, 8, 10, 14)) played("budget $budget", combo("summon Pond Frog to m1", "u Pond Caller e1"), hands = 8, budget = budget)
        val reeds = deck(REED to 8, SAGE to 6, FROG to 4, STONE to 3)
        played("once a turn", combo("u Pond Reed e1", "u Pond Reed e1", needs = listOf("Pond Reed", "Pond Reed")), main = reeds); played("a Set monster not a summoned one", combo("set Pond Sage", needs = listOf("Pond Sage")), main = reeds, t = target("up", BoardCond.Controls(Filter.Name(SAGE)))); played("an inert card activated in the hand", combo("activate Pond Reed", needs = listOf("Pond Reed")), main = reeds, stands = mapOf(REED to "broken"))
        val tides = deck(TIDE to 8, SAGE to 4, STONE to 8)
        for (budget in 1..9) played("the End Phase, budget $budget", combo("summon Pond Tide", needs = listOf("Pond Tide")), main = tides, t = target("sage", BoardCond.Controls(Filter.Name(SAGE))), hands = 5, budget = budget)
        played("used twice", combo("summon Example Tinker", "u Example Tinker e1", "u Example Tinker e1", needs = listOf("Example Tinker")), main = deck(FxRef.TINKER to 8, CALLER to 6, FROG to 4, STONE to 2), t = target("tinker", BoardCond.Controls(Filter.Name(FxRef.TINKER))))
        played("sent twice", combo("summon Example Lamp", "u Example Lamp e1", "u Example Lamp e1", needs = listOf("Example Lamp")), main = deck(FxRef.LAMP to 8, FxRef.SCOUT to 4, CALLER to 4, FROG to 3), t = target("lamp", BoardCond.Controls(Filter.Name(FxRef.LAMP)))); played("sent once", combo("summon Example Lamp", "u Example Lamp e1", needs = listOf("Example Lamp")), main = deck(FxRef.LAMP to 8, FxRef.SCOUT to 4, CALLER to 4, FROG to 3), t = target("lamp", BoardCond.Controls(Filter.Name(FxRef.LAMP))))
        played("an inert card not in every hand", combo("summon Pond Elder", needs = listOf("Pond Elder")), main = deck(ELDER to 2, FROG to 8, CALLER to 6, STONE to 14)); played("an Extra Deck monster", combo("summon Example Scout", "u Example Call e1", "link Example Bridge with Example Scout and Example Lamp", needs = listOf("Example Scout", "Example Call")), main = scoutsAndCalls, t = target("bridge", BoardCond.Controls(Filter.Name(FxRef.BRIDGE))), extra = listOf(FxRef.BRIDGE, FxRef.SPIDER))
        add(pondRun("combo, a cost of any card", lean, two, hands = 12, seed = 9, instead = arrayOf(discarding(Filter.Any))) { it.copy(combo = combo("summon Pond Frog", "u Pond Caller e1")) })
        val scouts = deck(FxRef.SCOUT to 6, FxRef.LAMP to 4, FxRef.CALL to 4, STONE to 8)
        played("an effect owed at the turn's end", combo("summon Example Scout", needs = listOf("Example Scout")), main = scouts, t = target("lamp", BoardCond.Holds(Filter.Name(FxRef.LAMP), 2))); played("not made by the engine", combo("Pond Frog to gy")); played("not read", combo("dance")); played("a question", combo("?hand")); played("nothing", combo()); played("never held", combo("summon Pond Frog", needs = listOf("Nobody"))); played("out of budget", combo("summon Pond Frog to m1", "u Pond Caller e1"), budget = 2); played("board not met", combo("summon Pond Frog"))
        played("an inert card summoned", combo("summon Dry Stone", needs = listOf("Dry Stone"))); played("an inert card activated", combo("activate Pond Net", needs = listOf("Pond Net")), stands = mapOf(NET to "broken")); played("inert cards moved", combo("Dry Stone to gy", needs = listOf("Dry Stone"))); played("inert, tributed", combo("tribute Dry Stone", needs = listOf("Dry Stone"))); played("the order read", combo("u Pond Well e1", needs = listOf("Pond Well")), main = deck(FROG to 3, WELL to 6, STONE to 31), t = target("a frog", BoardCond.Holds(Filter.Name(FROG))))
        // The reference deck, whose Extra Deck the search summons from.
        val r = FxRef
        val bench = deck(r.SCOUT to 3, r.LAMP to 2, r.CALL to 2, r.ECHO to 3, r.MANDATE to 2, r.EMBER to 2, r.PAWN to 3, r.SPRITE to 2, r.BEACON to 2, r.TINKER to 2, r.WARDEN to 2, r.OFFERING to 2, r.RALLY to 2, r.SEEDS to 1, r.SNARE to 2, r.FLASH to 1, STONE to 7)
        val extra = listOf(r.BRIDGE, r.ARCH, r.SPIDER, r.PALADIN, r.REGENT, r.LORD, r.CHIMERA)
        val boss = target("An Extra Deck monster and an interruption", BoardCond.Controls(Filter.AnyOf(listOf(Filter.Frame(CardFrame.SYNCHRO), Filter.Frame(CardFrame.XYZ), Filter.Frame(CardFrame.LINK)))), BoardCond.Interruptions(1))
        for (seed in listOf(7L, 8L)) add(Run("the reference deck/$seed", GoldfishSetup(GoldfishDeck(bench, extra, "fixture", name = "Fixture"), boss, hands = 6, seed = seed, budget = 500), shelfFor(bench + extra), listOf(0)))
        add(Run("another printing", GoldfishSetup(GoldfishDeck(bench.map { if (it == r.SCOUT) r.SCOUT_ALT else it }, extra), target("paladin", BoardCond.Controls(Filter.Name(r.PALADIN))), hands = 4, seed = 3, budget = 500), shelfFor(bench + extra), listOf(0)))
    }

    /** Decks nobody thought of: some of every card with a script, a target drawn from them, a few hands. */
    private fun drawnRuns(): List<Run> = (0 until 70).map { i ->
        val r = SplitMix(6_600L + i)
        val pondOnly = r.below(2) == 0
        val from = if (pondOnly) pondScripts.map { it.card } + listOf(FROG, FROG, ELDER) else (refScripts.map { it.card }.filter { FxRef.facts[it]?.extraDeck != true } + listOf(FxRef.PAWN, FROG, CALLER, SAGE))
        val some = List(4 + r.below(5)) { r.of(from) }.distinct()
        val main = some.flatMap { c -> List(2 + r.below(4)) { c } } + List(8) { STONE }
        val extra = if (pondOnly) emptyList() else refScripts.map { it.card }.filter { FxRef.facts[it]?.extraDeck == true && r.below(2) == 0 }
        fun filter(): Filter = when (r.below(6)) { 0 -> Filter.Name(r.of(some)); 1 -> pondMonster; 2 -> Filter.NameHas("Example"); 3 -> Filter.Kind(CardType.MONSTER); 4 -> Filter.Frame(r.of(CardFrame.entries)); else -> Filter.AnyOf(listOf(Filter.Name(r.of(some)), Filter.Name(r.of(some)))) }
        fun cond(): BoardCond = when (r.below(8)) { 0, 1, 2 -> BoardCond.Controls(filter(), 1 + r.below(2)); 3 -> BoardCond.Holds(filter(), 1 + r.below(3)); 4 -> BoardCond.InGy(filter()); 5 -> BoardCond.Interruptions(1 + r.below(2)); 6 -> BoardCond.SetCards(1 + r.below(2)); else -> BoardCond.AnyOf(listOf(BoardCond.Banished(filter()), BoardCond.Controls(filter(), 2), BoardCond.SetCards(2))) }
        val goal = target("drawn $i", *List(1 + r.below(2)) { cond() }.toTypedArray())
        val stands = some.filter { r.below(6) == 0 }.associateWith { r.of(listOf("warned", "accepted", "broken", "missing", "unsupported")) }
        Run("drawn/$i", GoldfishSetup(GoldfishDeck(main, extra, id = "d$i"), goal, first = r.below(3) > 0, hands = 5, seed = r.next(), budget = 250, reduce = r.below(4) > 0), shelfFor(main + extra, stands, some.filter { r.below(3) == 0 && scripts[it] != null }), listOf(0, 3))
    }

    private fun setupEl(s: GoldfishSetup): JsonObject = buildJsonObject {
        put("deck", deckEl(s.deck)); put("target", GoldfishCodec.encodeTarget(s.target)); put("first", s.first); put("hands", s.hands); put("seed", "${s.seed}"); put("budget", s.budget); put("depth", s.depth); put("reduce", s.reduce); put("deal", s.deal)
        put("combo", s.combo?.let { c -> ComboCodec.encode(ComboBook(listOf(c))) })
    }
    private fun foundText(f: GoldfishSearch.Found): JsonArray = strings(listOf("${f.end.name} ${f.moves} sets ${f.sets} known ${f.board?.fx?.setCards?.sorted().orEmpty()}") + f.line.map { s -> "${s.seat} ${s.move} ${s.answers} ${s.card} touched ${s.touched.toList()} effects ${s.effects.toList()}" })

    private fun runs(): List<ParityCase> = buildList {
        for ((i, run) in (chosenRuns() + drawnRuns()).withIndex()) {
            val kit = run.shelf.kit
            val no = Goldfish.refusal(run.setup, kit)
            add(case("run/${run.name}", "run", { put("kit", run.shelf.json); put("setup", setupEl(run.setup)); put("replays", ints(run.replays)); put("threads", i % 9 == 0) }, if (no != null) JsonPrimitive(no.why) else buildJsonObject {
                val r = Goldfish.runHere(run.setup, kit, now = 77)
                put("result", GoldfishCodec.encodeResult(r.copy(ms = 0))); put("words", strings(GoldfishWords.all(r, kit::name) { c -> run.setup.deck.main.count { it == c } }))
                put("replays", buildJsonArray { for (k in run.replays) { val x = GoldfishReplay.of(run.setup, kit, k); add(buildJsonObject { put("found", foundText(x.found)); put("skeleton", x.skeleton); put("problem", x.problem); put("game", sha(DuelCodec.encode(x.game.record()))); put("at", "${x.game.floor} ${x.game.cursor}") }) } })
            }))
        }
        val shelf = shelfFor(mainPond, mapOf(CALLER to "broken"))
        fun no(name: String, t: EndBoard, main: List<Int> = mainPond, first: Boolean = true) = GoldfishSetup(GoldfishDeck(main), t, first = first).let { s ->
            add(case("refusal/$name", "refusal", { put("kit", shelf.json); put("setup", setupEl(s)) }, Goldfish.refusal(s, shelf.kit)?.let { n -> strings(listOf(n.what, n.name, n.cards.joinToString(), n.why)) } ?: JsonNull))
        }
        val stone = Filter.Name(STONE); val frog = Filter.Name(FROG); val caller = Filter.Name(CALLER)
        no("none", two); no("no conditions", target("empty")); no("a newer condition", target("new", BoardCond.Controls(frog), BoardCond.AnyOf(listOf(BoardCond.Unknown(JsonObject(emptyMap())))))); no("an inert card", target("stone", BoardCond.Controls(stone))); no("two inert cards", target("both", BoardCond.InGy(stone), BoardCond.Banished(caller), BoardCond.Controls(stone, 2))); no("an inert card held", target("held", BoardCond.Holds(stone)))
        no("one of two", target("or", BoardCond.AnyOf(listOf(BoardCond.Controls(stone), BoardCond.Controls(frog))))); no("one or a hand", target("or", BoardCond.AnyOf(listOf(BoardCond.Controls(stone), BoardCond.Holds(frog))))); no("one of either", target("either", BoardCond.Controls(Filter.AnyOf(listOf(stone, caller))))); no("one or any", target("any", BoardCond.Controls(Filter.AnyOf(listOf(stone, Filter.Any))))); no("both at once", target("all", BoardCond.Controls(Filter.All(listOf(stone, Filter.FaceUp))))); no("none of either", target("empty", BoardCond.Controls(Filter.AnyOf(emptyList())), BoardCond.AnyOf(emptyList())))
        for (n in 4..6) for (f in listOf(true, false)) no("$n cards, ${if (f) "first" else "second"}", two, List(n) { FROG }, f)
        for ((n, m) in listOf("pond" to mainPond, "short" to listOf(FROG, CALLER, FROG), "one" to listOf(FROG))) for (k in listOf(0, 1, 77, -1)) for (deal in 0..2) for (f in listOf(true, false)) {
            val g = GoldfishHands.game(m, listOf(FxRef.BRIDGE), 12L + k, k, f, "A name", deal)
            add(case("game/$n/$k/$deal/$f", "game", { put("main", ints(m)); put("extra", ints(listOf(FxRef.BRIDGE))); put("seed", "${12L + k}"); put("k", k); put("first", f); put("deal", deal) }, strings(listOf("${g.floor} ${g.cursor}", sha(DuelCodec.encode(g.record())), GoldfishHands.hand(m, 12L + k, k, f, deal).joinToString()))))
        }
        // A deck with one card in another's place, each new copy dealt where the one it replaced was.
        val swapped = mainPond.map { if (it == FROG) FxRef.WARD else it }
        for (k in 0..3) for (f in listOf(true, false)) {
            val g = GoldfishHands.game(swapped, listOf(FxRef.BRIDGE), 12L + k, k, f, "A name", keyAs = mainPond)
            add(case("game/keyed/$k/$f", "game", { put("main", ints(swapped)); put("extra", ints(listOf(FxRef.BRIDGE))); put("seed", "${12L + k}"); put("k", k); put("first", f); put("deal", GoldfishHands.DEAL); put("keyAs", ints(mainPond)) }, strings(listOf("${g.floor} ${g.cursor}", sha(DuelCodec.encode(g.record())), GoldfishHands.hand(swapped, 12L + k, k, f, GoldfishHands.DEAL, mainPond).joinToString()))))
        }
        add(case("constants", "constants", {}, buildJsonObject {
            put("hands", ints(listOf(Goldfish.DESK_HANDS, Goldfish.PHONE_HANDS, Goldfish.MOST_HANDS))); put("search", ints(listOf(GoldfishSearch.DEFAULT_DEPTH, GoldfishSearch.DEFAULT_BUDGET, GoldfishPlan.MATCH_DEPTH)))
            put("kept", ints(listOf(GoldfishDoc.VERSION, GoldfishDoc.MOST_RESULTS, GoldfishDoc.MOST_TARGETS, TargetDraft.MOST))); put("follow", ints(listOf(LineFollow.BUDGET, LineFollow.MOST_FILLERS, LineFollow.FINISH_DEPTH, LineCheck.BUDGET, LineCheck.SEEDS)))
            put("setup", setupEl(GoldfishSetup(GoldfishDeck(mainPond), two)))
        }))
        for (c in listOf(-1, 0, 1, 2, 8, 200)) add(case("workers/$c", "workers", { put("cores", c) }, JsonPrimitive((c - 1).coerceAtLeast(1))))
    }

    // ---- goldfish-store ---------------------------------------------------------------------------------------------

    private fun made(i: Int, r: SplitMix): GoldfishResult {
        val hands = r.of(listOf(0, 1, 7, 40, 1999, 20_000))
        val reached = if (hands == 0) 0 else r.below(hands + 1); val undecided = if (r.below(2) == 0) 0 else r.below(hands - reached + 1)
        fun codes() = List(r.below(3)) { r.of(listOf(FROG, CALLER, STONE, FxRef.SCOUT, 900_000_999)) }.distinct()
        return GoldfishResult(
            deck = r.of(listOf("", "print", "older")), library = r.of(listOf("", "lib", "another")), target = target("made $i", conds[r.below(conds.size)]), first = r.below(2) == 0, hands = hands, seed = r.next(), budget = 20_000, reached = reached, noLine = hands - reached - undecided, undecided = undecided, unknown = codes(), heldUnknown = if (r.below(2) == 0) 0 else r.below(hands + 1), touchedUnknown = r.below(3),
            notComputable = List(r.below(2)) { NotComputable("c1", "A line", codes(), "It cannot.") }, lines = List(r.below(3)) { k -> LineCount("Pond Frog $k", 1 + r.below(2_000), "c1".takeIf { r.below(3) == 0 }, codes(), codes()) }, outcomes = List(r.below(5)) { k -> HandOutcome(k, codes(), codes(), r.of(HandEnd.entries), r.below(3).takeIf { it > 0 }, r.below(9), r.below(2) == 0, r.below(2) == 0) },
            ms = r.below(4).toLong() * 1_000, used = codes(), warned = codes(), playedByYou = r.below(3), deckId = "d".takeIf { r.below(2) == 0 }, combo = "c1".takeIf { r.below(3) == 0 }, ordered = r.below(2) == 0, depth = r.of(listOf(0, 60, 7, -1)), at = r.below(3).toLong(), engine = r.below(4), name = r.of(listOf("", "kept")), deal = r.of(listOf(1, 2)),
        )
    }
    private fun docSeeds(): List<String> {
        val r = SplitMix(65)
        val doc = GoldfishDoc(deck = "d", targets = listOf(two, target("other", *conds.takeLast(5).toTypedArray())), results = listOf(made(0, r), made(1, r)))
        return listOf(
            GoldfishCodec.encode(doc), "{}", "", "null", "[]", """{"version":3,"deck":"d","glow":1,"targets":[{"id":"a","name":"n","deck":"d","all":[{"t":"controls"},{"t":"later","n":2},{"n":1},7,{"t":"set","n":"2"},{"t":"any-of"}],"by":"ai","at":9}]}""", """{"targets":[{"id":"a","name":"n"}]}""", """{"targets":null}""", """{"results":[{"deck":"","library":"","target":{"id":"a","name":"n","deck":"d"},"first":true,"hands":1,"seed":1,"budget":1,"reached":0,"noLine":1,"undecided":0,"outcomes":[{"index":0,"hand":[1],"end":"LATER"}]}]}""",
            """{"results":[{"deck":"","library":"","target":{"id":"a","name":"n","deck":"d"},"first":true,"hands":1,"seed":-9223372036854775808,"budget":1,"reached":0,"noLine":1,"undecided":0,"outcomes":[{"index":0,"hand":[1],"end":"NO_LINE","line":null}],"deckId":null,"lines":[{"skeleton":"x","count":1}]}]}""", """{"results":[{"deck":"d"}]}""",
        )
    }
    private fun store(): List<ParityCase> = buildList {
        for ((i, t) in (docSeeds() + ParityStir.documents("goldfish file", docSeeds())).withIndex()) add(case("doc/$i", "doc", { put("text", t) }, JsonPrimitive(GoldfishCodec.encode(GoldfishCodec.decode(t)))))
        add(case("doc/none", "doc", { put("text", null as String?) }, JsonPrimitive(GoldfishCodec.encode(GoldfishCodec.decode(null)))))
        val targets = listOf(GoldfishCodec.encodeTarget(two), """{"id":"a","name":"n","deck":"d","all":[{"t":"holds","where":{"t":"later"},"n":2}]}""", """{"id":"a"}""", "x", "", """{"id":"a","name":"n","deck":"d","all":{}}""", """{"t":1,"id":"a","name":"n","deck":"d","later":0}""")
        for ((i, t) in (targets + ParityStir.documents("a target", targets)).withIndex()) add(case("target/$i", "target", { put("text", t) }, JsonPrimitive(GoldfishCodec.decodeTarget(t)?.let(GoldfishCodec::encodeTarget))))
        for (id in listOf("deck-1", "a b/c", "", "..", "\u00e9_7", "/", "a.json", " ")) add(case("path/$id", "path", { put("id", id) }, JsonPrimitive(GoldfishCodec.path(id))))
        for (n in listOf(0, 1, 39, 40, 41)) add(case("targets/$n", "targets", { put("n", n) }, buildJsonObject {
            var d = GoldfishDoc(deck = "d"); repeat(n) { d = GoldfishCodec.putTarget(d, two.copy(id = "t$it")) }
            fun ids(x: GoldfishDoc) = x.targets.joinToString { "${it.id}:${it.name}" }
            put("ids", ids(d)); put("again", ids(GoldfishCodec.putTarget(d, two.copy(id = "t1", name = "again")))); put("dropped", ids(GoldfishCodec.dropTarget(d, "t1"))); put("found", d.target("t1")?.name)
        }))
        val r = SplitMix(64)
        val all = List(60) { made(it, r) } + made(60, r).copy(hands = 0, reached = 3, noLine = 1, undecided = 2, heldUnknown = 1, unknown = listOf(FROG), touchedUnknown = 1)
        for (n in listOf(0, 1, 20, 23)) add(case("keep/$n", "keep", { put("results", strings(all.take(n).map(GoldfishCodec::encodeResult))) }, buildJsonObject { val d = all.take(n).fold(GoldfishDoc()) { d, x -> GoldfishCodec.keep(d, x) }; put("kept", d.results.joinToString { it.target.name }); put("newest", GoldfishBrowse.newestFirst(d.results).joinToString { it.target.name }) }))
        val picks = HandEnd.entries.map { HandPick.End(it) } + listOf(HandPick.Line(0), HandPick.Line(1), HandPick.Line(9), HandPick.Line(-1), HandPick.HeldUnknown, HandPick.TouchedUnknown)
        for ((i, x) in all.withIndex()) add(case("result/$i", "result", { put("text", GoldfishCodec.encodeResult(x)); put("copies", i % 4) }, buildJsonObject {
            put("words", strings(GoldfishWords.all(x) + GoldfishWords.all(x, ::named) { c -> (c + i) % 4 })); put("rate", ParityJson.double(x.rate)); put("titles", strings(picks.map { GoldfishBrowse.title(x, it) })); put("hands", strings(picks.map { p -> GoldfishBrowse.hands(x, p).joinToString { GoldfishBrowse.handName(it) } }))
            put("said", strings(listOf(GoldfishBrowse.keptWords(x), GoldfishBrowse.replayName(x, i)))); put("shares", GoldfishBrowse.shares(x).let { s -> JsonArray(listOf(s.first, s.second, s.third).map { ParityJson.double(it) }) })
            put("stale", strings(listOf(GoldfishBrowse.stale(x, "print", "lib"), GoldfishBrowse.stale(x, "print", "lib", setOf("older")), GoldfishBrowse.stale(x, "", "")).map { it.joinToString() }))
            put("setup", buildJsonArray { for (d in listOf(GoldfishDeck(mainPond, fingerprint = "print"), GoldfishDeck(mainPond, fingerprint = "print", also = setOf("older")))) add(GoldfishBrowse.setup(x, d).let { (s, why) -> if (s == null) JsonPrimitive(why) else setupEl(s) }) })
        }))
        add(case("explained", "explained", {}, strings(picks.map(GoldfishBrowse::explain))))
        for ((d, ms) in listOf(0 to 0L, 5 to 0L, 5 to -3L, 5 to 1000L, 7 to 3000L, 1999 to 200_000L, 2000 to 200_000L, 20_000 to 1L, 1 to 30_000L, 1234 to 5_678L)) add(case("progress/$d/$ms", "progress", { put("done", d); put("ms", ms) }, JsonPrimitive(GoldfishBrowse.progressWords(GoldfishProgress(d, 20_000, d / 3, ms)))))
        for (t in listOf("", " ", "7", " 7 ", "-7", "+7", "9223372036854775807", "9223372036854775808", "1,000", "0", "20000", "20,000", "20001", "x", "1.0", "\u0667", ",", "1 000", "\u00a05")) add(case("typed/$t/${t.length}", "typed", { put("text", t) }, strings(listOf(GoldfishBrowse.seedOf(t)?.toString(), GoldfishBrowse.handsOf(t)?.toString()))))
        add(case("numbers", "numbers", {}, strings(listOf(0.0, 0.5, 0.0005, 0.00049, 0.6312, 1.0, -0.0123, 12.34567).map(GoldfishWords::pct) + listOf(0, 7, 999, 1000, 20_000, 1_234_567, -1_234).map(GoldfishWords::count) + listOf(0 to 0, 0 to 5, 5 to 5, 3 to 40, 1262 to 2000).map { (a, b) -> GoldfishWords.interval(a, b) })))
    }

    // ---- line-follow ------------------------------------------------------------------------------------------------

    private fun line(needs: String, board: String, vararg steps: String, going: Play.Going = Play.Going.EITHER, id: String = "line-1", title: String = "a line") = Play(
        id, Play.Kind.LINE, title, needs = needs.split(", ").filter { it.isNotEmpty() }, steps = steps.map { s -> LineStepOf(s.substringBefore(": "), s.substringAfter(": ", "")) }, endBoard = board, going = going,
    )
    private class Followed(val name: String, val play: Play, val deck: GoldfishDeck, val shelf: Shelf, val seed: Long = 1, val budget: Int = 20_000, val depth: Int = 60)

    private fun written(): List<Followed> = buildList {
        val main = deck(CALLER to 3, NET to 3, SAGE to 3, FROG to 3, WALL to 3, STONE to 25)
        val pondDeck = GoldfishDeck(main, id = "pond")
        val plain = shelfFor(main)
        fun on(name: String, p: Play, shelf: Shelf = plain, d: GoldfishDeck = pondDeck, seed: Long = 1, budget: Int = 20_000, depth: Int = 60) = add(Followed(name, p, d, shelf, seed, budget, depth))
        val net = "Pond Net: activate: add Pond Caller from the Deck"; val call = "Pond Caller: activate: Special Summon Pond Sage from the Deck"
        val sage = "Pond Sage on the field"
        val good = line("Pond Net", sage, net, call)
        on("net and caller", good); on("going second", good.copy(going = Play.Going.SECOND)); on("going first", good.copy(going = Play.Going.FIRST)); on("another order", good, seed = 40)
        for (b in listOf(1, 2, 3, 5, 9, 40)) on("budget $b", good, budget = b)
        on("only the first step", line("Pond Net", "Pond Caller in hand", net)); on("the last step missing", line("Pond Caller", sage, call, "Pond Net: activate: add Pond Wall")); on("the board not met", line("Pond Caller", "Pond Sage and Pond Frog on the field", "Pond Caller: activate: Special Summon")); on("steps out of order", line("Pond Net", sage, call, net))
        on("a card it never needs", line("Pond Sage", "Pond Sage, Pond Frog on the field", "Pond Sage: Normal Summon", "Pond Caller: activate: Special Summon Pond Frog")); on("and with it", line("Pond Sage, Pond Caller", "Pond Sage, Pond Frog on the field", "Pond Sage: Normal Summon", "Pond Caller: activate: Special Summon Pond Frog"))
        on("a card nobody wrote", line("Dry Stone", "Dry Stone on the field", "Dry Stone: Normal Summon")); on("a board nobody wrote", line("Pond Caller", "Pond Sage on the field; Dry Stone in GY", "Pond Caller: activate"))
        on("not read", good.copy(endBoard = "Pond Sage on the field; 2 negates")); on("no steps", line("Pond Net", sage)); on("no board", line("Pond Net", "", net)); on("neither", line("Pond Net", " ")); on("no line", good.copy(kind = Play.Kind.DECISION)); on("a ruling", good.copy(kind = Play.Kind.RULING)); on("not held", line("Example Scout", "Example Scout on the field", "Example Scout: Normal Summon")); on("a nickname", line("Sage", sage, "Sage: Normal Summon"))
        on("too many copies", line("Pond Net, Pond Net, Pond Net, Pond Net", sage, net, call)); on("too many cards", line("Pond Net, Pond Net, Pond Net, Pond Caller, Pond Caller, Pond Caller", sage, net, call)); on("six cards, second", line("Pond Net, Pond Net, Pond Net, Pond Caller, Pond Caller, Pond Caller", sage, net, call, going = Play.Going.SECOND))
        on("a card set", line("Pond Net", "$sage; set Pond Wall", net, call)); on("a card set from the hand", line("Pond Caller, Pond Wall", "$sage; set Pond Wall", call)); on("two set, one held", line("Pond Caller, Pond Wall", "$sage; set 2 Pond Wall", call)); on("a monster set", line("Pond Sage", "set Pond Sage", "Pond Sage: Set")); on("a monster set that is not", line("Pond Sage", "set Pond Sage", "Pond Sage: Normal Summon")); on("in the GY", line("Pond Caller", "Pond Sage on the field; Pond Caller in GY", call)); on("banished", line("Pond Caller", "Pond Caller banished", call)); on("no card at all", line("", sage, net, call))
        on("its effect is not its arriving", line("Pond Caller", sage, call, "Pond Sage: activate its effect: negate an activation")); on("its arriving is", line("Pond Caller", sage, "Pond Caller: activate", "Pond Sage: Special Summoned from the Deck")); on("warned", good, shelfFor(main, mapOf(CALLER to "warned"))); on("a warning accepted", good, shelfFor(main, mapOf(CALLER to "accepted"))); on("two warned", good, shelfFor(main, mapOf(CALLER to "warned", NET to "warned"))); on("broken", good, shelfFor(main, mapOf(CALLER to "broken"))); on("two broken", good, shelfFor(main, mapOf(CALLER to "broken", NET to "missing"))); on("without a verb", line("Pond Net", sage, "Pond Net: it", "Pond Caller: then", "Pond Sage: comes"))
        // Cards beside the needs: any card is a cost, a kind of card is luck.
        val elder = deck(CALLER to 3, SAGE to 3, FROG to 3, ELDER to 31)
        val spend = line("Pond Caller", sage, "Pond Caller: activate: discard a card, Special Summon Pond Sage")
        for ((n, s) in listOf("any card" to discarding(Filter.Any), "a pond card" to discarding(pond), "another card" to discarding(Filter.All(listOf(Filter.Any, Filter.NotSelf))), "a monster counted" to counting, "from the deck" to discarding(pond, Area.DECK))) { on("beside its needs, $n", spend, shelfFor(elder, instead = arrayOf(s)), GoldfishDeck(elder, id = "elder")); on("among its needs, $n", spend.copy(needs = listOf("Pond Caller", "Pond Frog")), shelfFor(elder, instead = arrayOf(s)), GoldfishDeck(elder)) }
        val reeds = deck(REED to 3, SAGE to 3, ELDER to 12, STONE to 22)
        on("itself discarded", line("Pond Reed, Pond Sage", sage, "Pond Reed: activate: Special Summon Pond Sage"), shelfFor(reeds), GoldfishDeck(reeds))
        // What is Set from the hand is not in it, a card set is not a card come, and a card come once is not come again.
        on("set and still held", line("Pond Caller, Pond Wall", "Pond Wall in hand; set Pond Wall", call)); on("set and one held", line("Pond Caller, Pond Wall, Pond Wall", "Pond Wall in hand; set Pond Wall", call)); on("a card Set for its step", line("Pond Sage", "set Pond Sage", "Pond Sage: it")); on("come once", line("Pond Sage", sage, "Pond Sage: Normal Summon", "Pond Sage: comes")); on("on the field already", line("Pond Sage, Pond Caller", "Pond Sage, Pond Frog on the field", "Pond Sage: Normal Summon", "Pond Caller: activate", "Pond Sage: comes")); on("activated once", line("Pond Caller", sage, "Pond Caller: activate", "Pond Caller: activate")); on("not in the GY", line("Pond Caller", "Pond Sage on the field; Pond Net in GY", call))
        val anyHand = one(CALLER, "Pond Caller", Effect("e1", "Call", Kind.ACTIVATION, from = cast, cost = steps(Op.Discard(Pick(from = listOf(Spot(Rel.ANY, Area.HAND))))), does = steps(callOut)))
        val again = one(CALLER, "Pond Caller", Effect("e1", "Call", Kind.ACTIVATION, from = cast, cost = steps(Op.Discard(Pick(from = listOf(you(Area.HAND)), bind = "c"))), does = steps(callOut, Op.If(Cond.Controls(Filter.Name(WALL)), steps(Op.Banish(Pick(ref = "c", from = listOf(you(Area.HAND)), where = pond)))))))
        on("beside its needs, either hand", spend, shelfFor(elder, instead = arrayOf(anyHand)), GoldfishDeck(elder)); on("beside its needs, named again", spend, shelfFor(elder, instead = arrayOf(again)), GoldfishDeck(elder))
        // The deck its needs alone are drawn from: the cards beside them at its bottom.
        val callers = deck(WELL to 3, CALLER to 30, SAGE to 3, STONE to 4)
        for (s in listOf(1L, 5L, 9L)) on("a draw/$s", line("Pond Well", sage, "Pond Well: activate: draw 1", call), shelfFor(callers), GoldfishDeck(callers), seed = s)
        val few = deck(NET to 3, CALLER to 3, SAGE to 3, FROG to 27, STONE to 4)
        on("any card added", good, shelfFor(few, instead = arrayOf(one(NET, "Pond Net", Effect("e1", "Net", Kind.ACTIVATION, from = cast, does = steps(Op.Add(Pick(from = listOf(you(Area.DECK))))))))), GoldfishDeck(few))
        for (n in listOf(0, 1, 2, 3, 4, 5)) on("depth $n", good, depth = n)
        // Choices with more answers than are tried, in the line and at the turn's end.
        val wideMain = pondCards.map { it.id.value }.filter { it != STONE && it != WELL }.flatMap { listOf(it, it) } + deck(STONE to 8)
        val three = one(NET, "Pond Net", Effect("e1", "Net", Kind.ACTIVATION, from = cast, does = steps(Op.Add(Pick(n = 3, from = listOf(you(Area.DECK)), where = pond)))))
        val flood = one(TIDE, "Pond Tide", Effect("e1", "Tide", Kind.TRIGGER, from = setOf(Where.MONSTER_ZONE), trigger = Trigger(On(Event.END_PHASE), self = false), opt = Opt.PerCopy, does = steps(Op.Add(Pick(n = 3, from = listOf(you(Area.DECK)), where = pond)))))
        on("more answers than are tried", line("Pond Net", "Pond Sage on the field", net), shelfFor(wideMain, instead = arrayOf(three)), GoldfishDeck(wideMain)); on("more at the turn's end than are tried", line("Pond Tide", "Pond Sage on the field", "Pond Tide: Normal Summon"), shelfFor(wideMain, instead = arrayOf(flood)), GoldfishDeck(wideMain))
        // A monster with no text is no script; an effect no step names is said; two cards short, the first said.
        on("a Normal Monster", line("Pond Frog, Pond Caller", "Pond Frog, Pond Sage on the field", "Pond Frog: Normal Summon", call)); on("too many of two", line("Pond Caller, Pond Net, Pond Net, Pond Net, Pond Net, Pond Caller, Pond Caller, Pond Caller", sage, net)); on("seven cards, second", line("Pond Net, Pond Net, Pond Net, Pond Caller, Pond Caller, Pond Caller, Pond Sage", sage, net, going = Play.Going.SECOND)); val calledTide = deck(CALLER to 3, TIDE to 3, SAGE to 3, STONE to 31); on("an effect no step names", line("Pond Caller", "Pond Tide, Pond Sage on the field", "Pond Caller: activate: Special Summon Pond Tide"), shelfFor(calledTide), GoldfishDeck(calledTide))
        // The only legal answer, told and not asked: an inert card summoned, and a card beside the needs spent.
        on("an inert card the only choice", line("Pond Reed", "Pond Reed in GY", "Pond Reed: activate"), shelfFor(reeds), GoldfishDeck(reeds))
        val elders = deck(REED to 3, TIDE to 3, SAGE to 3, ELDER to 31)
        on("an inert monster the only choice", line("Pond Reed", "Pond Reed in GY", "Pond Reed: activate"), shelfFor(elders), GoldfishDeck(elders))
        // A card beside the needs spent as the turn ends.
        for ((n, w) in listOf("any card" to Filter.Any, "a pond card" to pond)) on("the turn's end spends $n", line("Pond Tide", "Pond Tide, Pond Sage on the field", "Pond Tide: Normal Summon"), shelfFor(elders, instead = arrayOf(one(TIDE, "Pond Tide", Effect("e1", "Tide", Kind.TRIGGER, from = setOf(Where.MONSTER_ZONE), trigger = Trigger(On(Event.END_PHASE), self = false), opt = Opt.PerCopy, cost = steps(Op.Discard(Pick(from = listOf(you(Area.HAND)), where = w))), does = steps(Op.SpecialSummon(Pick(from = listOf(you(Area.DECK)), where = Filter.Name(SAGE)))))))), GoldfishDeck(elders))
        val ref = deck(CALLER to 3, SAGE to 3, FxRef.LAMP to 3, FxRef.CALL to 3, ELDER to 1, FROG to 27)
        on("told, beside its needs", line("Pond Caller, Example Lamp, Example Lamp, Example Call", sage, "Pond Caller: activate"), shelfFor(ref, instead = arrayOf(discarding(pond))), GoldfishDeck(ref))
        // What an effect asks of the hand, over all it asks.
        val twoPicks = one(CALLER, "Pond Caller", Effect("e1", "Call", Kind.ACTIVATION, from = cast, cost = steps(Op.Discard(Pick(from = listOf(you(Area.HAND))))), does = steps(callOut, Op.Send(Pick(upTo = true, from = listOf(you(Area.HAND)), where = pondMonster)))))
        val byItself = one(SAGE, "Pond Sage", summon = SummonRule(procs = listOf(Proc.Inherent(Where.HAND, cost = steps(Op.Discard(Pick(from = listOf(you(Area.HAND)))))))))
        on("beside its needs, two picks", spend, shelfFor(elder, instead = arrayOf(twoPicks)), GoldfishDeck(elder)); on("beside its needs, a summon's cost", line("Pond Sage", sage, "Pond Sage: Special Summon by its own procedure"), shelfFor(elder, instead = arrayOf(byItself)), GoldfishDeck(elder)); on("beside its needs, all of any and a kind", spend, shelfFor(elder, instead = arrayOf(discarding(Filter.All(listOf(Filter.Any, pond))))), GoldfishDeck(elder))
        // A deck whose order is read must follow on three.
        val wells = deck(WELL to 3, CALLER to 3, SAGE to 3, STONE to 31)
        val well = line("Pond Well, Pond Caller", sage, "Pond Well: activate: draw 1", call)
        on("the order read", well, shelfFor(wells), GoldfishDeck(wells, id = "well")); for (s in listOf(3L, 11L, 26L, 58L)) on("a lucky draw/$s", well.copy(needs = listOf("Pond Well")), shelfFor(wells), GoldfishDeck(wells, id = "well"), seed = s)
        // The end of the turn is part of the line.
        val tides = deck(TIDE to 3, SAGE to 3, STONE to 34)
        on("the End Phase", line("Pond Tide", "Pond Tide, Pond Sage on the field", "Pond Tide: Normal Summon"), shelfFor(tides), GoldfishDeck(tides)); on("the End Phase named", line("Pond Tide", "Pond Tide, Pond Sage on the field", "Pond Tide: Normal Summon", "Pond Tide: activate its effect"), shelfFor(tides), GoldfishDeck(tides))
        // The reference cards: a trigger on the way, and an Extra Deck.
        val r = FxRef
        val example = deck(r.SCOUT to 3, r.LAMP to 3, r.CALL to 3, STONE to 31)
        val d = GoldfishDeck(example, listOf(r.PALADIN, r.BRIDGE, r.REGENT), id = "example")
        val shelf = shelfFor(example + d.extra)
        val board = "Example Paladin on the field; Example Lamp in hand"; val lamp = "Example Call: activate: Special Summon Example Lamp from the Deck"; val synchro = "Example Paladin: Synchro Summon, using Scout and Lamp"
        on("a trigger in its step", line("Example Scout, Example Call", board, "Example Scout: Normal Summon it; its effect adds Example Lamp", lamp, synchro), shelf, d); on("a trigger of its own", line("Example Scout, Example Call", board, "Example Scout: Normal Summon", "Example Scout: activate its effect: add Example Lamp", lamp, synchro), shelf, d); on("a trigger not named", line("Example Scout, Example Call", "Example Paladin on the field", "Example Scout: Normal Summon", lamp, synchro), shelf, d)
        on("a trigger with no verb", line("Example Scout", "Example Scout on the field; Example Lamp in hand", "Example Scout: Normal Summon", "Example Scout: its effect adds Example Lamp"), shelf, d); on("the wrong procedure", line("Example Scout, Example Call", board, "Example Scout: Normal Summon", lamp, "Example Paladin: Link Summon"), shelf, d); on("a Link Monster", line("Example Scout, Example Call", "Example Bridge on the field", "Example Scout: Normal Summon", lamp, "Example Bridge: Link Summon"), shelf, d); on("an Extra Deck card needed", line("Example Paladin", board, synchro), shelf, d); on("an Xyz Monster", line("Example Scout, Example Scout", "Example Regent on the field", "Example Regent: Xyz Summon"), shelf, d); on("another printing", line("Example Scout, Example Call", board, "Example Scout: Normal Summon", lamp, synchro), shelf, d.copy(main = d.main.map { if (it == r.SCOUT) r.SCOUT_ALT else it }))
        val twice = "Example Scout, Example Call"; val spring = "Example Call: activate: Special Summon from the Deck"
        on("its trigger before its next step", line(twice, "2 Example Scout on the field; Example Lamp in hand", "Example Scout: Normal Summon", spring, "Example Scout: Special Summoned"), shelf, d); on("its effect after another step", line("$twice, Example Lamp", "Example Scout on the field", "Example Call: activate: Special Summon Example Scout", "Example Lamp: Normal Summon", "Example Scout: activate its effect"), shelf, d)
        on("many moves between", line("Pond Net, Pond Net, Pond Net", "Pond Sage on the field", net, net, net, call, call, call), budget = 3_000); on("no Fusion Summon", line("Pond Caller", sage, "Pond Caller: Fusion Summon Pond Sage")); on("a Fusion Summon of what comes", line("Pond Caller", sage, "Pond Sage: Fusion Summon"))
        // A Fusion or a Ritual Summon is one, of the card or by its effect.
        val fuses = deck(r.SCOUT to 3, r.LAMP to 3, r.FUSION to 3, r.RITE to 3, r.ORACLE to 3, STONE to 25)
        val fused = GoldfishDeck(fuses, listOf(r.CHIMERA), id = "fuses")
        val fusing = shelfFor(fuses + fused.extra)
        val chimera = "Example Chimera on the field"; val oracle = "Example Oracle on the field"
        val toFuse = "Example Fusion, Example Scout, Example Lamp"; val toRite = "Example Rite, Example Oracle, Example Scout, Example Lamp"
        for ((n, steps) in listOf(
            "of the card" to listOf("Example Fusion: activate", "Example Chimera: Fusion Summon"), "by the card" to listOf("Example Fusion: Fusion Summon Example Chimera"), "of the card alone" to listOf("Example Chimera: Fusion Summon"),
            "by the card, then come" to listOf("Example Fusion: Fusion Summon", "Example Chimera: it comes"), "said twice" to listOf("Example Fusion: Fusion Summon", "Example Chimera: Fusion Summon"), "called a Ritual Summon" to listOf("Example Fusion: activate", "Example Chimera: Ritual Summon"), "with no kind" to listOf("Example Fusion: activate", "Example Chimera: comes out"),
        )) on("a Fusion Summon $n", line(toFuse, chimera, *steps.toTypedArray()), fusing, fused)
        for ((n, steps) in listOf("of the card" to listOf("Example Rite: activate", "Example Oracle: Ritual Summon"), "by the card" to listOf("Example Rite: Ritual Summon Example Oracle"), "called a Fusion Summon" to listOf("Example Rite: activate", "Example Oracle: Fusion Summon"))) on("a Ritual Summon $n", line(toRite, oracle, *steps.toTypedArray()), fusing, fused)
        on("a spell on the field is no Fusion Summon", line("Pond Net, Pond Caller", sage, "Pond Net: Fusion Summon", call)); on("a Ritual Summon of what comes", line("Pond Caller", sage, call, "Pond Sage: Ritual Summon"))
        // Lines of cards put in any order, most of them wrong.
        val m = SplitMix(63)
        repeat(50) { i ->
            val cards = listOf("Pond Net", "Pond Caller", "Pond Sage", "Pond Frog", "Pond Wall")
            val verbs = listOf("activate", "Normal Summon", "Set", "Special Summoned", "it", "Link Summon", "Fusion Summon")
            val steps = List(1 + m.below(3)) { m.of(cards) + ": " + m.of(verbs) }
            val ends = m.of(cards) + m.of(listOf(" on the field", " in hand", " in GY", " on the field", "")) + if (m.below(3) == 0) "; set Pond Wall" else ""
            on("drawn/$i", line(List(m.below(4)) { m.of(cards) }.joinToString(", "), ends, *steps.toTypedArray(), going = m.of(Play.Going.entries)), shelf = if (i % 7 == 0) shelfFor(main, mapOf(m.of(listOf(CALLER, NET, SAGE)) to "warned")) else plain, budget = if (i % 9 == 0) 30 else 4_000)
        }
    }

    private fun verdict(v: LineCheck.Verdict): JsonArray = strings(when (v) {
        is LineCheck.Verdict.Verified -> listOf("verified", "${v.seeds} ${v.first} ${v.steps} ${v.used} ${v.untested} ${v.moves} ${v.spare} ${v.extra}", v.library)
        is LineCheck.Verdict.Stopped -> listOf("stopped", "${v.at}", v.why)
        is LineCheck.Verdict.Undecided -> listOf("undecided", "${v.at}", v.why)
        is LineCheck.Verdict.NotDecidable -> listOf("not decidable", "${v.cards}")
        is LineCheck.Verdict.Unread -> listOf("unread") + v.words
        is LineCheck.Verdict.Warned -> listOf("warned", "${v.cards}")
        is LineCheck.Verdict.Leans -> listOf("leans", v.why)
    })
    private fun reading(v: LineReach.Reading): JsonArray = strings(when (v) {
        is LineReach.Reading.Uncheckable -> listOf("uncheckable", v.why, "${v.cards}")
        is LineReach.Reading.Ran -> listOf("ran", "${v.hands} ${v.followed} ${v.failed} ${v.undecided} ${v.first}", "${v.failing}")
    })
    /** The line followed once as the check would, and from its needs alone: everything it found. */
    private fun followed(f: Followed): ParityCase? {
        val kit = f.shelf.kit
        val main = f.deck.main.map(kit::canonical); val extra = f.deck.extra.map(kit::canonical)
        val read = LineRead.read(f.play, (main + extra).distinct().associateWith { kit.name(it) }, { n -> byName(n)?.let(kit::canonical) }, { kit.facts[it]?.monster == true })
        val hand = read.needs.take(5)
        if (read.steps.isEmpty() || hand.any { c -> hand.count { it == c } > main.count { it == c } }) return null
        val plan = MapPlan(main, extra, kit)
        val goal = EndBoard("t", "t", "", read.board.mapNotNull { b -> val x = Filter.Name(b.card); when (b.where) { LineRead.Where.FIELD -> BoardCond.Controls(x, b.n); LineRead.Where.GY -> BoardCond.InGy(x, b.n); LineRead.Where.HAND -> BoardCond.Holds(x, b.n); LineRead.Where.BANISHED -> BoardCond.Banished(x, b.n); LineRead.Where.SET -> null } })
        val sets = read.board.filter { it.where == LineRead.Where.SET }
        val deal = MapDeal(hand, true, f.seed, StarterTable.fodder(hand, main, kit, true))
        val dealt = deal.table(main, extra, kit)
        fun found(t: FxTable, fodder: Set<Int>) = LineFollow(kit, read.steps, goal, sets, minOf(f.budget, 3_000), f.depth, plan.ordered, plan.zones, { false }, fodder).follow(t)
            .let { o -> strings(listOf("${o.reached} ${o.furthest} ${o.complete} ${o.moves} ${o.spare} ${o.leaned}", "${o.used.sorted()} ${o.warned.sorted()}", o.cut) + foundText(GoldfishSearch.Found(HandEnd.REACHED, o.line)).map { (it as JsonPrimitive).content }) }
        return case("follow/${f.name}", "follow", {
            put("kit", f.shelf.json); put("deck", deckEl(f.deck)); put("steps", buildJsonArray { read.steps.forEach { add(strings(listOf("${it.card}", it.verb?.name))) } }); put("target", GoldfishCodec.encodeTarget(goal)); put("sets", buildJsonArray { sets.forEach { add(ints(listOf(it.card, it.n))) } })
            put("hand", ints(hand)); put("fodder", ints(deal.fodder)); put("seed", f.seed); put("budget", minOf(f.budget, 3_000)); put("depth", f.depth); put("ordered", plan.ordered); put("zones", plan.zones)
        }, buildJsonObject { put("dealt", found(dealt, deal.fodderUids(dealt))); put("bare", found(deal.bare(main, extra, kit), emptySet())) })
    }
    private fun byName(n: String): Int? = pool.firstOrNull { it.name.equals(n.trim(), ignoreCase = true) }?.id?.value

    private fun lines(): List<ParityCase> = buildList {
        for ((i, f) in written().withIndex()) {
            fun JsonObjectBuilder.of() { put("kit", f.shelf.json); put("deck", deckEl(f.deck)); put("play", ParityAiPlaybook.text(Playbook("d", listOf(f.play), next = 2))); put("seed", f.seed); put("budget", f.budget) }
            add(case("check/${f.name}", "check", { of(); put("stop", -1) }, verdict(LineCheck.run(f.play, f.deck, f.shelf.kit, ::byName, f.seed, f.budget))))
            if (i < 3) for (stop in listOf(0, 1, 4, 30)) { var asked = 0; add(case("check stopped/${f.name}/$stop", "check", { of(); put("stop", stop) }, verdict(LineCheck.run(f.play, f.deck, f.shelf.kit, ::byName, f.seed, f.budget, { asked++ >= stop })))) }
            followed(f)?.let { add(it) }
            val hands = if (i % 6 == 0) 9 else 2
            add(case("reach/${f.name}", "reach", { of(); put("hands", hands); put("stop", -1) }, reading(LineReach.run(f.play, f.deck, f.shelf.kit, ::byName, f.seed, hands, f.budget))))
            if (i < 2) for (stop in listOf(0, 9, 60)) { var asked = 0; add(case("reach stopped/${f.name}/$stop", "reach", { of(); put("hands", hands); put("stop", stop) }, reading(LineReach.run(f.play, f.deck, f.shelf.kit, ::byName, f.seed, hands, f.budget) { asked++ >= stop }))) }
        }
    }
}

package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.course.CardMentions
import com.kaiharimoto.mastertool.core.ai.playbook.LineRead
import com.kaiharimoto.mastertool.core.ai.playbook.LineRead.BoardCard
import com.kaiharimoto.mastertool.core.ai.playbook.LineRead.Where
import com.kaiharimoto.mastertool.core.ai.playbook.MapperCorroboration
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.Step
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.mapper.BoardCards
import com.kaiharimoto.mastertool.core.duel.mapper.BoardEntry
import com.kaiharimoto.mastertool.core.duel.mapper.BoardLibrary
import com.kaiharimoto.mastertool.core.duel.mapper.BoardTraits
import com.kaiharimoto.mastertool.core.duel.search.ladder.Bench

/*
 * R6.4a, `ai-line-read`: a playbook line read as the cards the engine knows. The cards a text names, what a step's words
 * say is done, the end board clause by clause with every reason one is not read, and a line seen in the Mapper's library.
 */
internal object ParityAiLineRead {
    /** A made-up deck: passcode to printed name. Two print one name, two names begin alike, one has a number in it. */
    private val deck = linkedMapOf(
        900000001 to "Ember Fox", 900000002 to "Ember Fox Duet", 900000003 to "Pale Conjurer", 900000004 to "Gate of the Quiet Tide",
        900000005 to "Snare Lover", 900000006 to "Tide Herald No. 2", 900000007 to "Ash", 900000008 to "Set Piece", 900000009 to "ember  fox", 900000010 to "\u00c9mber Hand",
    )
    private val pool = mapOf("Glass Snake" to 900000020, "Ember Fox" to 900000021)
    private val spells = setOf(900000004, 900000005, 900000008)

    private fun line(needs: List<String> = listOf("Ember Fox"), steps: List<Step> = emptyList(), endBoard: String = "") =
        Play("line-1", Play.Kind.LINE, "A line", needs = needs, steps = steps, endBoard = endBoard)

    private fun read(p: Play) = LineRead.read(p, deck, { pool[it] }, { it !in spells }).let { r ->
        listOf(r.needs, r.steps.map { listOf(it.card, it.verb) }, r.board.map(::card), r.unread, r.outside, r.setAtEnd)
    }

    private fun card(b: BoardCard) = listOf(b.card, b.where, b.n)

    private fun asked(a: Asking, name: String, lines: List<Play>) =
        a.ask(name, "read", "deck" to deck, "pool" to pool, "spells" to spells, "book" to ParityAiPlaybook.text(Playbook("d", lines))) { lines.map(::read) }

    fun lane(): ParityLane {
        val a = Asking()
        val names = deck.values.toList() + listOf("Glass Snake", "Ode", "!", "Snake", "Quiet Tide", "The Tide Turns Back")
        val texts = listOf(
            "", "Ember Fox", "EMBER FOX, then the ember-fox duet!", "a snake, a glass snake and Snake", "gate of the quiet tide", "Gate of the Quiet", "the tide turns; the tide turns back", "tide herald no. 2 and No. 2", "ode ash Ode", "\u00c9MBER HAND \u00e9mber hand",
            "ember\nfox", "Ember Fo", "pale conjurers", "Pale Conjurer's", "\ud83c\udccf Ember Fox \ud83c\udccf", "Snare Lover Snare Lover Ember Fox Snare Lover",
        )
        for ((i, t) in ParityStir.texts("names", texts, names + listOf("-", "s", "'s", ", ", "the ")).withIndex()) a.ask("mentions shaken ${i + 1}", "mentions", "texts" to listOf(t), "names" to names) { listOf(CardMentions.find(t, names)) }
        a.ask("mentions", "mentions", "texts" to texts, "names" to names) { texts.map { CardMentions.find(it, names) } }
        val actions = listOf(
            "", "Normal Summon", "normal summoned", "Tribute Summon it", "Link Summon with both", "Synchro Summon", "XYZ summon", "Ritual Summon", "Fusion Summon", "activate", "Activating its effect", "Activated, then Link Summon",
            "Set", "set face-down", "it is set face-down", "then set it", "sets it", "a set card", "Normal Set", "reset", "Special Summon from hand", "abnormal summon", "Set it, then activate", "summon", "normal-summon", "Set Set", "deactivate",
        )
        a.ask("verbs", "verbs", "actions" to actions) { actions.map(LineRead::verb) }
        for ((i, t) in ParityStir.texts("verbs", actions, listOf("summon", "set", "Special ", "Normal ", "activate", "face-down", "re", "ed", "it", "-", "Link ", "then ")).withIndex()) a.ask("verbs shaken ${i + 1}", "verbs", "actions" to listOf(t)) { listOf(LineRead.verb(t)) }
        a.ask("the verbs' words", "verbWords") { LineRead.Verb.entries.map { it.words } + LineRead.Where.entries.map { it.words } }
        val fox = Step("Ember Fox", "Normal Summon")
        val gate = Step("Gate of the Quiet Tide", "Set")
        val lover = Step("Snare Lover", "set it")
        asked(a, "needs and steps", listOf(
            line(), line(listOf(" ember fox ", "", "Glass Snake", "No Such Card", "Ember Fox", "\u00e9mber hand")), line(steps = listOf(fox, Step("Pale Conjurer", "waits"), Step("", "draw"), Step("Glass Snake", "x"), Step("Nobody", "y"))),
            line(steps = listOf(fox, gate, lover)), line(steps = listOf(gate, fox, lover)), line(steps = listOf(gate, gate), endBoard = "set Gate of the Quiet Tide"),
            line(steps = listOf(gate), endBoard = "3 Gate of the Quiet Tide set"), line(steps = listOf(gate, gate, lover), endBoard = "Ember Fox; Snare Lover set"), line(steps = listOf(gate, lover, gate)), line(steps = listOf(Step("Ember Fox", "Set"), gate)),
            line(steps = listOf(fox, Step("Ember Fox", "Set"))), line(steps = listOf(Step("Snare Lover", "set it, then activate it"))), line(steps = listOf(Step("Glass Snake", "x"), gate, Step("Nobody", "Set"))), line(emptyList()),
        ))
        val boards = listOf(
            "Ember Fox", "Ember Fox, Pale Conjurer on the field", "Ember Fox and Pale Conjurer", "Ember Fox & Pale Conjurer in hand", "set Snare Lover", "Snare Lover", "Snare Lover set", "set: Snare Lover, Gate of the Quiet Tide",
            "Ember Fox on the field; Snare Lover in GY; set Gate of the Quiet Tide; Pale Conjurer in hand; Ash banished", "Field: Ember Fox, Ash \u00b7 GY: Snare Lover", "2 Ember Fox", "two Ember Fox in GY", "Ember Fox x2", "Ember Fox 2x in hand", "x2 Ember Fox", "Ember Fox 2", "2 2 Ember Fox",
            "12 Ember Fox", "123 Ember Fox", "0 Ember Fox", "x0 Ember Fox", "Ember Fox x2 in hand, Ash", "Ember Fox x10", "Tide Herald No. 2", "2 Tide Herald No. 2", "Ember Fox Duet", "Ember Fox, Ember Fox Duet", "Ember Fox + Ember Fox", "Ember Fox in GY; Ember Fox in GY; Ember Fox",
            "Ember Fox in GY Ash", "Ember Fox on the field in GY", "GY: Ember Fox in hand", "Ember Fox in GY, Snare Lover in hand and GY", "in GY", "on the field", "2", "x3", "and", ", ;", ";;", "!", "2 negates", "Ember Fox with 2 materials", "a set card", "Ember Fox, maybe",
            "Ember Fox face-down", "Ember Fox face up", "face-down Snare Lover", "Ember Fox in the Extra Monster Zone", "Ember Fox in a monster zone", "Ember Fox on the board", "Ember Fox in your graveyard", "Ember Fox in its grave", "Ash in GY", "Ash", "Glass Snake", "Ember Fox \u2022 Ash in hand",
            "Ember Fox. Ash! Pale Conjurer? Ash in hand|Ember Fox in GY\nSnare Lover banished", "Snare Lover, Ember Fox in GY", "Ember Fox plus one Pale Conjurer", "five Ember Fox, three Ash and four Pale Conjurer in GY", "copies of Ember Fox also", "Set Piece set", "set Set Piece", "Set Piece",
            "GY: Ember Fox, 2 Ash", "GY: 2 Ember Fox", "GY x2 Ember Fox", "GY, Ember Fox", "Ember Fox, GY", "Ember Fox GY hand: Ash", "\u00e9mber hand in hand", "\u0660 Ember Fox", "  \u00b7  Ember Fox  \u00b7  ", "Ember Fox (GY)", "[Ember Fox] in 'GY'", "Snare Lover on field, Ember Fox x3 set",
            "EMZ: Tide Herald No. 2; Ember Fox faceup; Snare Lover facedown", "extra monster Ember Fox", "monster Ember Fox", "face Ember Fox", "Ember Fox face, down", "Ember Fox in a monster, zone", "Ember Fox in the extra monster; zone", "2 Ember Fox x3", "Ember Fox x2 2x",
        )
        asked(a, "end boards", boards.map { line(endBoard = it) })
        for ((i, t) in ParityStir.texts("boards", boards, deck.values.toList() + listOf(" in GY", " on the field", " in hand", " banished", "set ", " set", "GY: ", "; ", ", ", " and ", "2 ", " x2", "two ", "face-down ", " plus ", "monster zone", "Extra Monster Zone", ".", "|")).withIndex()) asked(a, "an end board shaken ${i + 1}", listOf(line(endBoard = t)))
        corroborated(a)
        return ParityLane("ai-line-read", "com.kaiharimoto.mastertool.core.ai.playbook: LineRead, MapperCorroboration; core.ai.course.CardMentions", a.cases)
    }

    // ---- the Mapper's library as a witness, on the bench's fictional cards ---------------------------------------

    private fun corroborated(a: Asking) {
        val main = listOf(FxRef.SCOUT, FxRef.SCOUT_ALT, FxRef.PAWN, FxRef.LAMP, FxRef.CALL, FxRef.CALL)
        val extra = listOf(FxRef.ARCH, FxRef.BRIDGE)
        val byName = mapOf("Example Colossus" to FxRef.COLOSSUS, "Example Scout" to FxRef.SCOUT_ALT)
        fun entry(key: String, cards: BoardCards, starters: List<List<Int>>, stale: Boolean = false) = BoardEntry(key, cards, BoardTraits(), starters = starters, stale = stale)
        val arch = BoardCards(monsters = listOf(FxRef.ARCH), gy = listOf(FxRef.SCOUT, FxRef.LAMP))
        val boards = listOf(
            entry("stale", arch, listOf(listOf(FxRef.SCOUT)), stale = true),
            entry("two", arch.copy(set = listOf(FxRef.CALL)), listOf(listOf(FxRef.LAMP, FxRef.PAWN), listOf(FxRef.PAWN, FxRef.SCOUT))),
            entry("one", arch, listOf(emptyList(), listOf(FxRef.LAMP), listOf(FxRef.SCOUT, FxRef.SCOUT), listOf(FxRef.SCOUT))),
            entry("one again", arch, listOf(listOf(FxRef.SCOUT))),
            entry("piles", BoardCards(monsters = listOf(FxRef.ARCH, FxRef.PAWN), setMonsters = listOf(FxRef.PAWN), spells = listOf(FxRef.CALL), set = listOf(FxRef.CALL), hand = listOf(FxRef.LAMP), banished = listOf(FxRef.SCOUT)), listOf(listOf(FxRef.PAWN))),
        )
        val lib = BoardLibrary(deck = "deck-a", library = "lib-a", boards = boards)
        fun of(needs: List<String>, endBoard: String, steps: List<Step> = emptyList(), kind: Play.Kind = Play.Kind.LINE) = Play("line-1", kind, "t", needs = needs, steps = steps, endBoard = endBoard)
        val scout = listOf("Example Scout")
        val lines = listOf(
            of(scout, "Example Arch"), of(listOf("Example Scout", "Example Pawn"), "Example Arch on the field; set Example Call"), of(listOf("Example Scout", "Example Scout", "Example Pawn"), "Example Arch; Example Lamp in GY"),
            of(listOf("Example Pawn"), "Example Arch"), of(listOf("Example Pawn"), "2 Example Pawn; Example Call on the field; Example Lamp in hand; Example Scout banished"), of(listOf("Example Pawn"), "3 Example Pawn"),
            of(listOf("Example Pawn"), "Example Pawn set; set Example Call"), of(listOf("Example Pawn"), "2 Example Pawn set"), of(listOf("Example Pawn"), "2 Example Call on the field"), of(scout, ""), of(scout, "Example Arch and a dream"), of(listOf("Example Colossus"), "Example Arch"),
            of(listOf("Nobody"), "Example Arch"), of(scout, "Example Arch", kind = Play.Kind.RULING), of(emptyList(), "Example Arch"), of(scout, "Example Bridge"), of(listOf("Example Pawn"), "", steps = listOf(Step("Example Call", "Set"))),
        )
        for ((d, s) in listOf("deck-a" to "lib-a", "deck-b" to "lib-a", "deck-a" to "lib-b")) {
            a.ask("in the library", "corroborate", "main" to main, "extra" to extra, "byName" to byName, "boards" to boards.map { e -> mapOf("key" to e.key, "cards" to piles(e.cards), "starters" to e.starters, "stale" to e.stale) }, "of" to listOf(lib.deck, lib.library),
                "deck" to d, "scripts" to s, "book" to ParityAiPlaybook.text(Playbook("d", lines))) {
                lines.map { p -> MapperCorroboration.find(p, main, extra, Bench.kit, { byName[it] }, lib, d, s)?.let { listOf(it.board, it.starter) } }
            }
        }
        a.ask("a library of no deck", "corroborate", "main" to main, "extra" to extra, "byName" to byName, "boards" to boards.map { e -> mapOf("key" to e.key, "cards" to piles(e.cards), "starters" to e.starters, "stale" to e.stale) }, "of" to listOf("", ""), "deck" to "", "scripts" to "", "book" to ParityAiPlaybook.text(Playbook("d", lines.take(1)))) {
            lines.take(1).map { MapperCorroboration.find(it, main, extra, Bench.kit, { n -> byName[n] }, BoardLibrary(boards = boards), "", "")?.board }
        }
        val asks = listOf(
            emptyList(), listOf(BoardCard(FxRef.ARCH, Where.FIELD)), listOf(BoardCard(FxRef.PAWN, Where.FIELD, 2)), listOf(BoardCard(FxRef.PAWN, Where.FIELD, 3)), listOf(BoardCard(FxRef.PAWN, Where.SET)), listOf(BoardCard(FxRef.PAWN, Where.SET, 2)),
            listOf(BoardCard(FxRef.CALL, Where.FIELD, 2)), listOf(BoardCard(FxRef.LAMP, Where.HAND), BoardCard(FxRef.SCOUT, Where.BANISHED)), listOf(BoardCard(FxRef.LAMP, Where.GY)), listOf(BoardCard(FxRef.COLOSSUS, Where.GY, 0)), listOf(BoardCard(FxRef.COLOSSUS, Where.GY, -1)),
        )
        a.ask("meets", "meets", "cards" to boards.map { piles(it.cards) }, "asks" to asks.map { it.map(::card) }) { boards.map { b -> asks.map { MapperCorroboration.meets(b.cards, it) } } }
    }

    private fun piles(c: BoardCards) = listOf(c.monsters, c.setMonsters, c.spells, c.set, c.hand, c.gy, c.banished)
}

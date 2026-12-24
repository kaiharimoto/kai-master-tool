package com.kaiharimoto.neue.builder

import app.cash.sqldelight.driver.jdbc.sqlite.JdbcSqliteDriver
import com.kaiharimoto.mastertool.core.deck.IssueSeverity
import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.deck.DeckGroupsCodec
import com.kaiharimoto.mastertool.core.deck.GroupSets
import com.kaiharimoto.mastertool.core.deck.Lens
import com.kaiharimoto.mastertool.core.deck.StoredGroups
import com.kaiharimoto.mastertool.core.hand.Ask
import com.kaiharimoto.mastertool.core.hand.HandGoal
import com.kaiharimoto.mastertool.core.hand.HandGoals
import com.kaiharimoto.mastertool.core.model.BanStatus
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.mastertool.ui.deckbuilder.KeepFirst
import com.kaiharimoto.mastertool.ui.deckbuilder.Toast
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.tools.DeckToolScenes
import com.kaiharimoto.neue.tools.card
import java.util.LinkedHashMap
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject

/** A fixed source of numbers, `ParityJson`'s of `:core`: the scripts must not change when a library's own does. */
internal class Draw(seed: Long) {
    private var x = seed

    private fun next(): Long {
        x += -0x61c8864680b583ebL
        var z = x
        z = (z xor (z ushr 30)) * -0x40a7b892e31b1a47L
        z = (z xor (z ushr 27)) * -0x6b2fb644ecceee15L
        return z xor (z ushr 31)
    }

    /** A whole number from 0 up to, not including, [n]. */
    fun below(n: Int): Int = ((next() ushr 1) % n).toInt()

    /** One in [n]. */
    fun rarely(n: Int): Boolean = below(n) == 0

    fun <T> of(all: List<T>): T = all[below(all.size)]

    fun section(): DeckSection = of(DeckSection.entries)

    fun <T> shuffled(all: List<T>): List<T> = all.toMutableList().also { for (i in it.size - 1 downTo 1) { val j = below(i + 1); val was = it[i]; it[i] = it[j]; it[j] = was } }
}

/** A step: what is asked, by its name, and with what. */
internal typealias Step = List<Any?>

/** A part of the builder: what its scripts ask, and how a step of one is done. */
internal interface Part {
    /** How many steps a script has. */
    val steps: Int

    /** The next step, drawn as the app stands. */
    fun next(d: Draw, app: Played): Step

    /** [step] done, and what it answers beside what it leaves; null for nothing. */
    fun play(step: Step, app: Played): Any?

    /** The deck a script begins on. */
    fun on(d: Draw): Int = d.below(BuilderScripts.decks.size)

    /** What is made ready before a script. */
    fun begin(app: Played) {}

    /** What a step said, as it is written. */
    fun said(said: Any?): Any? = said

    /** What a step leaves, by name: only what has changed is written. */
    fun left(app: Played): Map<String, Any?> = app.stands()
}

/** The app a script is played on, and what is kept between its steps. */
internal class Played(val h: NeueHolders) {
    val state: DeckBuilderState get() = h.builder

    /** The notes with an Undo said so far. */
    val notes = mutableListOf<Toast>()

    /** How the deck stood as each was said. */
    private val stood = mutableListOf<Any>()

    /**
     * Whether the Undo of the note [at] is pressed as a script goes: not a deleted group's once anything was edited since. It takes
     * back whatever was edited last, against `UndoToken`'s own rule, and the port's takes back its own edit or none (B760).
     */
    fun pressed(at: Int): Boolean = !notes[at].message.endsWith("Its cards stay in the deck") || stood[at] == state.stands()

    /** Ids the app made, by the order they were first met in: `g-1`, `q-1`. */
    private val made = LinkedHashMap<String, String>()

    private fun met(id: String) {
        if (id.matches(MINTED) && id !in made) made[id] = "${id.take(1)}-<${made.size + 1}>"
    }

    fun named(id: String): String = made[id] ?: id

    /** [at]th group as they are listed; null when there is none. */
    fun group(at: Int): DeckGroup? = state.groups.ordered().getOrNull(at)

    /** What the last step said, and whether it can be taken back: put away as it is read. */
    fun said(): Any? = state.toast?.let { toast ->
        state.consumeToast()
        if (toast.undo != null) { notes += toast; stood += state.stands() }
        listOf(toast.message, toast.undo != null)
    }

    fun tied(): Boolean = (state.groupSets.sets.map { it.groups } + state.groups).any { all -> all.groups.distinctBy { it.order }.size < all.groups.size }

    private fun codes(ids: List<CardId>) = ids.map { it.value }

    private fun named(e: JsonElement): JsonElement = when (e) {
        is JsonPrimitive -> if (e.isString) JsonPrimitive(named(e.content)) else e
        is JsonArray -> JsonArray(e.map(::named))
        is JsonObject -> JsonObject(e.entries.associate { (k, v) -> named(k) to named(v) })
    }

    /** The builder as it stands. */
    fun stands(): Map<String, Any?> {
        val s = state
        s.groups.groups.forEach { met(it.id) }
        s.goals.goals.forEach { met(it.id) }
        s.groupSets.sets.forEach { set -> met(set.id); set.groups.groups.forEach { met(it.id) } }
        s.groupDraft?.editingId?.let(::met)
        val told = s.history()
        val issues = s.validation.issues
        return linkedMapOf(
            "main" to codes(s.deck.main), "extra" to codes(s.deck.extra), "side" to codes(s.deck.side),
            "name" to s.deckName, "id" to s.deckId, "unsaved" to s.dirty,
            "payload" to s.extendedNow()?.let(::named),
            "out" to (s.lens == Lens.ROLES), "alone" to s.isolatedKey?.let(::named),
            "draft" to s.groupDraft?.let { d -> listOf(d.editingId?.let(::named), d.name, d.color, codes(d.selection.toList())) },
            "in" to (s.deck.main + s.deck.extra + s.deck.side).map { id -> s.groups.groupOf(id)?.let(::named) },
            "undo" to told.done, "redo" to told.undone,
            "issues" to listOf(issues.count { it.severity == IssueSeverity.ERROR }, issues.count { it.severity != IssueSeverity.ERROR }),
            "copies" to BuilderScripts.pool.joinToString("") { s.remaining(it).toString() },
            "held" to BuilderScripts.pool.joinToString("") { c -> DeckSection.entries.joinToString("") { s.copiesIn(c.id, it).toString(16) } },
            // For each card, three figures a place it may come from (the pool, then each section): where it may be let go.
            "lands" to BuilderScripts.pool.joinToString(" ") { c ->
                (listOf(null) + DeckSection.entries).joinToString("") { from -> DeckSection.entries.sumOf { to -> if (s.canDrop(c, from, to)) 1 shl to.ordinal else 0 }.toString() }
            },
        )
    }

    private companion object {
        /** `Random.nextLong().toString(16)`. */
        val MINTED = Regex("[gq]--?[0-9a-f]{5,}")
    }
}

/** The made-up pool and decks, and a file of scripts of a [Part]. */
internal object BuilderScripts {
    private fun id(n: Int) = DeckToolScenes.id(n)

    private fun more(n: Int, frame: String) = Card(
        id(n), "Lamp Post $n", if (frame == "effect") "Effect Monster" else "Fusion Monster", frame, "Gain ${n}00 LP.", "Machine", atk = n * 10, def = 0, level = 1 + n % 8, alternateIds = listOf(id(n)),
    )

    /** The tools' pool, and enough beside it to fill a deck; two cards wear another picture. */
    val pool: List<Card> = DeckToolScenes.cards + (20..39).map { more(it, "effect") } + (40..46).map { more(it, "fusion") } + listOf(
        more(50, "effect").copy(name = "Two-Faced Lamp", alternateIds = listOf(id(50), id(150), id(151)), tcgBanStatus = BanStatus.SEMI_LIMITED),
        more(51, "fusion").copy(name = "Two-Faced Lantern", alternateIds = listOf(id(51), id(161))),
    )

    /** Every passcode a deck here may hold, another picture's and a stranger's too. */
    private val codes: List<CardId> = pool.flatMap { it.alternateIds } + CardId(912_345_678)

    private fun of(vararg n: Int) = n.map(::id)

    private val starters = DeckGroup("g-start", "Starters", 2, 0)
    private val walls = DeckGroup("g-wall", "Walls", 0, 1)
    private val lamps = DeckGroup("g-lamp", " Lamps ", 4, 2)
    private val first = DeckGroups(listOf(starters, walls, lamps), mapOf(id(1) to "g-start", id(2) to "g-start", id(6) to "g-wall", id(50) to "g-lamp", id(8) to "g-start"), of(6, 1, 2))
    private val goals = HandGoals(listOf(HandGoal("q-opens", "Opens", asks = mapOf("g-start" to Ask.AT_LEAST_1)), HandGoal("q-odd", "", condition = "Walls>=1 | Starters>=2")))
    private val sets = GroupSets.PLAIN.add(first, copy = false, name = "By turn").first.let { it.rename(it.sets.first().id, "By job") }

    private fun payload(stored: StoredGroups) = DeckGroupsCodec.write(buildJsonObject { put("notes", "Keep these."); putJsonObject("siding") { put("odd", 1) } }, stored)

    /** The decks a script may begin on, and open. */
    val decks: List<Triple<String, Deck, JsonObject?>> = listOf(
        Triple("Lanterns", Deck(of(1, 1, 1, 2, 2, 3, 103, 4, 6, 6, 7, 14, 14, 50, 150), of(8, 9, 10, 51), of(7, 7, 4)), payload(StoredGroups(first, Lens.ROLES, goals))),
        Triple("Two ways", Deck(of(1, 2, 2, 6, 6, 50, 151, 20, 20, 21), of(8, 161), of(1)), payload(StoredGroups(DeckGroups(listOf(lamps), mapOf(id(20) to "g-lamp")), Lens.DECK, HandGoals.EMPTY, sets))),
        Triple("Full", Deck((20..39).flatMap { of(it, it, it) }, (40..46).flatMap { of(it, it) } + id(8), of(1, 1, 2, 2, 3, 4, 6, 6, 7, 7, 7, 14, 14, 14, 50)), null),
        Triple("One short", Deck((20..39).flatMap { of(it, it, it) }.dropLast(1), (40..46).flatMap { of(it, it) }, of(1, 1, 2, 2, 3, 4, 6, 6, 7, 7, 14, 14, 14, 50)), null),
        Triple("", Deck.EMPTY, null),
        Triple("Strange", Deck(of(5, 5, 13, 13, 13, 11, 8) + CardId(912_345_678), of(1, 9), of(12, 12, 9)), null),
    )

    fun deckId(n: Int) = "deck-$n"

    fun a(d: Draw): Card = d.of(pool)

    fun someCodes(d: Draw, most: Int): List<CardId> = List(d.below(most + 1)) { d.of(codes) }

    fun waited(what: () -> Boolean) = runBlocking { withTimeout(10_000) { while (!what()) delay(1) } }

    /** [n]th of [decks] opened as it was first kept, whatever stood there let go. */
    fun open(app: Played, n: Int) {
        val (name, deck, extended) = decks[n]
        runBlocking { app.h.deps.deckRepository.save(deckId(n), name, deck, extended) }
        var there = false
        app.state.load(deckId(n), KeepFirst.NEVER) { there = true }
        waited { there }
    }

    fun json(value: Any?): JsonElement = when (value) {
        null -> JsonNull
        is JsonElement -> value
        is String -> JsonPrimitive(value)
        is Number -> JsonPrimitive(value)
        is Boolean -> JsonPrimitive(value)
        is List<*> -> JsonArray(value.map(::json))
        is Map<*, *> -> JsonObject(value.entries.associate { (k, v) -> k as String to json(v) })
        else -> error("not written: $value")
    }

    private var driver: JdbcSqliteDriver? = null

    /** The library written to, or refusing it. */
    fun refuses(on: Boolean) {
        for (what in listOf("INSERT", "UPDATE")) {
            driver!!.execute(null, "DROP TRIGGER IF EXISTS refused_$what", 0)
            if (on) driver!!.execute(null, "CREATE TRIGGER refused_$what BEFORE $what ON deckEntity BEGIN SELECT RAISE(ABORT, 'no room'); END", 0)
        }
    }

    fun file(which: List<Int>, part: () -> Part): String {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Unconfined)
        try {
            val h = TestHolders.make(scope, cards = pool, clock = { DeckToolScenes.BEGAN }, opened = { driver = it }, library = Dispatchers.Unconfined) { library, _ ->
                decks.forEachIndexed { n, (name, deck, extended) -> library.save(deckId(n), name, deck, extended) }
            }
            // The pool is asked after once as the app opens, and nothing answers here: said, and put away.
            waited { h.builder.toast != null && !h.builder.isSyncing }
            val scripts = which.map { script(part(), h, it) }
            return buildString {
                append("{\"format\":1,\n\"today\":").append(json(h.builder.today)).append(",\n\"cards\":[\n").append(pool.joinToString(",\n") { card(it).toString() })
                append("\n],\n\"decks\":[\n")
                append(decks.joinToString(",\n") { (name, deck, extended) -> json(listOf(name, deck.main.map { it.value }, deck.extra.map { it.value }, deck.side.map { it.value }, extended)).toString() })
                append("\n],\n\"scripts\":[\n").append(scripts.joinToString(",\n")).append("\n]}\n")
            }
        } finally {
            scope.cancel()
        }
    }

    /** One script: the deck it begins on, then each step, what it answered, and what it changed. */
    private fun script(part: Part, h: NeueHolders, n: Int): String {
        val d = Draw(part::class.simpleName.hashCode() * 1_000_003L + n)
        val app = Played(h)
        val on = part.on(d)
        // As the app is first opened, but that nothing is saved by itself: what an earlier script chose is not taken along.
        h.neue.update(persist = false) { NeuePreferences(autoSave = false) }
        h.drag.cancel()
        h.neue.selection = null
        h.neue.viewing = null
        h.neue.poolCursor = 0
        h.setGroups(false)
        part.begin(app)
        open(app, on)
        h.builder.consumeToast()
        var was = part.left(app)
        val lines = mutableListOf(json(was).toString())
        for (i in 1..part.steps) {
            val step = part.next(d, app)
            val answer = part.play(step, app)
            val said = part.said(app.said())
            // Two groups in one place stand by their ids, which are drawn anew each time: nothing more can be asked of it.
            if (app.tied()) break
            val now = part.left(app)
            val changed = now.filter { (k, v) -> json(v) != json(was[k]) }
            was = now
            lines += JsonArray(buildList { add(json(step)); add(json(answer)); add(json(said)); add(json(changed)) }).toString()
        }
        return "{\"script\":$n,\"on\":$on,\"steps\":[\n" + lines.joinToString(",\n") + "\n]}"
    }
}

/** What a hand, Ai and the groups' panel do to the deck through `DeckBuilderState`, one change after another. */
internal class BuilderEdits : Part {
    override val steps = 45

    private val names = listOf("Engine", " Bricks ", "", "   ", "Hand traps", "Starters")

    override fun next(d: Draw, app: Played): Step {
        val s = app.state
        val card = BuilderScripts.a(d).id.value
        val section = d.section()
        val at = { of: DeckSection -> d.below(s.deck[of].size + 2) - if (d.rarely(6)) 1 else 0 }
        val groups = s.groups.ordered().size
        // A place among the groups, now and then one too far.
        val group = d.below(groups + 1)
        val sets = s.groupSets.sets.size
        return when (d.below(if (s.groupDraft != null) 41 else 36)) {
            0, 1, 2 -> listOf("add", card, section.name)
            3, 4 -> listOf("add at", card, section.name, at(section))
            5 -> listOf("count", card, section.name, d.below(5))
            6, 7 -> d.section().let { to -> listOf("move", section.name, at(section), to.name, at(to)) }
            8, 9 -> listOf("remove", section.name, at(section))
            10 -> listOf("remove all", s.deck[section].let { if (it.isEmpty()) card else d.of(it).value }, section.name)
            11 -> listOf("order", section.name, d.shuffled(s.deck[section]).let { if (d.rarely(5)) it.drop(1) else if (d.rarely(5)) it.dropLast(1) + s.deck[section].take(1) else it }.map { it.value })
            12 -> listOf("fitted", if (d.rarely(4)) s.groups.fitted.map { it.value } else d.shuffled(s.deck.main.distinct()).map { it.value })
            13 -> listOf("cards", if (d.rarely(4)) s.deck.main.map { it.value } else BuilderScripts.someCodes(d, 12).map { it.value }, s.deck.extra.map { it.value }, s.deck.side.map { it.value }, d.of(listOf("Changed.", "Put back.")))
            14 -> if (d.rarely(3)) listOf("adopt", d.below(BuilderScripts.decks.size), "Brought") else listOf("add", card, section.name)
            15 -> if (d.rarely(3)) listOf("new") else listOf("remove", section.name, at(section))
            16 -> listOf("rename", d.of(listOf("Lanterns", "", " Tide ", s.deckName)))
            17 -> listOf("groups", d.below(2) == 0)
            // One is seen alone from the groups' panel, which is there while they are out.
            18 -> if (groupsOn(s)) listOf("alone", group) else listOf("groups", true)
            19 -> listOf("group name", group, d.of(names))
            20 -> listOf("group colour", group, d.below(6))
            21 -> listOf("group move", group, if (d.below(2) == 0) -1 else 1)
            22 -> listOf("group delete", group)
            23, 24 -> listOf("assign", (s.deck.main + s.deck.extra + s.deck.side).let { if (it.isEmpty()) card else d.of(it).value }, if (d.rarely(4)) null else group)
            25, 26 -> listOf("draw up", if (d.below(2) == 0) null else card)
            27 -> listOf("edit group", group)
            28 -> d.below(sets + 1).let { listOf("set use", it) }
            29 -> if (sets < 4) listOf("set add", d.below(2) == 0) else listOf("set delete", d.below(sets + 1))
            30 -> if (d.below(2) == 0) listOf("set name", d.below(sets + 1), d.of(names)) else listOf("set delete", d.below(sets + 1))
            31 -> if (d.rarely(3)) listOf("goal delete", d.below(s.goals.goals.size + 1)) else listOf("goal", d.below(s.goals.goals.size + 1), d.of(names), d.of(listOf(-1, group)), d.below(Ask.entries.size), d.of(listOf("", "Starters>=1")))
            32, 33 -> listOf("undo")
            34 -> listOf("redo")
            35 -> (if (app.notes.isNotEmpty() && d.below(2) == 0) (if (d.below(2) == 0) app.notes.lastIndex else d.below(app.notes.size)) else null)?.takeIf(app::pressed)?.let { listOf("back", it) } ?: listOf("travel", d.below(9) - 4)
            36, 37 -> listOf("vote", (s.deck.main + s.deck.extra + s.deck.side).let { if (it.isEmpty() || d.rarely(5)) card else d.of(it).value })
            38 -> listOf("draft name", d.of(names))
            39 -> listOf("draft colour", d.below(6))
            else -> listOf(d.of(listOf("draft save", "draft save", "draft cancel", "draft delete")))
        }
    }

    private fun cards(it: Any?) = (it as List<*>).map { n -> CardId(n as Int) }

    override fun play(step: Step, app: Played): Any? {
        val s = app.state
        fun card(at: Int) = s.index.byId(CardId(step[at] as Int))!!
        fun section(at: Int) = DeckSection.valueOf(step[at] as String)
        fun n(at: Int) = step[at] as Int
        fun set(at: Int) = s.groupSets.sets.getOrNull(n(at))?.id ?: "nowhere"
        when (step[0]) {
            "add" -> return s.addCard(card(1), section(2))
            "add at" -> return s.addCardAt(card(1), section(2), n(3))
            "count" -> s.setCount(card(1), section(2), n(3))
            // As a hand has it: a card it can hold is one that is there, and that the pool knows.
            "move" -> return s.index.byId(s.deck[section(1)].getOrNull(n(2)) ?: return null)?.let { s.moveCardTo(it, section(1), n(2), section(3), n(4)) }
            "remove" -> return s.index.byId(s.deck[section(1)].getOrNull(n(2)) ?: return null)?.let { s.removeAt(it, section(1), n(2)) }
            "remove all" -> s.index.byId(CardId(n(1)))?.let { s.removeAllCopies(it, section(2)) }
            "order" -> return s.reorderSection(section(1), cards(step[2]))
            "fitted" -> s.setFittedOrder(cards(step[1]))
            "cards" -> s.setCards(Deck(cards(step[1]), cards(step[2]), cards(step[3])), step[4] as String)
            "adopt" -> BuilderScripts.decks[n(1)].let { (_, deck, extended) -> unasked(s) { s.adoptDeck(deck, step[2] as String, extended) } }
            "new" -> unasked(s) { s.newDeck(KeepFirst.NEVER) }
            "rename" -> s.rename(step[1] as String)
            "groups" -> app.h.setGroups(step[1] as Boolean)
            "alone" -> app.group(n(1))?.let { s.toggleIsolation(it.id) }
            // `GroupsPanel`'s own, as its row does them.
            "group name" -> app.group(n(1))?.let { g -> (step[2] as String).trim().let { name -> if (name.isNotEmpty() && name != g.name) s.updateGroups { it.upsert(g.copy(name = name)) } } }
            "group colour" -> app.group(n(1))?.let { g -> s.updateGroups { it.upsert(g.copy(color = n(2))) } }
            "group move" -> app.group(n(1))?.let { g -> s.updateGroups { it.reorder(g.id, n(1) + n(2)) } }
            "group delete" -> app.group(n(1))?.let { g -> com.kaiharimoto.neue.shell.deleteGroup(s, g.id) }
            "assign" -> s.assignCardToGroup(CardId(n(1)), step[2]?.let { app.group(it as Int)?.id ?: return null })
            "draw up" -> s.startGroupDraft(seed = step[1]?.let { CardId(it as Int) })
            "edit group" -> app.group(n(1))?.let(s::editGroup)
            "vote" -> s.toggleDraftSelection(CardId(n(1)))
            "draft name" -> s.setDraftName(step[1] as String)
            "draft colour" -> s.setDraftColor(n(1))
            "draft save" -> s.saveGroupDraft()
            "draft cancel" -> s.cancelGroupDraft()
            "draft delete" -> s.deleteDraftGroup()
            "set use" -> s.useGroupSet(set(1))
            "set add" -> s.addGroupSet(step[1] as Boolean)
            "set name" -> s.renameGroupSet(set(1), step[2] as String)
            "set delete" -> s.deleteGroupSet(set(1))
            "goal" -> {
                s.goals.goals.getOrNull(n(1))?.let { s.openGoal(it.id) } ?: s.newGoal()
                s.setGoalName(step[2] as String)
                if (n(3) >= 0) s.setGoalAsk(app.group(n(3))?.id ?: HandGoal.UNGROUPED, Ask.entries[n(4)])
                s.setGoalCondition(step[5] as String)
                s.saveGoal()
            }
            "goal delete" -> s.goals.goals.getOrNull(n(1))?.let { s.openGoal(it.id); s.deleteGoal() }
            "undo" -> s.undo()
            "redo" -> s.redo()
            "travel" -> s.travel(n(1))
            "back" -> app.notes[n(1)].undo!!()
            else -> error("no such step: $step")
        }
        return null
    }

    /** What takes the deck's place, with nothing owed: a deck never saved is let go of. */
    private fun unasked(s: DeckBuilderState, takes: () -> Unit) {
        takes()
        if (s.asking != null) s.answer(save = false)
        // What stood there and was saved once is written first, away from here; then what takes its place says so.
        BuilderScripts.waited { s.toast != null }
    }
}

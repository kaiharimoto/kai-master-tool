package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.deck.GroupSet
import com.kaiharimoto.mastertool.core.deck.GroupSets
import com.kaiharimoto.mastertool.core.deck.GroupStats
import com.kaiharimoto.mastertool.core.deck.GroupDraft
import com.kaiharimoto.mastertool.core.deck.GroupDrafts
import com.kaiharimoto.mastertool.core.hand.Ask
import com.kaiharimoto.mastertool.core.hand.HandGoal
import com.kaiharimoto.mastertool.core.hand.HandGoals
import com.kaiharimoto.mastertool.core.layout.TextFirst
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.motion.DeskLean
import com.kaiharimoto.mastertool.core.motion.LeanField
import com.kaiharimoto.mastertool.core.motion.LeanPose
import com.kaiharimoto.mastertool.core.prefs.CardList
import com.kaiharimoto.mastertool.core.prefs.CardLists
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R7.13, the builder's last pieces.
 *
 * group-sets: a deck's sets of groups as they are chosen, made, copied, renamed, deleted and moved.
 * group-stats: a deck's groups in numbers.
 * group-cards: cards given to groups and taken out of them, every printing together.
 * group-drafts: a group drawn up or edited and kept, and the groups put in, taken out, moved and coloured.
 * hand-goals: the deck's questions as they are written, changed, and pruned of a group that is gone.
 * card-lists: the lists of cards kept for consideration.
 * text-first: a card's words fitted before its picture.
 * desk-lean: the deck leaning toward the pointer and a carried card behind it.
 *
 * Cards are made up, from 900000001 on. A float or a double is its raw bits in hexadecimal.
 */
internal object ParityBuilder {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane("group-sets", "com.kaiharimoto.mastertool.core.deck.GroupSets", sets()),
        ParityLane("group-stats", "com.kaiharimoto.mastertool.core.deck.GroupStats", stats()),
        ParityLane("group-cards", "com.kaiharimoto.mastertool.core.deck.DeckGroups.assignCard", given()),
        ParityLane("group-drafts", "com.kaiharimoto.mastertool.core.deck: GroupDraft, GroupDrafts, DeckGroups", drafts()),
        ParityLane("hand-goals", "com.kaiharimoto.mastertool.core.hand: Ask, HandGoal, HandGoals", goals()),
        ParityLane("card-lists", "com.kaiharimoto.mastertool.core.prefs.CardLists", lists()),
        ParityLane("text-first", "com.kaiharimoto.mastertool.core.layout.TextFirst", texts()),
        ParityLane("desk-lean", "com.kaiharimoto.mastertool.core.motion: DeskLean, LeanField", leans()),
    )

    private const val BASE = 900000000

    private fun strings(all: Iterable<String>): JsonArray = buildJsonArray { all.forEach { add(it) } }

    private fun ints(all: Iterable<Int>): JsonArray = buildJsonArray { all.forEach { add(it) } }

    private fun rows(all: Iterable<List<String>>): JsonArray = buildJsonArray { all.forEach { add(strings(it)) } }

    private fun bits(x: Float): String = java.lang.Integer.toHexString(x.toRawBits()).padStart(8, '0')

    private fun bits(x: Double): String = java.lang.Long.toHexString(x.toRawBits()).padStart(16, '0')

    private fun case(name: String, input: JsonObjectBuilder.() -> Unit, answer: List<String>) =
        ParityCase(name, buildJsonObject(input), buildJsonObject { put("says", strings(answer)) })

    // ---- group-sets ---------------------------------------------------------------------------------------------------

    /** The groups a script calls [key]: one group of that name holding one card; none for "-". */
    private fun groupsOf(key: String): DeckGroups =
        if (key == "-") DeckGroups.EMPTY else DeckGroups(listOf(DeckGroup(key, key, 0, 0)), mapOf(CardId(BASE + 1) to key))

    private fun keyOf(groups: DeckGroups): String = groups.groups.firstOrNull()?.name ?: "-"

    private fun said(s: GroupSets, live: DeckGroups): String =
        s.sets.joinToString(" ") { "[${it.id}|${it.name}|${keyOf(it.groups)}]" } + " ${s.active} in ${s.current.id}${if (s.isPlain) " plain" else ""}, live ${keyOf(live)}"

    /** Steps: use id; new name; copy name; name id to; gone id; to id at; draw key; stash; find id. */
    private fun played(start: GroupSets, steps: List<List<String>>): List<String> {
        var s = start
        var live = groupsOf("first")
        return steps.map { w ->
            var found = ""
            fun both(p: Pair<GroupSets, DeckGroups>) { s = p.first; live = p.second }
            when (w[0]) {
                "use" -> both(s.switchTo(w[1], live))
                "new" -> both(s.add(live, copy = false, name = w[1].takeIf { it != "-" }))
                "copy" -> both(s.add(live, copy = true, name = w[1].takeIf { it != "-" }))
                "name" -> s = s.rename(w[1], w[2])
                "gone" -> both(s.remove(w[1], live))
                "to" -> s = s.move(w[1], w[2].toInt())
                "draw" -> live = groupsOf(w[1])
                "stash" -> s = s.stashed(live)
                else -> found = " found ${s.byId(w[1])?.name}"
            }
            said(s, live) + found
        }
    }

    private fun sets(): List<ParityCase> = buildList {
        fun one(name: String, start: List<List<String>>, active: String, vararg steps: String) = add(play(name, start, active, steps.map { it.split('/') }))
        val plain = listOf(listOf("s1", "Set 1", "-"))
        val three = listOf(listOf("s1", "Roles", "a"), listOf("s2", "Set 2", "b"), listOf("s3", "Going second", "c"))
        one("one set and a second", plain, "s1", "new/-", "draw/x", "use/s1", "use/s2", "use/s2", "use/s9", "find/s2", "find/s9")
        one("copies are named after what they copy", plain, "s1", "copy/-", "use/s1", "copy/-", "use/s1", "copy/-", "copy/-", "copy/ Mine ", "copy/   ")
        one("new sets take the next number nobody has", three, "s2", "new/-", "new/-", "gone/s2", "new/-", "gone/s4", "new/-", "new/\u00a0", "new/Set 9")
        one("a name taken already", listOf(listOf("s1", "Set 3", "a"), listOf("s2", "Set 4", "b")), "s1", "new/-", "new/-")
        one("an id taken already", listOf(listOf("s3", "One", "a"), listOf("s4", "Two", "b")), "s4", "new/-", "copy/-")
        one("renamed", three, "s1", "name/s1/  Combo pieces ", "name/s3/", "name/s3/ \t", "name/s8/Nobody", "name/s2/Roles")
        one("renamed back to nothing stored", listOf(listOf("s1", "Mine", "-")), "s1", "name/s1/Set 1", "name/s1/Set 1 ")
        one("the last is never deleted", plain, "s1", "gone/s1", "gone/s2")
        one("the one in use deleted, the next in use", three, "s2", "draw/z", "gone/s2")
        one("the last in use deleted, the one before in use", three, "s3", "draw/z", "gone/s3", "gone/s2", "gone/s1")
        one("another deleted, the groups as they stand", three, "s2", "draw/z", "gone/s1", "gone/s3", "stash")
        one("an active set that is not there reads as the first", three, "lost", "stash", "use/s1", "gone/s1", "use/s3")
        one("an active set that is not there, the first chosen", three, "lost", "draw/z", "use/s1", "use/s2")
        one("an active set that is not there, another deleted", three, "lost", "gone/s3", "use/s2")
        one("an active set that is not there, the first deleted", three, "lost", "gone/s1")
        one("moved", three, "s2", "to/s1/2", "to/s1/-4", "to/s2/99", "to/s9/0", "to/s3/1", "to/s3/1")
        one("one of a kind without the first name", listOf(listOf("s7", "Set 1", "-")), "s7", "new/-")
        for (run in 1..30) {
            val r = SplitMix(71_300L + run)
            val steps = List(24) { i ->
                val id = "s${1 + r.below(6)}"
                when (r.below(12)) {
                    0, 1, 2 -> listOf("use", id)
                    3 -> listOf("new", if (r.below(3) == 0) "Made ${r.below(4)}" else "-")
                    4, 5 -> listOf("copy", if (r.below(4) == 0) "Made ${r.below(4)}" else "-")
                    6 -> listOf("name", id, listOf("Set ${r.below(5)}", " Roles ", "", "Roles copy")[r.below(4)])
                    7, 8 -> listOf("gone", id)
                    9 -> listOf("to", id, "${r.below(7) - 1}")
                    10 -> listOf("draw", "g$i")
                    else -> listOf("stash")
                }
            }
            add(play("run $run", if (run % 2 == 0) plain else three, "s1", steps))
        }
    }

    private fun play(name: String, start: List<List<String>>, active: String, steps: List<List<String>>): ParityCase {
        val s = GroupSets(start.map { GroupSet(it[0], it[1], groupsOf(it[2])) }, active)
        return case(name, { put("sets", rows(start)); put("active", active); put("steps", rows(steps)) }, played(s, steps))
    }

    // ---- group-stats --------------------------------------------------------------------------------------------------

    /** Ten made-up cards: Monsters 1 to 4 (the first with a second printing, 11), Spells 5 to 7, Traps 8 and 9; 10 is in no pool. */
    private val pool: List<Card> = (1..9).map { n ->
        val (type, frame) = if (n <= 4) "Effect Monster" to "effect" else if (n <= 7) "Spell Card" to "spell" else "Trap Card" to "trap"
        Card(CardId(BASE + n), "Made-up $n", type, frame, alternateIds = if (n == 1) listOf(CardId(BASE + 1), CardId(BASE + 11)) else emptyList())
    }

    private fun card(id: CardId): Card? = pool.firstOrNull { it.id == id || id in it.alternateIds }

    private fun stats(): List<ParityCase> = buildList {
        fun one(name: String, main: List<Int>, extra: List<Int>, side: List<Int>, groups: List<List<String>>, given: List<List<String>>, hand: Int = 5) {
            fun ids(l: List<Int>) = l.map { CardId(BASE + it) }
            val g = DeckGroups(groups.map { DeckGroup(it[0], it[1], it[2].toInt(), it[3].toInt()) }, given.associate { CardId(BASE + it[0].toInt()) to it[1] })
            val r = GroupStats.of(Deck(ids(main), ids(extra), ids(side)), g, ::card, hand)
            add(case(name, {
                put("main", ints(main)); put("extra", ints(extra)); put("side", ints(side)); put("groups", rows(groups)); put("given", rows(given)); put("hand", hand)
            }, r.groups.map { "${it.id} ${it.name} ${it.color}: ${it.main} ${it.extra} ${it.side}, ${it.monsters} ${it.spells} ${it.traps}, ${bits(it.opening)} ${bits(it.openingSecond)} ${bits(it.expected)} ${bits(it.flood)}" } + "${r.ungroupedMain} of ${r.mainSize}"))
        }
        val two = listOf(listOf("b", "Bricks", "2", "1"), listOf("a", "Openers", "0", "0"))
        val forty = (1..10).flatMap { n -> List(4) { n } }
        one("forty cards in two groups", forty, listOf(3, 3), listOf(1, 5, 9), two, listOf(listOf("1", "a"), listOf("2", "a"), listOf("5", "a"), listOf("8", "b"), listOf("10", "b"), listOf("3", "b")))
        one("no deck", emptyList(), emptyList(), emptyList(), two, listOf(listOf("1", "a")))
        one("no groups", forty, emptyList(), emptyList(), emptyList(), listOf(listOf("1", "a")))
        one("a group that is gone holds nothing", forty, emptyList(), listOf(1), two, listOf(listOf("1", "lost"), listOf("2", "a")))
        one("another printing is in the group its card is", listOf(1, 11, 11, 2, 2, 5), listOf(11), listOf(11, 1), two, listOf(listOf("1", "a"), listOf("2", "b")))
        one("a deck smaller than a hand", listOf(1, 2, 3), emptyList(), emptyList(), two, listOf(listOf("1", "a"), listOf("2", "b")))
        one("two with one order, by id", forty, emptyList(), emptyList(), listOf(listOf("z", "Z", "1", "0"), listOf("m", "M", "1", "0")), listOf(listOf("1", "z"), listOf("2", "m")))
        one("a hand of one", forty, emptyList(), emptyList(), two, listOf(listOf("1", "a"), listOf("2", "b")), hand = 1)
        for (run in 1..16) {
            val r = SplitMix(71_400L + run)
            val main = List(20 + r.below(41)) { 1 + r.below(11) }
            val groups = List(1 + r.below(6)) { listOf("g$it", "Group $it", "${r.below(6)}", "${r.below(4)}") }
            one("deck $run", main, List(r.below(6)) { 1 + r.below(11) }, List(r.below(9)) { 1 + r.below(11) }, groups, (1..11).filter { r.below(4) > 0 }.map { listOf("$it", "g${r.below(7)}") }, hand = 3 + r.below(4))
        }
    }

    // ---- group-cards --------------------------------------------------------------------------------------------------

    /** Each card's printings are [n], n + 20 and n + 40: a card is itself by what is left over twenty. */
    private fun given(): List<ParityCase> = buildList {
        fun canonical(id: CardId) = CardId(BASE + (id.value - BASE) % 20)
        fun one(name: String, start: List<List<String>>, ids: List<Int>, steps: List<List<String>>) {
            var g = DeckGroups(listOf("a", "b", "c").map { DeckGroup(it, it, 0, 0) }, start.associate { CardId(BASE + it[0].toInt()) to it[1] })
            add(case(name, { put("start", rows(start)); put("ids", ints(ids)); put("steps", rows(steps)) }, steps.map { w ->
                g = g.assignCard(CardId(BASE + w[0].toInt()), w[1].takeIf { it != "-" }, ids.map { CardId(BASE + it) }, ::canonical)
                g.assignments.entries.joinToString(" ") { "${it.key.value - BASE}:${it.value}" } + " b ${g.byId("b")?.name} d ${g.byId("d")?.name}"
            }))
        }
        val some = listOf(listOf("1", "a"), listOf("22", "b"), listOf("3", "a"))
        val deck = listOf(1, 1, 21, 2, 3, 43, 5)
        one("given, moved and taken out", some, deck, listOf(listOf("5", "c"), listOf("1", "b"), listOf("2", "a"), listOf("3", "-"), listOf("7", "a"), listOf("7", "-"), listOf("9", "-")))
        one("a group that is not there", some, deck, listOf(listOf("1", "d"), listOf("5", "d")))
        one("no cards", emptyList(), emptyList(), listOf(listOf("41", "a"), listOf("1", "b"), listOf("21", "-")))
        for (run in 1..12) {
            val r = SplitMix(71_600L + run)
            one("run $run", List(4) { listOf("${1 + r.below(60)}", "abd"[r.below(3)].toString()) }, List(20) { 1 + r.below(60) }, List(14) { listOf("${1 + r.below(60)}", "abcd-"[r.below(5)].toString()) })
        }
    }

    // ---- group-drafts -------------------------------------------------------------------------------------------------

    private fun said(g: DeckGroups, d: GroupDraft?): String =
        g.groups.joinToString(" ") { "[${it.id}|${it.name}|${it.color}|${it.order}]" } +
            " in ${g.ordered().joinToString("") { it.id }}, cards ${g.assignments.entries.joinToString(" ") { "${it.key.value - BASE}:${it.value}" }}," +
            " fitted ${g.fitted.map { it.value - BASE }}, next ${g.nextColor()}" +
            (d?.let { ", draft ${it.editingId}|${it.name}|${it.color}|${it.isNew}|${it.selection.map { id -> id.value - BASE }}" } ?: "")

    /** Steps: put id name colour order; gone id; to id at; new colour; edit id; name; colour; pick card; keep id for a new one. */
    private fun drafts(): List<ParityCase> = buildList {
        fun one(name: String, cards: List<Int>, steps: List<List<String>>) {
            val section = cards.map { CardId(BASE + it) }
            var g = DeckGroups(
                listOf(DeckGroup("a", "Starters", 2, 0), DeckGroup("b", "Extenders", 3, 1), DeckGroup("c", "Bricks", 0, 2)),
                mapOf(CardId(BASE + 1) to "a", CardId(BASE + 2) to "a", CardId(BASE + 3) to "b", CardId(BASE + 90) to "a", CardId(BASE + 4) to "gone"),
                listOf(CardId(BASE + 3), CardId(BASE + 1)),
            )
            var d: GroupDraft? = null
            add(case(name, { put("cards", ints(cards)); put("steps", rows(steps)) }, steps.map { w ->
                when (w[0]) {
                    "put" -> g = g.upsert(DeckGroup(w[1], w[2], w[3].toInt(), w[4].toInt()))
                    "gone" -> g = g.remove(w[1])
                    "to" -> g = g.reorder(w[1], w[2].toInt())
                    "new" -> d = GroupDraft(color = w[1].toInt())
                    "edit" -> d = g.byId(w[1])?.let { GroupDrafts.edit(g, it, section) }
                    "name" -> d = d?.copy(name = w[1])
                    "colour" -> d = d?.copy(color = w[1].toInt())
                    "pick" -> d = d?.toggle(CardId(BASE + w[1].toInt()))
                    else -> { d?.let { draft -> g = GroupDrafts.commit(g, draft) { w[1] } }; d = null }
                }
                said(g, d)
            }))
        }
        val deck = listOf(1, 1, 2, 3, 4, 5, 6)
        fun s(vararg all: String) = all.map { it.split('/') }
        one("a new group", deck, s("new/4", "pick/5", "pick/1", "pick/5", "pick/6", "name/ Hand traps ", "keep/n1", "new/1", "keep/n2", "keep/n3"))
        one("an old one edited", deck, s("edit/a", "pick/2", "pick/3", "colour/5", "name/", "keep/zz", "edit/a", "name/Openers", "keep/zz", "edit/q", "keep/zz"))
        one("a card that has left the deck", deck, s("edit/a", "keep/zz", "edit/b", "pick/1", "keep/zz"))
        one("the group gone while it is edited", deck, s("edit/b", "gone/b", "keep/n1", "edit/a", "gone/a", "name/", "keep/n2"))
        one("moved", deck, s("to/a/2", "to/a/-1", "to/c/99", "to/c/0", "to/q/0", "put/d/Outs/1/0", "to/d/1", "gone/a", "to/d/0"))
        one("the least used colour", deck, s("put/d/D/4/3", "put/e/E/5/4", "put/f/F/1/5", "put/g/G/2/6", "put/h/H/9/7", "gone/a", "gone/b", "put/b/B/3/1"))
        for (run in 1..14) {
            val r = SplitMix(71_900L + run)
            one("run $run", List(12) { 1 + r.below(9) }, List(24) { i ->
                val id = "abcd"[r.below(4)].toString()
                when (r.below(12)) {
                    0 -> listOf("put", id, "Named ${r.below(3)}", "${r.below(7)}", "${r.below(5)}")
                    1 -> listOf("gone", id)
                    2, 3 -> listOf("to", id, "${r.below(6) - 1}")
                    4 -> listOf("new", "${r.below(6)}")
                    5 -> listOf("edit", id)
                    6 -> listOf("name", listOf("", "  ", "Kept $i")[r.below(3)])
                    7 -> listOf("colour", "${r.below(6)}")
                    8, 9 -> listOf("pick", "${1 + r.below(9)}")
                    else -> listOf("keep", "n$i")
                }
            })
        }
    }

    // ---- hand-goals ---------------------------------------------------------------------------------------------------

    private fun goals(): List<ParityCase> = buildList {
        add(case("the asks", { put("op", "asks") }, Ask.entries.map { "${it.name} ${it.label}" }))
        /** Steps on a deck's questions: put id name condition; ask id group which; prune groups. */
        fun one(name: String, steps: List<List<String>>) {
            var all = HandGoals.EMPTY
            add(case(name, { put("op", "steps"); put("steps", rows(steps)) }, steps.map { w ->
                when (w[0]) {
                    "put" -> all = all.upsert((all.byId(w[1]) ?: HandGoal.blank(w[1])).copy(name = w[2], condition = w[3]))
                    "ask" -> all.byId(w[1])?.let { g -> all = all.upsert(g.with(w[2], Ask.entries[w[3].toInt()])) }
                    else -> all = all.pruned(DeckGroups(w.drop(1).map { DeckGroup(it, it, 0, 0) }, emptyMap()))
                }
                all.goals.joinToString(" ") { g -> "[${g.id}|${g.name}|${g.handSize}|${g.asks.entries.joinToString(",") { "${it.key}=${it.value.name}" }}|${g.condition}|${g.isEmpty}|${g.ask("a").name}]" }
            }))
        }
        one("written", listOf(listOf("put", "q1", "Opens", ""), listOf("ask", "q1", "a", "1"), listOf("ask", "q1", "b", "3"), listOf("ask", "q1", "a", "2"), listOf("put", "q2", "", " \u00a0"), listOf("ask", "q2", "a", "0"), listOf("put", "q2", "", "a>=1"), listOf("ask", "q1", "a", "0"), listOf("ask", "q1", "a", "4")))
        one("pruned", listOf(listOf("put", "q1", "", ""), listOf("ask", "q1", HandGoal.UNGROUPED, "3"), listOf("ask", "q1", "a", "1"), listOf("ask", "q1", "b", "1"), listOf("prune", "a"), listOf("prune")))
        for (run in 1..10) {
            val r = SplitMix(71_700L + run)
            one("run $run", List(20) {
                val id = "q${1 + r.below(3)}"
                when (r.below(8)) {
                    0, 1 -> listOf("put", id, "Named ${r.below(4)}", if (r.below(3) == 0) "a>=${r.below(3)}" else "")
                    2 -> listOf("prune") + listOf("a", "b", "c").filter { r.below(2) == 0 }
                    else -> listOf("ask", id, listOf("a", "b", "c", HandGoal.UNGROUPED)[r.below(4)], "${r.below(5)}")
                }
            })
        }
    }

    // ---- card-lists ---------------------------------------------------------------------------------------------------

    private fun lists(): List<ParityCase> = buildList {
        fun said(l: CardList) = "${l.id}|${l.name}|${l.ids.joinToString(",")}"
        fun one(name: String, lists: List<List<String>>) {
            val all = lists.map { w -> CardList(w[0], w[1], w[2].split(' ').filter { it.isNotEmpty() }.map { it.toInt() }) }
            val cards = listOf(1, 2, 3, -7)
            add(case(name, { put("lists", rows(lists)); put("cards", ints(cards)) }, listOf(CardLists.newId(all), CardLists.newName(all)) + all.flatMap { l ->
                cards.flatMap { c -> listOf(said(CardLists.toggle(l, c)), said(CardLists.add(l, c)), CardLists.replace(all, CardLists.toggle(l, c)).joinToString(" ") { said(it) }) }
            }))
        }
        one("none", emptyList())
        one("the first", listOf(listOf("list-1", "Considering", "3 1 2")))
        one("a first renamed", listOf(listOf("list-1", "Tech", "1")))
        one("ids and names with gaps", listOf(listOf("list-1", "Considering", ""), listOf("list-3", "List 3", "2 2"), listOf("list-4", "List 2", "-7 3 -7")))
        one("names out of order", listOf(listOf("x", "List 2", "1"), listOf("list-3", "Considering", "2")))
        one("one id twice", listOf(listOf("list-1", "One", "1 2 1"), listOf("list-1", "Two", "3")))
    }

    // ---- text-first ---------------------------------------------------------------------------------------------------

    private fun texts(): List<ParityCase> = buildList {
        /** Words that are [per] pixels high for each pixel of their size. */
        fun one(name: String, asks: List<List<Int>>, sizes: List<Int>) = add(case(name, { put("asks", rows(asks.map { a -> a.map { "$it" } })); put("sizes", ints(sizes)) }, asks.map { (room, fixed, least, most, per) ->
            val f = TextFirst.fit(room.takeIf { it >= 0 }, fixed, least, most, sizes) { it * per }
            "${f.art} ${f.size} ${f.whole}"
        }))
        val asks = listOf(-1, 0, 300, 500, 501, 502, 700, 1200).flatMap { room -> listOf(0, 80).flatMap { fixed -> listOf(140 to 500, 600 to 200, -5 to 0, 0 to -9).flatMap { (a, b) -> listOf(10, 20, 30, 60).map { listOf(room, fixed, a, b, it) } } } }
        one("two sizes", asks, listOf(14, 12))
        one("one size", asks, listOf(14))
        one("every size between", asks, TextFirst.steps(16, 11))
        add(case("the steps", { put("steps", rows(listOf(listOf("14", "12"), listOf("12", "12"), listOf("11", "12"), listOf("20", "9")))) }, listOf(14 to 12, 12 to 12, 11 to 12, 20 to 9).map { (a, b) -> TextFirst.steps(a, b).joinToString(" ") }))
    }

    // ---- desk-lean ----------------------------------------------------------------------------------------------------

    private fun pose(p: LeanPose): String = listOf(p.rotationX, p.rotationY, p.lift, p.dx, p.dy, p.spin).joinToString(" ") { bits(it) }

    private fun asked(all: List<List<Float>>): JsonArray = rows(all.map { a -> a.map { bits(it) } })

    private fun leans(): List<ParityCase> = buildList {
        add(case("the measures", { put("op", "measures") }, listOf(DeskLean.MAX_DEGREES, DeskLean.REACH, DeskLean.HOVER_LIFT, DeskLean.CARRY_LIFT, DeskLean.FLAT_DEGREES, DeskLean.FLAT_LIFT, DeskLean.CARRY_DEGREES, DeskLean.DREAM_REACH).map { bits(it) }))
        val across = listOf(0f, 5e-5f, -0.2f, 0.35f, 0.5f, -0.51f, 0.8f, 1.6f, -2.4f, 3.1f, 3.9f, -4f, 9f, Float.NaN, Float.POSITIVE_INFINITY)
        val near = across.flatMap { x -> across.flatMap { y -> listOf(1f, 0.4f, 0.01f, 0f, -1f).map { listOf(x, y, it) } } }
        add(case("toward the pointer", { put("op", "toward"); put("asked", asked(near)) }, near.map { (x, y, p) -> pose(DeskLean.toward(x, y, p)) }))
        add(case("in a dream", { put("op", "dreamy"); put("asked", asked(near)) }, near.map { (x, y, p) -> pose(DeskLean.dreamy(x, y, p)) }))
        val lags = across.flatMap { x -> across.flatMap { y -> listOf(1f, 0.3f, 0f, -0.5f, 1.5f).map { listOf(x, y, it) } } }
        add(case("carried", { put("op", "carried"); put("asked", asked(lags)) }, lags.map { (x, y, r) -> pose(DeskLean.carried(x, y, r)) }))
        for (run in 1..12) {
            val r = SplitMix(71_500L + run)
            val steps = buildList {
                var x = 400f
                repeat(8) {
                    if (r.below(4) == 0) add(listOf("leave")) else { x += (r.below(400) - 200) / 4f; add(listOf("aim", bits(x), bits(r.below(900) + 0.5f))) }
                    val frames = if (r.below(3) == 0) 90 else 1 + r.below(12)
                    repeat(frames) { add(listOf("step", bits(listOf(1f / 60f, 1f / 144f, 0.1f, 0f)[if (r.below(9) == 0) r.below(4) else run % 2]))) }
                }
            }
            val field = if (run % 3 == 0) LeanField.dreamy() else LeanField()
            add(case("the bump, run $run", { put("op", "field"); put("dreamy", run % 3 == 0); put("steps", rows(steps)) }, steps.map { w ->
                when (w[0]) {
                    "leave" -> field.release()
                    "aim" -> field.aim(of(w[1]), of(w[2]))
                    else -> field.step(of(w[1]))
                }
                "${bits(field.x)} ${bits(field.y)} ${bits(field.presence)} ${field.settled}"
            }))
        }
    }

    private fun of(bits: String): Float = Float.fromBits(bits.toLong(16).toInt())
}

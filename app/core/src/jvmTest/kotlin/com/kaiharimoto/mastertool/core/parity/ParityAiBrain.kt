package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.brain.BrainCheck
import com.kaiharimoto.mastertool.core.ai.brain.BrainChecks
import com.kaiharimoto.mastertool.core.ai.brain.BrainItem
import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.evidence.Proof
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.Source

/*
 * R6.4a, `ai-brain`: how Ai knows an item of what it learned of a deck. The brain's own check records read and written, and
 * every item's state from the stores as they stand: what a run raises, what lets it go, and whose word it is.
 */
internal object ParityAiBrain {
    private val fox = ParityAiPlaybook.fox
    private val print = LinePrint.of(fox)
    private val proven = fox.copy(confidence = Play.Confidence.VERIFIED, check = Check(Check.ENGINE, 100, entry = print, deck = "deck-print", cards = listOf(900000001, 900000002)))

    private fun check(state: String, why: String = "a run said so", item: String = "p:line-1", at: Long = 200, print: String = this.print, deck: String = "deck-print", kind: String = "line", cards: List<Int> = emptyList()) =
        BrainCheck(item, kind, print, deck, state, why, at, 7, 31, 40, "lib", cards)

    private val records = listOf(
        check("measured"), BrainCheck("p:line-1", "line", print, state = "said", why = "", at = 5), check("checked", item = "p:line-8", kind = "ruling", cards = listOf(900000003)),
        BrainCheck("p:card-3", "card", "x", "deck-print", "stale", "cut", 9, followed = 3, decided = 0), check("measured", deck = "other"),
        BrainCheck("p:line-9", "line", "x", "deck-print", "measured", "", 9, null, 1, 3), BrainCheck("p:line-9", "line", "x", "deck-print", "measured", "", 9, 5, 100_000, 1), BrainCheck("p:line-9", "line", "x", "deck-print", "measured", "", 9, 5, null, 4),
        BrainCheck("p:line-9", "line", "x", "deck-print", "measured", "", 9, 5, 2_000_000_000, 1, "lib"), BrainCheck("p:line-9", "line", "x", "deck-print", "measured", "", 9, 5, 1, 2),
        BrainCheck("p:line-9", "line", "x", "deck-print", "measured", "", 9, 5, 3, 0),
    )

    private fun checks(a: Asking) {
        val text = BrainChecks.write(records)
        val old = listOf(
            text, null, "", "[]", "{}", "[{broken",
            // A newer build's key, and a record of before the library and the cards were kept.
            """[{"item":"p:1","kind":"line","print":"x","state":"measured","why":"w","at":4,"later":{"a":1}}]""",
            """[{"item":"p:1","kind":"line","print":"x","deck":"d","state":"weighed","why":"w","at":4,"seed":9,"followed":1,"decided":2}]""",
            """[{"item":"p:1"}]""", """[{"item":"p:1","kind":"line","print":"x","state":"measured","why":null,"at":4}]""",
        )
        for (t in old + ParityStir.documents("brain checks", old.filterNotNull())) a.ask("read", "read", "text" to t) { BrainChecks.read(t).let { listOf(it.size, BrainChecks.write(it)) } }
        val ids = listOf("deck-1", "", "a/b", "D\u00e9ck")
        a.ask("paths", "paths", "ids" to ids) { listOf(BrainChecks.FOLDER) + ids.map(BrainChecks::path) }
        val put = listOf(check("contradicted", at = 1), check("measured", kind = "matchup"), check("said", item = "p:new"))
        a.ask("put", "put", "checks" to text, "put" to put.map { BrainChecks.write(listOf(it)) }) { put.map { BrainChecks.write(BrainChecks.put(records, it)) } }
        val tied = records + check("stale", "tied", at = 200) + check("uncheckable", deck = "", at = 200) + check("contradicted", print = "changed", at = 900)
        val asked = listOf("p:line-1" to print, "p:line-1" to "changed", "p:line-8" to print, "p:none" to "x", "p:card-3" to "x")
        for (prints in listOf(emptySet(), setOf("deck-print"), setOf("other"), setOf("neither"), setOf("neither", "deck-print"))) a.ask("standing on $prints", "standing", "checks" to BrainChecks.write(tied), "asked" to asked, "prints" to prints) {
            asked.map { (item, p) -> BrainChecks.standing(tied, item, p, prints)?.let { listOf(it.state, it.why, it.at) } }
        }
        val refuted = listOf("line-1", "line-2", "card-3", "card-4").map { Play(it, if (it[0] == 'l') Play.Kind.LINE else Play.Kind.CARD, "Entry $it", needs = listOf("Paper Lantern")) }
        fun found(id: String, state: String, deck: String, at: Long, print: String = LinePrint.of(refuted.first { "p:${it.id}" == id })) = BrainCheck(id, if ("line" in id) "line" else "card", print, deck, state, "made up", at)
        val against = listOf(
            found("p:line-1", "contradicted", "deck-print", 5), found("p:line-2", "contradicted", "deck-print", 5), found("p:line-2", "measured", "deck-print", 9), found("p:card-3", "contradicted", "", 5),
            found("p:card-4", "contradicted", "deck-print", 5, print = "other words"),
        )
        val unrefuted = PlaybookCodec.write(Playbook("d", refuted, 5))
        for (prints in listOf(emptySet(), setOf("deck-print"), setOf("other"), setOf("other", "deck-print"))) a.ask("unrefuted on $prints", "unrefuted", "checks" to BrainChecks.write(against), "book" to unrefuted, "prints" to prints) {
            BrainChecks.unrefuted(Playbook("d", refuted, 5), against, prints).entries.map { it.id }
        }
        val decks = listOf("deck-print", "", "other", "none")
        a.ask("sources", "sources", "checks" to text, "decks" to decks) { decks.map { d -> BrainChecks.sources(records, d).map { listOf(it.tool, it.input, it.content) } } }
    }

    private fun item(i: BrainItem) = listOf(i.id, i.layer, i.kind, i.title, i.cards, i.state.word, i.why, i.source)

    private fun states(a: Asking) {
        a.ask("the words", "words") { BrainState.entries.map { listOf(it.word, it.means) } + listOf(listOf(BrainItems.PLAYBOOK, BrainItems.GUIDE, BrainItems.PERSON, BrainItems.AUTHOR, BrainItems.AI, BrainItems.HERE)) }
        val scripts = mapOf(900000001 to "Ember Fox", 900000003 to "Snare Lover", 900000004 to "Four", 900000005 to "Five", 900000006 to "Six")
        val stuck = listOf(emptyList(), listOf("Tide Herald"), listOf("Ember Fox", "Tide Herald"), listOf("Ember Fox", "Tide Herald", "Gate of the Quiet Tide", "Fourth"))
        val more = fox.copy(cards = fox.cards + listOf("Fourth", "Fifth"))
        val entries = listOf(
            "said" to fox.copy(confidence = Play.Confidence.STATED), "shown" to fox, "shown by none" to fox.copy(sources = emptyList()), "said verified" to fox.copy(confidence = Play.Confidence.VERIFIED), "inferred" to fox.copy(confidence = Play.Confidence.INFERRED),
            "proven" to proven, "edited since" to proven.copy(endBoard = "another"), "on no deck" to proven.copy(check = proven.check!!.copy(deck = " ")), "through a script" to proven.copy(check = proven.check!!.copy(cards = (900000001..900000006).toList())),
            "through none" to proven.copy(check = proven.check!!.copy(cards = emptyList(), tool = Check.MAPPER)), "many cards" to more, "a decision" to fox.copy(kind = Play.Kind.DECISION), "a card proven" to proven.copy(kind = Play.Kind.CARD),
        )
        for ((n, p) in entries) {
            val b = Playbook("d", listOf(p))
            val here = LinePrint.of(p)
            val held = listOf(null) + BrainState.entries.map { check(it.word, print = here) } +
                listOf(check("uncheckable", at = 99, print = here), check("uncheckable", at = 100, print = here), check("checked", "", print = here, cards = listOf(900000003, 900000009)), check("measured", deck = "other", print = here), check("weighed", print = here), check("contradicted", print = "gone"))
            for (inert in if (n == "proven" || n == "many cards" || n == "shown") stuck else stuck.take(2)) for (prints in listOf(emptySet(), setOf("deck-print"), setOf("other"))) {
                if (inert.isNotEmpty() && prints.size == 1 && "other" in prints) continue
                a.ask("$n, ${inert.size} stuck on $prints", "of", "book" to ParityAiPlaybook.text(b), "checks" to held.map { c -> c?.let { BrainChecks.write(listOf(it)) } }, "prints" to prints, "scripts" to scripts, "inert" to inert) {
                    held.map { c -> BrainItems.of(b, prints, listOfNotNull(c), { cards -> cards.mapNotNull(scripts::get) }) { it in inert }.single().let { listOf(it.state.word, it.why) } }
                }
            }
        }
        val whole = ParityAiPlaybook.book
        a.ask("the whole book", "items", "book" to ParityAiPlaybook.text(whole), "checks" to BrainChecks.write(records)) { BrainItems.of(whole, checks = records).map(::item) }
        val by = listOf("the person, 2026-10-01", " The Person", "the persona", "YouTube: the person", "theperson", "ch. 4", "", "The Personal Guide", "the person's notes", "the person2", "the person_", "the person(2)")
        val sources = by.map { fox.copy(sources = listOf(Source("ch. 1"), Source(it))) } + fox.copy(sources = emptyList()) + fox.copy(sources = listOf(Source("the person")), confidence = Play.Confidence.INFERRED) + fox.copy(sources = listOf(Source("the person")), confidence = Play.Confidence.VERIFIED)
        a.ask("whose word", "sourceOf", "book" to ParityAiPlaybook.text(Playbook("d", sources))) { sources.map(BrainItems::sourceOf) }
    }

    private val guide = listOf(
        "Game plan: open the [[Ember Fox]] and [[ Tide Herald ]], then [[Ember Fox]] again: 71.2%.", "**Lines:** Ember Fox  into\tTide Herald", "lines: ember fox into tide herald", "Ember Fox into Tide Herald", "Weird label: no section of ours", "", "Goals:",
        "Matchups: " + "w".repeat(200), "Card roles: \u00c9mber \u0130 and [[]] and [[a]b]] [[c", "Side deck: cut 2",
    )

    private fun guides(a: Asking) {
        fun proof(tool: String = "hand_odds", code: String = "") = Proof(tool, "{}", "71.2%", 5, "deck-print", code = code)
        val ledgers = listOf(
            emptyList(),
            guide.take(5).zip(Proven.Status.entries).map { (e, s) -> Proven(e, listOf(proof()), s) },
            listOf(Proven(guide[0]), Proven(guide[1], listOf(proof(), proof("code_run", "odds@2#0123456789abcdef"))), Proven(guide[2], emptyList(), Proven.Status.CONTRADICTED, note = "now 60%"), Proven(guide[3], listOf(proof("world_run"))), Proven(guide[0], listOf(proof("goldfish")), Proven.Status.STALE)),
        )
        for (l in ledgers) a.ask("the guide", "guide", "entries" to guide, "ledger" to Ledger.write(l)) { BrainItems.guide(guide, l).map(::item) }
        a.ask("guide ids", "guideId", "entries" to guide) { guide.map(BrainItems::guideId) }
        val items = BrainItems.of(ParityAiPlaybook.book.copy(entries = ParityAiPlaybook.book.entries + proven.copy(id = "line-20")), checks = records) + BrainItems.guide(guide, ledgers[1])
        val stores = arrayOf<Pair<String, Any?>>("book" to ParityAiPlaybook.text(ParityAiPlaybook.book.copy(entries = ParityAiPlaybook.book.entries + proven.copy(id = "line-20"))), "checks" to BrainChecks.write(records), "entries" to guide, "ledger" to Ledger.write(ledgers[1]))
        a.ask("counted", "count", *stores) { BrainItems.count(items).let { c -> listOf(c.byLayer.map { (l, s) -> listOf(l, s.map { (st, n) -> listOf(st.word, n) }) }, c.total, BrainState.entries.map(c::of)) } }
        val asked = listOf(
            listOf("", null, null, null), listOf("ember fox", null, null, null), listOf("Tide HERALD line", null, null, null), listOf("a", null, null, null), listOf("zzz", null, null, null), listOf("the", "playbook", null, null), listOf("", "guide", null, null),
            listOf("", null, "checked", null), listOf("fox", null, "shown", null), listOf("", null, null, "ember fox"), listOf("tide", "playbook", "said", "Ember Fox"), listOf("  !? ", null, null, null), listOf("\u00e9mber", null, null, null), listOf("snare", null, null, null), listOf("", "none", null, null),
        )
        a.ask("searched", "search", *stores, "asked" to asked) { asked.map { (q, l, s, c) -> BrainItems.search(items, q!!, l, s?.let { w -> BrainState.entries.first { it.word == w } }, c).map { it.id } } }
        val whys = listOf("", " ", "won 5 of 9")
        a.ask("said here", "here", "whys" to whys) { whys.map(BrainItems::here) }
    }

    fun lane(): ParityLane {
        val a = Asking()
        checks(a)
        states(a)
        guides(a)
        return ParityLane("ai-brain", "com.kaiharimoto.mastertool.core.ai.brain: BrainCheck, BrainChecks, BrainState, BrainItem, BrainCounts, BrainItems", a.cases)
    }
}

package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.memory.MemoryChange
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookReview
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LineHints
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookIds
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits.Draft
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookNames
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookSearch
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.playbook.Step
import com.kaiharimoto.mastertool.core.ai.vision.NameMatch
import kotlinx.serialization.json.Json

/*
 * R6.4a, `ai-playbook`: what Ai knows of how a deck is played. Its stored shape read and written (every shape an older
 * build wrote), what a run proves and what lets it go, how an entry is added, updated, folded and removed, how its card
 * names are read, how it is found by words and by the cards in play, and its lines as the search reads them.
 */
internal object ParityAiPlaybook {
    private const val NOW = 1_800_000_000_000L

    val fox = Play(
        id = "line-1", kind = Play.Kind.LINE, title = "Ember Fox into Tide Herald", needs = listOf("Ember Fox"), cards = listOf("Tide Herald"),
        steps = listOf(Step("Ember Fox", "Normal Summon", "Fox on the field"), Step("Gate of the Quiet Tide", "activate, sending  a Fox")),
        endBoard = "Tide Herald and a set Snare", through = listOf("one hand trap", "Pale Conjurer"), weakTo = listOf("Snare Lover"),
        going = Play.Going.FIRST, sources = listOf(Source("ch. 4 \u00a72", "the author's"), Source("replay 12 turn 1")), confidence = Play.Confidence.SHOWN, updatedAt = 5,
    )
    private val proven = fox.copy(confidence = Play.Confidence.VERIFIED, check = Check(Check.ENGINE, 9, seed = 77, note = "reached it", entry = LinePrint.of(fox), deck = "deck-print", library = "lib", first = true, cards = listOf(900000001, 900000002)))
    private val decision = Play(
        id = "decision-2", kind = Play.Kind.DECISION, title = "Snare Lover on the Fox", situation = "They summon the Fox", choice = "Chain Snare Lover", why = "It stops the line\nwhole",
        cards = listOf("Snare Lover", "Ember Fox"), against = "Tidal Glass", againstId = "deck-g", going = Play.Going.SECOND, sources = listOf(Source("ch. 41")),
    )
    private val card = Play(id = "card-3", kind = Play.Kind.CARD, title = "Pale Conjurer", body = "It finds \u00c9mber cards.\nThen it waits.", cards = listOf("Pale Conjurer", " Pale Conjurer "), sources = listOf(Source("ch 4"), Source("Ch. 4")))
    private val matchup = Play(id = "matchup-4", kind = Play.Kind.MATCHUP, title = "Against Tidal Glass", body = "Grind it. " + "w".repeat(487) + "   " + "w".repeat(60), against = "Tidal Glass", againstId = "deck-g", cards = listOf("Snake of Glass"), sources = listOf(Source("you")))
    private val other = Play(id = "matchup-5", kind = Play.Kind.MATCHUP, title = "Against Paper Moon", body = "Go second.", against = "Paper Moon", againstId = "deck-p")
    private val principle = Play(id = "principle-6", kind = Play.Kind.PRINCIPLE, title = "Hold the Snare", body = "Never first.", confidence = Play.Confidence.VERIFIED)
    private val ruling = Play(id = "ruling-7", kind = Play.Kind.RULING, title = "The Gate's cost", body = "Its cost is paid.", cards = listOf("Gate of the Quiet Tide"), confidence = Play.Confidence.INFERRED)
    private val second = Play(
        id = "line-8", kind = Play.Kind.LINE, title = "Two card Fox", needs = listOf("Ember Fox", "Pale Conjurer"),
        steps = listOf(Step("Pale Conjurer", "discard itself"), Step("", "draw"), Step("Ember Fox", "attack")), endBoard = "a Fox", sources = List(7) { Source("replay $it") },
    )
    val book = Playbook("deck-1", listOf(fox, decision, card, matchup, other, principle, ruling, second), next = 9, forwards = mapOf("line-90" to "line-91", "line-91" to "line-1", "a" to "b", "b" to "a", "self" to "self"))
    private val checked = book.copy(entries = listOf(proven, decision.copy(confidence = Play.Confidence.VERIFIED, check = Check("engine", 1)), card.copy(check = Check(Check.GOLDFISH, 2, deck = "old-print"))) + book.entries.drop(3))

    private val every = listOf("Ember Fox", "Ember Fox Duet", "Pale Conjurer", "Snare Lover", "Gate of the Quiet Tide", "Tide Herald", "Infinite Snare", "Snake of Glass", "Glass Ash", "Ash of Embers", "\u00c9tude No. 9", "Go")

    private val plain = Json { }

    /** A playbook as the app writes it. */
    private fun written(b: Playbook?): String? = b?.let(PlaybookCodec::write)

    /** A playbook as a question hands it over: the same, on one line. */
    fun text(b: Playbook): String = plain.encodeToString(Playbook.serializer(), b)
    fun step(s: Step) = mapOf("card" to s.card, "action" to s.action, "result" to s.result)
    private fun source(s: Source) = mapOf("ref" to s.ref, "note" to s.note)

    /** What came of an edit of [from]: its entries' ids, and each entry that is not as it was. */
    private fun outcome(from: Playbook, o: PlaybookEdits.Outcome) = after(from, o.book) + mapOf("said" to o.said, "changed" to o.changed, "message" to o.message.length)
    fun after(from: Playbook, b: Playbook): Map<String, Any?> = mapOf(
        "deck" to b.deckId, "ids" to b.entries.map { it.id }, "next" to b.next, "forwards" to b.forwards,
        "moved" to b.entries.filter { it !in from.entries }.map { plain.encodeToJsonElement(Play.serializer(), it) },
    )

    /** A draft as the tools hand one over: only what it says. */
    fun draft(d: Draft): Map<String, Any?> = listOf(
        "kind" to d.kind, "title" to d.title, "body" to d.body, "cards" to d.cards, "needs" to d.needs, "steps" to d.steps?.map(::step), "endBoard" to d.endBoard,
        "through" to d.through, "weakTo" to d.weakTo, "situation" to d.situation, "choice" to d.choice, "why" to d.why, "against" to d.against, "going" to d.going,
        "sources" to d.sources?.map(::source), "confidence" to d.confidence, "againstId" to d.againstId,
    ).filter { it.second != null }.toMap()

    private fun read(r: PlaybookNames.Read) = when (r) {
        is PlaybookNames.Exact -> mapOf("exact" to r.name, "written" to r.written)
        is PlaybookNames.Resolved -> mapOf("resolved" to r.name, "written" to r.written)
        is PlaybookNames.Unknown -> mapOf("unknown" to r.nearest, "written" to r.written)
    }

    /** What a lesson wrote in a playbook, taken together, and taken back (B1396). */
    private fun reviews(a: Asking) {
        fun p(id: String, body: String, at: Long = 1, check: Boolean = false) =
            Play(id, Play.Kind.PRINCIPLE, "Entry $id", body, updatedAt = at, check = if (check) Check("playbook_check", 3, note = "run", deck = "deck") else null)
        fun b(vararg of: Play) = Playbook("made-up", of.toList(), 9, forwards = mapOf("two" to "one", "old" to "one"))
        val books = listOf(
            b(p("one", "a"), p("two", "b"), p("three", "c")), b(p("one", "a2", 5), p("three", "c", 6, check = true), p("four", "d")), b(p("one", "a2", 5), p("four", "d2"), p("two", "b")), b(p("three", "c", 9)), b(),
        )
        val texts = books.map(PlaybookCodec::write)
        a.ask("a lesson's changes", "review", "books" to texts) {
            val steps = books.zipWithNext().mapNotNull { (x, y) -> PlaybookReview.change(x, y) }
            fun told(c: MemoryChange?) = c?.let { listOf(it.path, it.added, it.removed, it.added.map(PlaybookReview::line)) }
            val nets = (1..steps.size).flatMap { n -> (books + null).map { now -> PlaybookReview.net("made-up", steps.take(n), now) } }
            val backs = (steps + nets.filterNotNull()).flatMap { c -> books.map { now -> PlaybookReview.revert(now, c, NOW).let { listOf(PlaybookCodec.write(it.book), it.left.map { l -> l.id }) } } }
            listOf(steps.map(::told), nets.map(::told), backs, listOf("playbooks/a.json", "playbooks/a.md", "guides/a.json", "playbooks/.json").map(PlaybookReview::isPath), PlaybookReview.line("not an entry"))
        }
    }

    fun lane(): ParityLane {
        val a = Asking()
        stored(a)
        edits(a)
        names(a)
        search(a)
        return ParityLane("ai-playbook", "com.kaiharimoto.mastertool.core.ai.playbook: Playbook, PlaybookCodec, PlaybookPaths, PlaybookIds, LinePrint, PlaybookEdits, PlaybookNames, PlaybookSearch, LineHints; core.ai.vision.NameMatch", a.cases)
    }

    private fun stored(a: Asking) {
        val before = """{"deckId":"d1","entries":[{"id":"line-1","kind":"LINE","title":"The Fox","needs":["Snare"],"steps":[{"card":"Fox","action":"Normal Summon"},""" +
            """{"card":"Gate","action":"fuse"}],"endBoard":"Herald","sources":[{"ref":"ch. 1"}],"confidence":"VERIFIED"},""" +
            """{"id":"matchup-2","kind":"MATCHUP","title":"vs Glass","body":"grind","against":"Glass"}],"next":3}"""
        val stored = listOf(
            written(book)!!, written(checked)!!, before,
            """{"deckId":"d1","entries":[{"id":"line-1","kind":"LINE","title":"t","confidence":"VERIFIED","check":{"tool":"engine","at":5,"seed":7}}],"next":2}""",
            """{"deckId":"d1","entries":[{"id":"decision-1","kind":"DECISION","title":"t","confidence":"VERIFIED","check":{"tool":"engine","at":5,"entry":"  "}}]}""",
            """{"deckId":"d1","later":{"x":[1,2]},"entries":[{"id":"card-1","kind":"CARD","title":"t","later":true,"check":{"tool":"engine","at":5,"later":1}}]}""",
            """{"deckId":"d1","entries":[{"id":"x","kind":"PUZZLE","title":"t"}]}""",
            """{"deckId":"d1","entries":[{"id":"x","kind":"CARD","title":"t","going":"SIDEWAYS","confidence":"SURE","body":null,"cards":null,"updatedAt":null}]}""",
            """{"deckId":"d1","entries":[{"id":"x","kind":"CARD"}]}""",
            """{"deckId":"d1","entries":[{"id":"x","kind":"CARD","title":"t","sources":[{"note":"n"}]}]}""",
            """{deckId:d1,entries:[{id:x,kind:RULING,title:t,body:b}],forwards:{a:b}}""",
            """{"entries":[]}""", "", "   ", "\n", "not json", "[]", "{}", "null", """{"deckId":"d1"}""", """{"deckId":"d1","next":"4"}""", """{"deckId":"d1","next":4.5}""",
            """{"deckId":"d1","forwards":{"a":"b","a":"c"}}""", """{"deckId":"\u00e9\ud83c\udccf"}""",
        )
        for (t in stored + ParityStir.documents("playbooks", stored + text(book))) a.ask("read", "read", "text" to t) {
            PlaybookCodec.read(t, "asked")?.let { b ->
                mapOf("written" to written(b), "size" to b.size, "entries" to b.entries.map { p ->
                    listOf(p.trust.word, p.checked, p.unchecked, p.allCards, LinePrint.of(p))
                })
            }
        }
        a.ask("read nothing", "read", "text" to null) { mapOf("written" to written(PlaybookCodec.read(null, "asked")), "size" to 0, "entries" to emptyList<Any>()) }
        // What each part of an entry does to its print, and to the run that proved it.
        val changed = listOf(
            fox, fox.copy(title = "x", body = "y", cards = emptyList(), through = emptyList(), weakTo = emptyList(), sources = emptyList(), updatedAt = 1, against = "z", why = "w"),
            fox.copy(needs = listOf("EMBER   fox ")), fox.copy(needs = listOf("Ember Fox", "Ash")), fox.copy(needs = listOf("Ash", "Ember Fox")),
            fox.copy(steps = fox.steps.reversed()), fox.copy(steps = fox.steps.map { it.copy(result = "else") }), fox.copy(steps = fox.steps.map { it.copy(action = it.action + "!") }),
            fox.copy(steps = fox.steps.map { it.copy(action = " Normal\tSummon\n") }), fox.copy(steps = fox.steps.map { it.copy(action = "Normal\u00a0Summon") }), fox.copy(endBoard = "nothing"),
            fox.copy(going = Play.Going.EITHER), fox.copy(kind = Play.Kind.CARD), fox.copy(situation = "s", choice = "c"), decision, decision.copy(situation = "They  SUMMON the fox"),
            decision.copy(choice = "wait"), decision.copy(situation = "They wait"), decision.copy(why = "else"), fox.copy(endBoard = "\u0130\u00c9\ud83c\udccf"), Play("", Play.Kind.CARD, ""),
        )
        for (p in changed) a.ask("print", "print", "book" to text(Playbook("d", listOf(p)))) { LinePrint.of(p) }
        val ids = listOf("line-1", " LINE-1 ", "line-9", "", "decision-2", "line-90", "line-91", "a", "b", "self", "none", " line-90")
        a.ask("entries and forwards", "entry", "book" to text(book), "ids" to ids) { ids.map { listOf(book.entry(it)?.id, book.forward(it)) } }
        val chain = Playbook("d", forwards = mapOf("a" to "b", "b" to "c", "c" to "d", "d" to "e", "x" to "y", "y" to "z", "z" to "x"))
        val links = listOf("a", "b", "c", "d", "e", "x", "y", "z")
        a.ask("a chain of forwards", "entry", "book" to text(chain), "ids" to links) { links.map { listOf(chain.entry(it)?.id, chain.forward(it)) } }
        a.ask("defaults", "defaults") {
            val all = Json { encodeDefaults = true }
            listOf(all.encodeToString(Playbook.serializer(), Playbook("d")), all.encodeToString(Play.serializer(), Play("line-1", Play.Kind.LINE, "A line")))
        }
        a.ask("with", "with", "book" to text(book), "play" to text(Playbook("p", listOf(card.copy(title = "changed"), card.copy(id = "none"))))) {
            listOf(after(book, book.with(card.copy(title = "changed"))), after(book, book.with(card.copy(id = "none"))))
        }
        val words = listOf(null, "", "line", " LINE ", "Decision", "card", "matchup", "PRINCIPLE", "ruling", "rulings", "first", "Second ", "either", "stated", "SHOWN", "inferred", " verified", "l\u0131ne", "f\u0130rst")
        a.ask("words", "words", "words" to words) { words.map { listOf(Play.Kind.of(it), Play.Going.of(it), Play.Confidence.of(it)) } }
        a.ask("paths", "paths", "ids" to listOf("deck-1", "a/b", "", "\u00e9 x")) { listOf(PlaybookPaths.DIR) + listOf("deck-1", "a/b", "", "\u00e9 x").map(PlaybookPaths::of) + listOf(Check.ENGINE, Check.MAPPER, Check.GOLDFISH) }
    }

    private fun edits(a: Asking) {
        val src = listOf(Source(" ch. 9 ", " n "), Source("  "), Source("x".repeat(250), "y".repeat(500)))
        val steps = listOf(Step(" Ember Fox ", " summon ", " r "), Step("", ""), Step("", "draw"), Step("Gate", ""))
        val drafts = listOf(
            Draft(kind = Play.Kind.LINE, title = "A new line", needs = listOf(" Ember Fox", "ember fox", ""), steps = steps, endBoard = " a board ", sources = src),
            Draft(kind = Play.Kind.LINE, title = "Short", needs = listOf("Fox"), steps = steps.take(2), endBoard = "b", sources = src),
            Draft(kind = Play.Kind.LINE, title = "No needs", steps = steps, endBoard = "b", sources = src), Draft(kind = Play.Kind.LINE, title = "No board", needs = listOf("Fox"), steps = steps, sources = src),
            Draft(kind = Play.Kind.DECISION, title = "Half", situation = "s", choice = "c", sources = src), Draft(kind = Play.Kind.DECISION, title = "Whole", situation = "s", choice = "c", why = "w", sources = src),
            Draft(kind = Play.Kind.DECISION, title = "No choice", situation = "s", why = "w", sources = src), Draft(kind = Play.Kind.DECISION, title = "No situation", choice = "s", why = "w", sources = src),
            Draft(kind = Play.Kind.MATCHUP, title = "vs", body = "b", sources = src), Draft(kind = Play.Kind.MATCHUP, title = "vs it", against = " Glass ", againstId = " deck-g ", sources = src),
            Draft(kind = Play.Kind.MATCHUP, title = "vs it two", against = "Glass", body = "b", againstId = " deck-g ", sources = src),
            Draft(title = "A principle", body = " held ", sources = src, going = Play.Going.SECOND, confidence = Play.Confidence.INFERRED), Draft(title = "No body", sources = src), Draft(body = "no title", sources = src), Draft(title = "  ", body = "b", sources = src),
            Draft(title = "No source", body = "b"), Draft(title = "Blank source", body = "b", sources = listOf(Source(" "))), Draft(kind = Play.Kind.CARD, title = "pale  conjurer!", body = "again", sources = src),
            Draft(kind = Play.Kind.RULING, title = "Pale Conjurer", body = "another kind", sources = src), Draft(title = "a PRINCIPLE", body = "twice in one call", sources = src),
            Draft(title = "T".repeat(4001), body = "B".repeat(20001) + "  ", cards = List(70) { "Card $it" } + "z".repeat(130), through = List(40) { "t$it" } + listOf("t1", " t2 "), weakTo = listOf("w".repeat(4100), "", "w"), sources = src),
            Draft(title = " " + "T".repeat(4000) + " ", body = "B".repeat(20000), sources = src),
            Draft(kind = Play.Kind.LINE, title = "Long", needs = listOf("Fox"), steps = List(70) { Step("c".repeat(130), "a$it", "r") }, endBoard = "e".repeat(4001), situation = "s".repeat(4001), choice = "c".repeat(4001), why = "w".repeat(4001), against = "g".repeat(4001), sources = src),
        )
        for (sourced in listOf(true, false)) a.ask("add each", "addEach", "book" to text(book), "drafts" to drafts.map(::draft), "sourced" to sourced) { drafts.map { outcome(book, PlaybookEdits.add(book, listOf(it), NOW, sourced)) } }
        a.ask("add many", "add", "book" to text(book), "drafts" to drafts.take(20).map(::draft)) { outcome(book, PlaybookEdits.add(book, drafts.take(20), NOW)) }
        val less = PlaybookEdits.remove(book, "card-3").book
        a.ask("add after one is removed", "add", "book" to text(less), "drafts" to drafts.take(6).map(::draft)) { outcome(less, PlaybookEdits.add(less, drafts.take(6), NOW)) }
        a.ask("overflow", "overflow", "drafts" to drafts.map(::draft)) { drafts.map(PlaybookEdits::overflow) }
        for (c in listOf(null) + Play.Confidence.entries) {
            val d = Draft(title = "t", confidence = c)
            a.ask("from the model", "fromModel", "draft" to draft(d)) { PlaybookEdits.fromModel(d).let { (made, why) -> listOf(draft(made), why) } }
        }
        // Whose word it is (B1398): the person's only where their words are found.
        val heard = listOf("I never go first with it. Keep one Paper Lantern back, whatever they show!", "yes", " ")
        val claims = listOf(
            Draft(sources = listOf(Source("the person, 2026-12-28"))), Draft(sources = listOf(Source("The Person", "keep one PAPER lantern back"))), Draft(sources = listOf(Source("the person: chat", "yes")), confidence = Play.Confidence.STATED),
            Draft(sources = listOf(Source("the person", "one paper lantern backwards"), Source("ch. 4 \u00a73")), confidence = Play.Confidence.SHOWN), Draft(body = "Patient. I never go first with it!\nSo it is.", sources = listOf(Source(" the person "))),
            Draft(sources = listOf(Source("The Personal Guide"), Source("the person2"))), Draft(title = "No source"), Draft(why = "go first with", sources = listOf(Source("the person", "go first"))),
        )
        for (d in claims) for (kept in listOf(emptyList(), listOf(Source("THE PERSON, 2026-12-28 ")), listOf(Source("ch. 1")))) a.ask("from the person", "fromPerson", "draft" to draft(d), "said" to heard, "kept" to kept.map { it.ref }) {
            PlaybookEdits.fromPerson(d, heard, kept).let { (made, why) -> listOf(draft(made), why) }
        }
        reviews(a)
        val updates = listOf(
            "line-1" to Draft(title = "Renamed"), "line-1" to Draft(needs = listOf("Pale Conjurer")), "line-1" to Draft(needs = listOf(" EMBER FOX ")), "line-1" to Draft(steps = steps), "line-1" to Draft(steps = steps.take(1)),
            "line-1" to Draft(endBoard = "less"), "line-1" to Draft(endBoard = ""), "line-1" to Draft(going = Play.Going.EITHER), "line-1" to Draft(body = " b ", cards = listOf("x", "X", "y"), through = listOf("a", "a"), weakTo = listOf(" "), why = "w", situation = "s", choice = "c", against = "g", againstId = " id "),
            " LINE-1 " to Draft(title = "By another case"), "line-7" to Draft(title = "t"), "line-1" to Draft(sources = listOf(Source("CH. 4 \u00a72"), Source("new"))), "line-1" to Draft(confidence = Play.Confidence.STATED),
            "line-1" to Draft(confidence = Play.Confidence.INFERRED), "line-1" to Draft(kind = Play.Kind.CARD), "line-1" to Draft(kind = Play.Kind.CARD, body = "b"), "line-1" to Draft(title = " "),
            "decision-2" to Draft(why = "else"), "decision-2" to Draft(choice = "wait"), "decision-2" to Draft(situation = ""), "ruling-7" to Draft(confidence = Play.Confidence.SHOWN), "ruling-7" to Draft(confidence = Play.Confidence.STATED, sources = src),
            "principle-6" to Draft(body = "B".repeat(20001)), "card-3" to Draft(sources = listOf(Source("ch. 5"))), "matchup-4" to Draft(against = " "),
        )
        val judged = checked.copy(entries = checked.entries.map { if (it.id == "decision-2") it.copy(check = Check("coach", 3, entry = LinePrint.of(it))) else it })
        for (sourced in listOf(true, false)) a.ask("update", "update", "book" to text(judged), "updates" to updates.map { (id, d) -> id to draft(d) }, "sourced" to sourced) {
            updates.map { (id, d) -> outcome(judged, PlaybookEdits.update(judged, id, d, NOW, sourced)) }
        }
        // Folding: what each entry of a kind said, by who says it.
        val bare = Play("line-20", Play.Kind.LINE, "Bare", sources = listOf(Source("CH. 4 \u00a72")))
        val twins = Playbook("d", listOf(
            proven, bare, bare.copy(id = "line-21", needs = listOf("EMBER FOX", "Ash"), steps = listOf(Step("Ash", "banish")), endBoard = "a Fox", through = listOf("one hand trap", "two"), body = "It waits.", situation = "s"),
            proven.copy(id = "line-22", title = "The same run", check = null), fox.copy(id = "line-23", body = "Its own words"), decision, decision.copy(id = "decision-24", why = "It stops more", choice = "", body = "x", confidence = Play.Confidence.VERIFIED),
            card, card.copy(id = "card-25", body = "B".repeat(19990)), card.copy(id = "card-26", body = "", title = "Empty", sources = emptyList()),
        ), next = 30)
        val folds = listOf(
            Triple("line-1", listOf("line-20"), "nothing new"), Triple("line-1", listOf("line-21"), "needs more"), Triple("line-1", listOf("line-22"), "the same"), Triple("line-20", listOf("line-1"), "takes the steps"),
            Triple("line-20", listOf("line-21", "line-1"), "the first that has it"), Triple("line-1", listOf("line-21", "line-23", "line-21"), "one twice"), Triple("LINE-1", listOf("line-1", " line-20 "), "itself by another case"),
            Triple("line-1", listOf(" line-1"), "itself with a space"), Triple("line-1", listOf("LINE-1 ", "line-20"), "itself with a space, beside another"), Triple(" line-1", listOf("line-1"), "the kept one with a space"), Triple("line-1", listOf("line-1"), "itself"), Triple("line-1", emptyList(), "none"), Triple("line-1", listOf("line-99"), "unknown"), Triple("line-99", listOf("line-1"), "unknown keep"),
            Triple("line-1", listOf("decision-2"), "another kind"), Triple("decision-2", listOf("decision-24"), "a decision"), Triple("decision-24", listOf("decision-2"), "a decision back"), Triple("card-3", listOf("card-25"), "past the cap"), Triple("card-26", listOf("card-3"), "into an empty one"),
        )
        a.ask("merge", "merge", "book" to text(twins), "folds" to folds.map { (keep, fold, what) -> mapOf("keep" to keep, "fold" to fold, "what" to what) }) {
            folds.map { (keep, fold, _) -> outcome(twins, PlaybookEdits.merge(twins, keep, fold, NOW)) }
        }
        val removed = listOf("line-1", " Card-3 ", "none")
        a.ask("remove", "remove", "book" to text(book), "ids" to removed) { removed.map { outcome(book, PlaybookEdits.remove(book, it)) } }
        val prints = listOf(emptySet(), setOf("deck-print"), setOf("old-print", "deck-print"), setOf("neither"))
        a.ask("unprove", "unprove", "book" to text(checked), "prints" to prints) { prints.map { after(checked, PlaybookEdits.unproveStale(checked, it)) } }
        val pairs = listOf("The Fox" to "the  FOX!", "The Fox" to "The Fo x", "" to "!!", "\u00c9tude" to "\u00e9tude", "a-b" to "a b", "\ud83c\udccf" to "")
        a.ask("same", "same", "pairs" to pairs) { pairs.map { (x, y) -> PlaybookEdits.same(x, y) } }
        val learned = PlaybookEdits.add(Playbook("d"), (1..12).map { Draft(Play.Kind.PRINCIPLE, "Rule $it", "Hold the lamp.", sources = listOf(Source("ch. 1"))) }, NOW).book
        a.ask("equals, by number", "search", "book" to text(learned), "query" to "lamp", "limit" to 20) { PlaybookSearch.search(learned, "lamp").map { it.play.id to it.score } }
        a.ask("ids", "ids", "book" to text(book)) {
            val all = book.entries.map { p -> PlaybookIds.of(p, 7) to PlaybookIds.apart(p) }
            all.map { (new, apart) -> listOf(new, apart, PlaybookIds.shared(new), PlaybookIds.plain(new), PlaybookIds.plain(apart)) } +
                book.entries.map { p -> listOf(PlaybookIds.shared(p.id)) + book.entries.map { PlaybookIds.same(p, it.copy(id = "x", updatedAt = 1, confidence = Play.Confidence.SHOWN)) } }
        }
        a.ask("caps", "caps") { listOf(PlaybookEdits.BODY_CAP, PlaybookEdits.FIELD_CAP, PlaybookEdits.STEPS_CAP, PlaybookSearch.COMPACT_BODY) }
        a.ask("refusal", "refusal", "book" to text(book)) { book.entries.map { p -> listOf(PlaybookEdits.refusal(p, true), PlaybookEdits.refusal(p, false)) } }
    }

    private fun names(a: Asking) {
        val written = listOf(
            "Ember Fox", " ember fox ", "Fox", "fox duet", "ash", "Ash", "glass", "gate tide", "tide gate", "imperm", "snare", "Snare Lov", "gotqt", "tide", "pc", "xq", "x", "", "  ", "!", "Pale Conjuror", "Pale Conjuror the", "Snak of Glas",
            "Tide Hereld", "Ember Fx", "9", "no", "\u00c9tude", "etude", "Herald Tide", "ef", "efd", "th", "Pale", "conj pale", "Go", "Embre Fox Duet", "infinit snar", "ember  fox  duet", "of the", "gat quiet tide", "Pa le",
        )
        val nears = listOf("all" to every, "few" to listOf("Ember Fox Duet", "Pale Conjurer", "PALE conjurer", " ", "Snake of Glass"), "none" to emptyList(), "ashes" to listOf("Glass Ash", "Ash of Embers", "Ashen Tide"),
            "alike" to listOf("Ember Fox Duet", "Every Fine Day", "Tide Herald", "Tide Herold", "Snake of Glass", "Snake of Grass"))
        for ((n, near) in nears) a.ask("names near $n", "readName", "written" to written, "near" to near, "all" to every, "whole" to (n != "few")) {
            written.map { w -> read(PlaybookNames.read(w, { x -> every.take(3).firstOrNull { it.equals(x, ignoreCase = true) } }, near) { if (n != "few") every.asSequence() else emptySequence() }) }
        }
        val starts = listOf(listOf("a") to listOf("ab"), listOf("a", "a") to listOf("ab"), listOf("a", "b") to listOf("x", "ab", "c", "ba"), listOf("b", "a") to listOf("ab", "ba"), emptyList<String>() to listOf("a"), listOf("") to emptyList(), listOf("") to listOf("a"))
        a.ask("starts words", "startsWords", "pairs" to starts) { starts.map { (w, n) -> PlaybookNames.startsWords(w, n) } }
        val read = { w: String -> PlaybookNames.read(w, { x -> every.firstOrNull { it.equals(x, ignoreCase = true) } }, every) { every.asSequence() } }
        val drafts = listOf(
            Draft(), Draft(cards = listOf("ember fox", "Fox", " imperm ", "imperm", "", "Snare")), Draft(needs = listOf("Pale Conjuror", "nothing like it"), steps = listOf(Step("Pale Conjuror", "x"), Step(" ", "y"), Step(" what ", "z", "r"))),
            Draft(title = "t", cards = listOf("Tide Herald")), Draft(cards = listOf("Glass")),
        )
        for (d in drafts) a.ask("apply", "applyNames", "draft" to draft(d), "all" to every) {
            val (made, reads) = PlaybookNames.apply(d, read)
            mapOf("draft" to draft(made), "reads" to reads.map(::read), "words" to PlaybookNames.words(reads))
        }
        a.ask("no card's", "unknownNames", "book" to text(book), "all" to every.take(2)) { book.entries.map { p -> PlaybookNames.unknown(p) { n -> n in every.take(2) } } }
        val matched = listOf("Ember Fox" to "Ember Fox", "Ember" to "Ember Fox", "Ember Fo" to "Ember Fox", "Embers" to "Ember Fox", "" to "x", "!" to "x", "x" to "!", "Pale Conjuror" to "Pale Conjurer", "Pale Conjurer the Great" to "Pale Conjurer", "abc" to "xyz", "abcdef" to "abcdefghijkl", "abcxef" to "abcdefghijkl", "\u00c9TUDE" to "\u00e9tude no 9", "a--b" to "a b")
        a.ask("name match", "nameMatch", "pairs" to matched) { matched.map { (r, n) -> listOf(NameMatch.normal(r), NameMatch.normal(n), NameMatch.distance(r, n), NameMatch.score(r, n)) } + listOf(listOf(NameMatch.SURE)) }
        for ((r, limit) in listOf("Ember" to 3, "fox" to 2, "" to 3, "glas" to 5, "Snare" to 1, "zzz" to 3, "g" to 9, "e" to 3)) a.ask("best", "best", "read" to r, "names" to every, "limit" to limit) { NameMatch.best(r, every.asSequence(), limit).map { listOf(it.name, it.score) } }
    }

    private fun hits(p: PlaybookSearch.Page) = mapOf("from" to p.from, "total" to p.total, "hits" to p.hits.map { it.play.id to it.score })

    private fun search(a: Asking) {
        val norms = listOf("The Fox!", "  a--b ", "", "\u00c9tude No. 9", "\ud83c\udccfx", "\u0130x", "tab\tbed", "a\u00a0b")
        a.ask("norm", "norm", "texts" to norms) { norms.map(PlaybookSearch::norm) }
        val refs = listOf("ch. 4 \u00a72" to "ch 4", "ch. 41" to "ch 4", "Ch 4" to "ch 4", "ch 4" to "", "replay 12 turn 1" to "replay 12", "replay 123" to "replay 12")
        a.ask("learned from", "learnedFrom", "pairs" to refs) { refs.map { (r, o) -> PlaybookSearch.learnedFrom(r, o) } }
        data class Q(val q: String, val kind: Play.Kind? = null, val cards: List<String> = emptyList(), val source: String? = null, val from: Int = 0, val limit: Int = 20)
        val asked = listOf(
            Q(""), Q("fox"), Q("the Fox"), Q("FOX fox snare"), Q("the a of"), Q("x"), Q("nothing"), Q("", Play.Kind.LINE), Q("fox", Play.Kind.DECISION), Q("", cards = listOf("ember fox")), Q("snare", cards = listOf("Ember Fox!", "Snare Lover", " ")),
            Q("", cards = listOf("  ")), Q("", source = "ch. 4"), Q("", source = " "), Q("fox", source = "replay 1"), Q("", source = "ch 9"), Q("", from = 2, limit = 3), Q("", from = 99), Q("", from = -1, limit = 0), Q("", limit = 200), Q("stops whole"), Q("grind word"), Q("board trap herald"),
        )
        a.ask("page", "page", "book" to text(book), "asked" to asked.map { q -> mapOf("query" to q.q, "kind" to q.kind, "cards" to q.cards, "source" to q.source, "from" to q.from, "limit" to q.limit) }) {
            asked.map { q -> hits(PlaybookSearch.page(book, q.q, q.kind, q.cards, q.source, q.from, q.limit)) }
        }
        a.ask("search", "search", "book" to text(book), "query" to "fox snare", "limit" to 2) { PlaybookSearch.search(book, "fox snare", limit = 2).map { it.play.id to it.score } }
        for (b in listOf(book, checked)) a.ask("render", "render", "book" to text(b)) { b.entries.map { listOf(PlaybookSearch.render(it), PlaybookSearch.render(it, compact = true), PlaybookSearch.line(it)) } }
        val states = listOf(null, "checked", "measured", "shown", "stale", "said", "uncheckable", "contradicted", "x")
        a.ask("states", "states", "states" to states) { states.map { listOf(PlaybookSearch.ByState.weight(it), PlaybookSearch.ByState.tag(it)) } + listOf(listOf(PlaybookSearch.ByState.CONTRADICTED)) }
        relevant(a)
        hints(a)
    }

    private fun relevant(a: Asking) {
        val seats = listOf(
            PlaybookSearch.Position(), PlaybookSearch.Position(hand = listOf("Ember Fox")), PlaybookSearch.Position(hand = listOf("ember fox!", "Pale Conjurer"), first = true),
            PlaybookSearch.Position(hand = listOf("Pale Conjurer"), mine = listOf("Ember Fox"), first = false), PlaybookSearch.Position(mine = listOf("Ember Fox", "Gate of the Quiet Tide")),
            PlaybookSearch.Position(theirs = listOf("Snake of Glass", "Glass")), PlaybookSearch.Position(theirs = listOf("Tidal Glass"), against = "deck-g"), PlaybookSearch.Position(hand = listOf("Snare Lover"), against = "deck-p", first = false),
            PlaybookSearch.Position(hand = listOf("Ember Fox"), theirs = listOf("Snake of Glass"), first = true, against = "deck-g"), PlaybookSearch.Position(theirs = listOf("!")), PlaybookSearch.Position(against = " "),
            PlaybookSearch.Position(hand = listOf("Ember Fox"), against = "deck-x"), PlaybookSearch.Position(hand = listOf("Ember Fox"), theirs = listOf("Snake of Glass", "Tidal Glass"), against = "deck-g"),
            PlaybookSearch.Position(theirs = listOf("Tidal Glass")),
        )
        fun seat(p: PlaybookSearch.Position) = mapOf("hand" to p.hand, "mine" to p.mine, "theirs" to p.theirs, "first" to p.first, "against" to p.against)
        // The entries shown are named by their ids: `render` has their words, and the text's length and end hold the rest.
        fun shown(r: Pair<String, Int>) = listOf(r.first.length, r.first.lines().filter { it.startsWith("[") }.map { it.substringBefore(" \u00b7") }, r.first.takeLast(12), r.second)
        val budgets = listOf(100_000, 700, 1, -1)
        a.ask("relevant", "relevant", "book" to text(book), "seats" to seats.map(::seat), "budgets" to budgets) { seats.map { s -> budgets.map { shown(PlaybookSearch.relevant(book, s, it)) } } }
        a.ask("relevant of nothing", "relevant", "book" to text(Playbook("d")), "seats" to listOf(seat(seats[1])), "budgets" to listOf(100)) { listOf(listOf(shown(PlaybookSearch.relevant(Playbook("d"), seats[1], 100)))) }
        a.ask("relevant in its words", "relevantWords", "book" to text(checked), "at" to seat(seats[2])) { PlaybookSearch.relevant(checked, seats[2], 100_000).first }
        val ids = mapOf("ember fox" to "#1", "ember fox alternate" to "#1", "pale conjurer" to "#2", "snake of glass" to "#3", "snare lover" to "#4", "tidal glass" to "#5")
        val key = { n: String -> PlaybookSearch.norm(n).let { ids[it] ?: it } }
        val sets = listOf(
            emptyMap<String, String>() to emptySet<String>(),
            mapOf("p:line-1" to "contradicted", "p:line-8" to "stale", "p:decision-2" to "checked", "p:card-3" to "uncheckable", "p:matchup-4" to "measured", "p:principle-6" to "shown") to emptySet(),
            mapOf("p:line-1" to "checked", "p:decision-2" to "stale") to setOf("p:line-1", "p:principle-6", "matchup-4"),
        )
        val at = listOf(seats[1].copy(hand = listOf("Ember Fox Alternate")), seats[2], seats[5], seats[6], seats[8], seats[12], seats[13])
        for ((states, cold) in sets) a.ask("relevant by state", "relevant", "book" to text(book), "seats" to at.map(::seat), "budgets" to listOf(100_000, 500), "by" to mapOf("ids" to ids, "states" to states, "cold" to cold)) {
            at.map { s -> listOf(100_000, 500).map { shown(PlaybookSearch.relevant(book, s, it, PlaybookSearch.ByState(key, states, cold))) } }
        }
    }

    private fun hints(a: Asking) {
        val codes = mapOf("Ember Fox" to 900000001, "Gate of the Quiet Tide" to 900000002, "Pale Conjurer" to 900000003, "Alternate Fox" to 900000011)
        val same = mapOf(900000011 to 900000001)
        val more = checked.copy(entries = checked.entries + listOf(
            fox.copy(id = "line-30", needs = listOf(" Alternate Fox ", " "), steps = listOf(Step("Unknown", "x"), Step(" Alternate Fox", "y"), Step("", "z"))),
            proven.copy(id = "line-34", endBoard = "another board"), fox.copy(id = "line-31", needs = listOf("Unknown", "Ember Fox")), fox.copy(id = "line-32", needs = emptyList()), fox.copy(id = "line-33", steps = listOf(Step("Unknown", "x"))),
        ))
        for (only in listOf(false, true)) a.ask("hints", "hints", "book" to text(more), "codes" to codes, "same" to same.map { (k, v) -> k to v }, "checkedOnly" to only) {
            LineHints.of(more, { codes[it] }, { same[it] ?: it }, only).map { listOf(it.needs, it.cards, it.sure) }
        }
        a.ask("hints plainly", "hints", "book" to text(more), "codes" to codes, "same" to emptyList<Any>(), "checkedOnly" to false) { LineHints.of(more, { codes[it] }).map { listOf(it.needs, it.cards, it.sure) } }
    }
}

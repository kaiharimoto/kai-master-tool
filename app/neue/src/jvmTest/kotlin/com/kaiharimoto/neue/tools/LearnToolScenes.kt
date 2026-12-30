package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.course.Chapter
import com.kaiharimoto.mastertool.core.ai.course.Course
import com.kaiharimoto.mastertool.core.ai.course.CourseCodec
import com.kaiharimoto.mastertool.core.ai.course.ReplayLibrary
import com.kaiharimoto.mastertool.core.ai.course.ReplayRef
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.playbook.Step
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.effects.CardScript
import com.kaiharimoto.mastertool.core.duel.effects.FxCheck
import com.kaiharimoto.mastertool.core.duel.effects.FxCodec
import com.kaiharimoto.mastertool.core.duel.effects.FxReview
import com.kaiharimoto.mastertool.core.duel.effects.FxReviews
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.tools.DeckToolScenes.BEGAN
import com.kaiharimoto.neue.tools.DeckToolScenes.DAY
import com.kaiharimoto.neue.tools.DeckToolScenes.badly
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat
import com.kaiharimoto.neue.tools.DeckToolScenes.codes
import com.kaiharimoto.neue.tools.DeckToolScenes.id

/** What the tools over what Ai learned of a deck are asked: its playbook, its courses and the replays kept. */
object LearnToolScenes {
    private val lanterns = Kept("deck-lanterns", "Lanterns", Deck(codes(1, 1, 1, 2, 2, 3, 6, 6, 7, 14, 14, 14), codes(8, 9), codes(7, 7, 4)), null, BEGAN)
    private val decks = listOf(
        lanterns,
        Kept("deck-field", "Embers of the field", Deck(codes(4, 4, 4, 1, 2, 7, 7, 7, 13, 5), codes(9), emptyList()), null, BEGAN + DAY),
        Kept("deck-twin", "Twin", Deck(codes(4), emptyList(), emptyList()), null, BEGAN + 2 * DAY), Kept("deck-twin-2", "twin", Deck(codes(4), emptyList(), emptyList()), null, BEGAN + 3 * DAY),
    )
    private val every = arrayOf("playbook_search", "playbook_read", "playbook_write", "playbook_check", "playbook_gaps", "course_search", "course_open", "replay_library")

    private fun book(deck: String, vararg entries: Play, next: Int = 20) = "ai/playbooks/$deck.json" to PlaybookCodec.write(Playbook(deck, entries.toList(), next))
    private val from = listOf(Source("course:harbour ch. 1", "said twice"))
    private val summon = Play(
        "line-1", Play.Kind.LINE, "Warden alone", needs = listOf("Lantern Warden", "Snare of Echoes"), steps = listOf(Step("Lantern Warden", "Normal Summon", "A Warden on the field"), Step("Snare of Echoes", "Set")),
        endBoard = "Lantern Warden and a Set Snare of Echoes", sources = from, updatedAt = BEGAN,
    )
    private val known = arrayOf(
        summon,
        Play("line-2", Play.Kind.LINE, "Keeper and Ash", needs = listOf("Lantern Keeper", "Ash of Lanterns"), steps = listOf(Step("Lantern Keeper", "Normal Summon"), Step("Ash of Lanterns", "Special Summon from the hand")), endBoard = "Lantern Keeper and Ash of Lanterns on the field", going = Play.Going.SECOND, through = listOf("Tidecaller Nix"), weakTo = listOf("Snare of Echoes"), sources = from, confidence = Play.Confidence.VERIFIED, updatedAt = BEGAN + 1),
        Play("line-3", Play.Kind.LINE, "Nothing written", needs = listOf("Quiet Harbour"), steps = listOf(Step("Quiet Harbour", "activate")), endBoard = "Quiet Harbour on the field", updatedAt = BEGAN + 2),
        Play("decision-4", Play.Kind.DECISION, "Hold the Nix", "Wait for the search.", listOf("Tidecaller Nix"), situation = "They Normal Summon a Warden.", choice = "Wait.", why = "The search matters more.", against = "Embers of the field", going = Play.Going.SECOND, sources = from + Source("duel:3"), confidence = Play.Confidence.SHOWN, updatedAt = BEGAN + 3),
        Play("card-5", Play.Kind.CARD, "Lantern Warden", "It searches as it is summoned.", listOf("Lantern Warden"), sources = from, updatedAt = BEGAN + 4),
        Play("matchup-6", Play.Kind.MATCHUP, "Against Embers", "Side the snares.", listOf("Snare of Echoes", "The Lamp Nobody Printed"), against = "Embers of the field", againstId = "deck-field", confidence = Play.Confidence.INFERRED, sources = from, updatedAt = BEGAN + 5),
        Play("principle-7", Play.Kind.PRINCIPLE, "Never both", "Never play both Harbours in one turn.", sources = from, updatedAt = BEGAN + 6),
        Play("ruling-8", Play.Kind.RULING, "A Set snare", "It may not be used in the turn it was Set.", listOf("Snare of Echoes"), sources = from, updatedAt = BEGAN + 7),
        Play("line-9", Play.Kind.LINE, "Checked once", needs = listOf("Lantern Keeper"), steps = listOf(Step("Lantern Keeper", "Normal Summon")), endBoard = "Lantern Keeper on the field", confidence = Play.Confidence.VERIFIED, sources = from, updatedAt = BEGAN + 8)
            .let { it.copy(check = Check(Check.ENGINE, BEGAN, seed = 0, note = "Followed.", entry = LinePrint.of(it), deck = "another print", first = true)) },
    )

    /** A DuelingBook replay as its page is sent one. */
    private fun sent(first: String, second: String, card: String) = """{"action":"Duel","version":"2","format":"ar","player1":{"username":"$first"},"player2":{"username":"$second"},"plays":[
        {"play":"Pick first","username":"$first","seconds":2,"log":{"public_log":"$first chose to go first"}},
        {"play":"Duel message","username":"$first","message":"Good luck","seconds":3},
        {"play":"Normal Summon","username":"$first","seconds":5,"card":{"name":"$card"},"log":{"public_log":"Normal Summoned \"$card\" in Attack Position to M-3"}},
        {"play":"End turn","username":"$first","seconds":8},{"play":"Enter DP","username":"$second","seconds":9,"log":{"public_log":"Entered Draw Phase"}},
        {"play":"Admit defeat","username":"$second","seconds":20}]}"""

    private fun replay(id: Int) = "https://www.duelingbook.com/replay?id=$id"
    private val harbour = Course(
        "harbour", "https://guides.example/harbour", "The Harbour Course", "Rowan", deckId = "deck-lanterns", deckName = "Lanterns", listed = true, createdAt = BEGAN, updatedAt = BEGAN + 9,
        chapters = listOf(
            Chapter(1, "Opening hands", "https://guides.example/harbour/1", state = Chapter.State.NOTED), Chapter(2, "Going second, and what a very long chapter title does when it is shown beside a found line", "https://guides.example/harbour/2", state = Chapter.State.READ),
            Chapter(3, "Not read", "https://guides.example/harbour/3"),
        ),
        replays = listOf(
            ReplayRef(1, replay(1_000_001), 1, Chapter.State.NOTED, players = "Rowan vs Sam", games = 1), ReplayRef(2, replay(1_000_002), 2, Chapter.State.READ, players = "Rowan vs Kit", games = 2),
            ReplayRef(3, replay(1_000_003), 2, Chapter.State.READ, players = "Rowan vs Held", games = 1, exam = true), ReplayRef(4, replay(1_000_004), 2, Chapter.State.FAILED), ReplayRef(5, replay(1_000_005) + "&game=2", 2, Chapter.State.READ, players = "Rowan vs Elsewhere", games = 1),
        ),
    )
    private val second = Course(
        "tide", "https://guides.example/tide", "", "", deckId = "deck-lanterns", listed = true, createdAt = BEGAN, updatedAt = BEGAN + 3,
        chapters = listOf(Chapter(1, "Tides", "https://guides.example/tide/1", state = Chapter.State.READ)),
        replays = listOf(ReplayRef(1, replay(1_000_005), 1, Chapter.State.READ, players = "Tide vs Elsewhere", games = 1, exam = true), ReplayRef(2, replay(1_000_002), 1, Chapter.State.READ, players = "The same duel", games = 2)),
    )
    private val unread = Course("early", "https://guides.example/early", "Early", deckId = "deck-field", deckName = "Embers", createdAt = BEGAN, updatedAt = BEGAN + 30)

    private fun course(c: Course) = "ai/courses/${c.id}/course.json" to CourseCodec.write(c)
    private val pages = mapOf(
        course(harbour), course(unread),
        "ai/courses/harbour/pages/1.md" to "# Opening hands\n\nKeep the Lantern Warden with any second Lantern.\n\nNever keep two Harbours.\n\n## A quiet hand\n\nSet the snare and pass.",
        "ai/courses/harbour/notes/1.md" to "- [1.1] Keep Warden with a second Lantern.\n- [1.2] One Harbour a turn.",
        "ai/courses/harbour/replays/1.md" to "# Replay 1\nRowan: Normal Summoned Lantern Warden", "ai/courses/harbour/replay-notes/1.md" to "- Warden first, every time.",
        "ai/courses/harbour/replays/1.json" to sent("Rowan", "Sam", "Lantern Warden"), "ai/courses/harbour/replays/2.json" to sent("Rowan", "Kit", "Lantern Keeper"),
        "ai/courses/harbour/replays/3.md" to "# Replay 3\nHeld Warden", "ai/courses/harbour/replays/3.json" to sent("Rowan", "Held", "Lantern Warden"), "ai/courses/harbour/replays/5.md" to "# Replay 5\nElsewhere Warden",
    )
    /** A page past what one call reads. */
    private val long = pages + ("ai/courses/harbour/pages/2.md" to "# Going second\n\n" + (1..230).joinToString("\n\n") { "Paragraph $it: hold the Nix until the search, and then the snare." })
    private val two = pages + course(second) + ("ai/courses/tide/pages/1.md" to "# Tides\n\nThe Warden waits for the tide.") + ("ai/courses/tide/replays/1.md" to "# Replay\nThe exam's Warden") + ("ai/courses/torn/course.json" to "{")
    private val shelf = pages + mapOf(
        "ai/" + ReplayLibrary.index() to ReplayLibrary.writeIndex(listOf(
            ReplayLibrary.Added("1000006", replay(1_000_006), "Ann vs Bo", 1, BEGAN + 1, "From a friend"), ReplayLibrary.Added("1000007", replay(1_000_007), addedAt = BEGAN + 2),
            ReplayLibrary.Added("1000011", replay(1_000_011), "Would vs Be held", 1, BEGAN + 3), ReplayLibrary.Added("1000003", replay(1_000_003), "Held twice", 1, BEGAN + 4),
        )),
        "ai/" + ReplayLibrary.raw("1000006") to sent("Ann", "Bo", "Tidecaller Nix"), "ai/" + ReplayLibrary.text("1000007") to "Kept in words alone.", "ai/" + ReplayLibrary.raw("1000011") to sent("Would", "Be", "Lantern Warden"),
    )

    private val odd = Scene("words that are none", decks, "deck-lanterns", session = chat(), calls = misshapen(*every))
    private val nothing = Scene(
        "no deck in view", decks, session = chat(),
        calls = every.flatMap { badly(it) } + listOf(call("playbook_search", "deck_id" to " "), call("playbook_gaps", "deck_id" to "deck-field"), call("playbook_gaps", "deck_id" to "deck-gone"), call("course_search", "query" to "x", "deck_id" to "deck-field")),
    )
    private val empty = Scene(
        "a deck nothing is known of", decks, "deck-lanterns", session = chat(),
        calls = every.flatMap { badly(it) } + listOf(
            call("playbook_search", "query" to "Warden"), call("playbook_read", "ids" to listOf("line-1")), call("playbook_gaps"), call("playbook_check", "ids" to listOf("line-1")), call("course_search", "query" to "Warden"), call("course_open", "ref" to "contents"),
            call("playbook_search", by = By.Agent("scout", "swarm-1")), call("replay_library", by = By.Agent("scout", "swarm-1")), call("playbook_search", "deck_id" to "deck-field", by = By.Study("deck-lanterns")),
        ),
    )
    private val searching = Scene(
        "a playbook searched", decks, "deck-lanterns", session = chat(), files = mapOf(book("deck-lanterns", *known), book("deck-field", summon)),
        calls = badly("playbook_search", "query" to 4) + badly("playbook_read", "ids" to 4) + listOf(
            call("playbook_search", "query" to "warden"), call("playbook_search", "query" to "zzzz"), call("playbook_search", "kind" to "line"), call("playbook_search", "kind" to "poem"), call("playbook_search", "cards" to listOf("Snare of Echoes")), call("playbook_search", "source" to "duel:"),
            call("playbook_search", "limit" to 2), call("playbook_search", "limit" to 2, "from" to 2), call("playbook_search", "from" to 90), call("playbook_search", "from" to -3, "limit" to 0), call("playbook_search", "deck_id" to "deck-field"),
            call("playbook_read", "ids" to listOf("line-2", "LINE-9", "line-90")), call("playbook_read", "ids" to listOf("decision-4")), call("playbook_read", "ids" to "card-5"), call("playbook_read", "ids" to (1..25).map { "line-$it" }), call("playbook_gaps"), call("playbook_gaps", "deck_id" to "deck-field"),
        ),
    )
    private val torn = Scene("a playbook that cannot be read", decks, "deck-lanterns", session = chat(), files = mapOf("ai/playbooks/deck-lanterns.json" to "{"), calls = listOf(
        call("playbook_search"), call("playbook_read", "ids" to listOf("line-1")), call("playbook_write", "op" to "remove", "id" to "line-1"), call("playbook_check", "ids" to listOf("line-1")), call("playbook_gaps"),
    ))

    private fun entry(vararg pairs: Pair<String, Any?>) = input(*pairs)
    private val good = entry(
        "kind" to "line", "title" to "Warden to Keeper", "body" to "Search and stay.", "cards" to listOf("lantern warden"), "needs" to listOf("Warden"), "steps" to listOf(entry("card" to "Lantern Warden", "action" to "Normal Summon", "result" to "Search"), "Lantern Keeper: activate → a second body", "just words", 4, listOf("no")),
        "end_board" to "Lantern Keeper on the field", "through" to listOf("Tidecaller Nix"), "weak_to" to listOf("Snare of Echoes"), "going" to "second", "sources" to listOf(entry("ref" to "course:harbour ch. 1", "note" to "twice"), "duel:1", listOf("no")), "confidence" to "verified",
    )
    private fun add(vararg entries: Any?) = call("playbook_write", "op" to "add", "entries" to entries.toList())
    private fun update(id: String, vararg pairs: Pair<String, Any?>) = call("playbook_write", "op" to "update", "id" to id, "entry" to entry(*pairs))
    private val writing = Scene(
        "a playbook written", decks, "deck-lanterns", session = chat(said = "The Keeper line works about 40% of the time."), files = mapOf(book("deck-lanterns", *known)),
        calls = badly("playbook_write", "op" to 4) + listOf(
            call("playbook_write", "op" to "add"), call("playbook_write", "op" to "add", "entries" to "words"), call("playbook_write", "op" to "add", "entries" to emptyList<Any>()), add("words", 4), add(entry("kind" to "line")), add(entry("kind" to "poem", "title" to "x")),
            add(good), add(good), add(entry("kind" to "card", "title" to "Tidecaller Nix", "body" to "Hold it for the search; it is best kept back.", "cards" to listOf("Tidecaller Nix"), "source" to "duel:2")),
            call("playbook_write", "op" to "add", "entry" to entry("kind" to "principle", "title" to "Count first", "body" to "Count their hand before the last snare is spent.", "source" to "person")),
            add(entry("kind" to "matchup", "title" to "Embers", "body" to "Side in the snares and go second.", "against" to "embers of the field", "source" to "duel:4"), entry("kind" to "matchup", "title" to "Twins", "body" to "Two decks are called this one name.", "against" to "Twin", "source" to "duel:5")),
            // A matchup's siding, and what an opponent is known by (B1391, B1393).
            add(entry("kind" to "matchup", "title" to "Sided", "body" to "Slow them.\nGoing first, out: 1 Ash of Lanterns\nGoing first, in: 1 Snare of Echoes", "against" to "embers of the field", "source" to "duel:4")),
            add(entry("kind" to "matchup", "title" to "Sided wrongly", "body" to "Going second, out: 4 Ash of Lanterns\nGoing second, in: 1 Star Pike", "against" to "embers of the field", "source" to "duel:4")),
            add(entry("kind" to "matchup", "title" to "Sided in words", "body" to "Side out Ash of Lanterns, it is slow here.", "against" to "embers of the field", "source" to "duel:4")),
            add(entry("kind" to "matchup", "title" to "Known by nobody", "body" to "They open slow.", "against" to "embers of the field", "source" to "general knowledge"), entry("kind" to "principle", "title" to "Not alone", "body" to "Nothing of a call refused is kept.", "source" to "duel:4")),
            update("matchup-6", "body" to "Side out Ash of Lanterns."), update("matchup-6", "sources" to listOf("duel:9")),
            add(entry("kind" to "decision", "title" to "Snare early", "situation" to "They hold two cards.", "choice" to "Use the snare.", "why" to "It wins 73% of games.", "source" to "duel:6")),
            add(entry("kind" to "decision", "title" to "Keeper line", "situation" to "Keeper is in hand.", "choice" to "Play it.", "why" to "It works about 40% of the time.", "source" to "person")),
            add(entry("kind" to "card", "title" to "The Lamp Nobody Printed", "body" to "Nobody has this card at all.", "cards" to listOf("The Lamp Nobody Printed", "Lantern"), "source" to "duel:7"), entry("kind" to "line", "title" to "Too thin")),
            call("playbook_write", "op" to "update"), call("playbook_write", "op" to "update", "id" to "line-1"), update("line-90", "title" to "x"), update("line-1"), update("line-1", "title" to "Warden alone, again", "going" to "first", "weakTo" to listOf("Tidecaller Nix"), "endBoard" to "Lantern Warden on the field"),
            update("line-2", "body" to "It holds 88% of the time."), update("LINE-9", "steps" to listOf(entry("card" to "Lantern Keeper", "action" to "Set"), entry("card" to "Snare of Echoes", "action" to "Set"))), update("matchup-6", "against" to ""), update("card-5", "sources" to emptyList<Any>()), update("card-5", "kind" to "ruling"),
            call("playbook_write", "op" to "merge"), call("playbook_write", "op" to "merge", "keep" to "line-1"), call("playbook_write", "op" to "merge", "keep" to "line-1", "fold" to listOf("line-3", "line-90")), call("playbook_write", "op" to "merge", "keep" to "line-1", "fold" to listOf("line-3")), call("playbook_write", "op" to "merge", "keep" to "line-1", "fold" to listOf("line-1")),
            call("playbook_write", "op" to "remove"), call("playbook_write", "op" to "remove", "id" to "line-90"), call("playbook_write", "op" to "remove", "id" to "ruling-8"), call("playbook_write", "op" to "burn", "id" to "line-1"),
            call("playbook_write", "op" to "add", "deck_id" to "deck-field", "entries" to listOf(good)), call("playbook_write", "op" to "add", "deck_id" to "deck-gone", "entries" to listOf(good)), call("playbook_gaps"),
        ),
    )
    private val matchup = Scene(
        "a run against a deck", decks, "deck-lanterns", session = chat(AiSession.MODE_TUNE, deck = "deck-lanterns").copy(againstId = "deck-field"),
        calls = listOf(
            add(entry("kind" to "matchup", "title" to "Embers", "body" to "Side in the snares and go second.", "cards" to listOf("Nix", "Ward"), "against" to "embers", "source" to "duel:4")),
            add(entry("kind" to "matchup", "title" to "Another", "body" to "This one is about no kept deck.", "against" to "Somebody else", "source" to "duel:4")),
        ),
    )

    /** A card whose own effect is said to be nothing more: enough to be summoned. */
    private fun plain(n: Int, name: String) = "effects/${id(n).value}.json" to FxCodec.encode(CardScript(id(n).value, name = name))
    private val written = mapOf(plain(1, "Lantern Warden"), plain(2, "Lantern Keeper"), plain(14, "Ash of Lanterns"), plain(7, "Snare of Echoes"))

    /** Every warning on these scripts accepted by the person. */
    private val accepted = written.entries.associate { (path, text) ->
        val script = checkNotNull(FxCodec.decode(text))
        val found = FxCheck.full(script, DeckToolScenes.cards.first { it.id.value == script.card })
        path.replace(".json", ".review.json") to FxReviews.encode(FxReview(card = script.card, accepted = found.findings.map { FxReview.Accepted(it.key, "Made up.", BEGAN) }))
    }
    private val checking = Scene(
        "lines followed", decks, "deck-lanterns", session = chat(), files = mapOf(book("deck-lanterns", *known), book("deck-gone", summon)) + written,
        calls = badly("playbook_check", "ids" to 4) + listOf(
            call("playbook_check", "ids" to listOf("line-1")), call("playbook_check", "ids" to listOf("line-1", " LINE-1 ", "line-2")), call("playbook_check", "ids" to listOf("line-3")), call("playbook_check", "ids" to listOf("card-5", "line-90")), call("playbook_check", "ids" to listOf("line-9")),
            call("playbook_check", "ids" to (1..6).map { "line-$it" }), call("playbook_check", "ids" to listOf("line-1"), "deck_id" to "deck-gone"), call("playbook_read", "ids" to listOf("line-1", "line-2")), call("playbook_gaps"),
            update("line-1", "steps" to listOf(entry("card" to "Lantern Warden", "action" to "Set"), entry("card" to "Snare of Echoes", "action" to "Set"))), call("playbook_read", "ids" to listOf("line-1")),
        ),
    )
    private val proven = Scene(
        "lines proven", decks, "deck-lanterns", session = chat(), files = mapOf(book("deck-lanterns", *known), book("deck-field", summon)) + written + accepted,
        calls = listOf(
            call("playbook_check", "ids" to listOf("line-1", "line-2", "line-3")), call("playbook_read", "ids" to listOf("line-1")), call("playbook_check", "ids" to listOf("line-1", "line-9")), call("playbook_search", "query" to "Warden alone"), call("playbook_gaps"),
            update("line-1", "through" to listOf("Tidecaller Nix")), call("playbook_read", "ids" to listOf("line-1")), update("line-1", "endBoard" to "Star Pike on the field"), call("playbook_read", "ids" to listOf("line-1")), call("playbook_check", "ids" to listOf("line-1")),
            call("playbook_check", "ids" to listOf("line-1"), "deck_id" to "deck-field"), call("playbook_read", "ids" to listOf("line-1"), "deck_id" to "deck-field"),
        ),
    )
    private val unwritten = Scene("lines with no effects written", decks, "deck-lanterns", session = chat(), files = mapOf(book("deck-lanterns", *known)), calls = listOf(call("playbook_check", "ids" to listOf("line-1", "line-2"))))

    private val studied = Scene(
        "a course read", decks, "deck-lanterns", session = chat(), files = long,
        calls = badly("course_search", "query" to 4) + badly("course_open", "ref" to 4) + listOf(
            call("course_search", "query" to "Warden"), call("course_search", "query" to "warden", "limit" to 1), call("course_search", "query" to "Nix snare", "limit" to 3), call("course_search", "query" to "zzzz"), call("course_search", "query" to " "), call("course_search", "query" to "Held Elsewhere"), call("course_search", "query" to "Warden", "limit" to -1),
            call("course_open", "ref" to "contents"), call("course_open", "ref" to "ch. 1"), call("course_open", "ref" to "Ch. 1 Notes"), call("course_open", "ref" to "ch. 2"), call("course_open", "ref" to "ch. 2", "from" to 12_000), call("course_open", "ref" to "ch. 2", "from" to 999_999), call("course_open", "ref" to "ch. 2 notes"), call("course_open", "ref" to "ch. 3"),
            call("course_open", "ref" to "ch. 9"), call("course_open", "ref" to "the start"), call("course_open", "ref" to "replay 1"), call("course_open", "ref" to "replay 1 notes"), call("course_open", "ref" to "replay 2"), call("course_open", "ref" to "replay 3"), call("course_open", "ref" to "replay 3 notes"), call("course_open", "ref" to "replay 9"),
            call("course_open", "ref" to "harbour: ch. 1"), call("course_open", "ref" to "ch. 1", "course" to "nowhere"), call("course_open", "ref" to "ch. 99999999999"), call("course_search", "query" to "Warden", "deck_id" to "deck-field"), call("course_open", "ref" to "contents", "deck_id" to "deck-field"),
        ),
    )
    private val both = Scene(
        "two courses of one deck", decks, "deck-lanterns", session = chat(), files = two,
        calls = listOf(
            call("course_search", "query" to "Warden"), call("course_search", "query" to "Elsewhere"), call("course_search", "query" to "zzzz"), call("course_open", "ref" to "tide: ch. 1"), call("course_open", "ref" to "ch. 1", "course" to "tide"), call("course_open", "ref" to "contents", "course" to "tide"), call("course_open", "ref" to "harbour: replay 5"), call("course_open", "ref" to "tide: replay 1"),
            call("replay_library"), call("playbook_search", "deck_id" to "deck-field"),
        ),
    )
    private val replays = Scene(
        "the replays kept", decks, "deck-lanterns", session = chat(), files = shelf,
        calls = badly("replay_library", "query" to 4) + listOf(
            call("replay_library", "query" to "nix"), call("replay_library", "query" to "friend"), call("replay_library", "query" to "Rowan"), call("replay_library", "query" to "zzzz"), call("replay_library", "query" to "Held"), call("replay_library", "open" to " "), call("replay_library", "open" to "1000001"), call("replay_library", "open" to "[1000001]", "what" to "notes"),
            call("replay_library", "open" to "1000002"), call("replay_library", "open" to "1000002", "what" to "notes"), call("replay_library", "open" to "1000003"), call("replay_library", "open" to "1000004"), call("replay_library", "open" to "1000006"), call("replay_library", "open" to "1000006", "what" to "notes"), call("replay_library", "open" to "1000007"), call("replay_library", "open" to "1000007", "from" to 5), call("replay_library", "open" to "1000011"),
        ),
    )
    private val seats = DuelHeader("duel-1", 7L, listOf(lanterns, decks[1]).map { SeatSetup(it.name, it.deck.main.map { c -> c.value }, it.deck.extra.map { c -> c.value }, it.id, it.name) }, first = 1, created = BEGAN)
    private val table = Scene(
        "at the table, the deck Ai plays", decks, "deck-lanterns", session = chat(AiSession.MODE_DUEL), files = mapOf("duel/current.json" to DuelCodec.encode(DuelGame.start(seats, BEGAN).record()), book("deck-field", *known), book("deck-lanterns", summon)),
        calls = listOf(call("playbook_search", "limit" to 1), call("playbook_read", "ids" to listOf("card-5")), call("playbook_gaps")),
    )

    val scenes = listOf(odd, nothing, empty, searching, torn, writing, matchup, checking, proven, unwritten, studied, both, replays, table)
}

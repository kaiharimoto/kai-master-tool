package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.CardWords
import com.kaiharimoto.mastertool.core.ai.DeckLearning
import com.kaiharimoto.mastertool.core.ai.Resolved
import com.kaiharimoto.mastertool.core.ai.WorkNotice
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.search.CardIndex
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.1b, `ai-words`: cards as a player writes them (`CardWords`: a line's count and words, the card it means, a decklist
 * in text), what Ai's notification says on a phone (`WorkNotice`), and a deck's files of what Ai learned
 * (`DeckLearning`). Every card, name, line, id and path is made up.
 */
internal object ParityAiWords {
    fun lanes(): List<ParityLane> = listOf(words())

    private fun strs(xs: Iterable<String>): JsonArray = buildJsonArray { xs.forEach { add(JsonPrimitive(it)) } }
    private fun opt(s: String?): JsonElement = s?.let { JsonPrimitive(it) } ?: JsonNull
    private fun ids(xs: List<CardId>): JsonArray = buildJsonArray { xs.forEach { add(JsonPrimitive(it.value)) } }

    private fun card(id: Int, name: String, type: String, frame: String, alts: List<Int> = emptyList()) =
        Card(id = CardId(id), name = name, type = type, frameType = frame, alternateIds = alts.map(::CardId))

    private val pool = listOf(
        card(1001, "Made-up Alpha", "Effect Monster", "effect"),
        card(1002, "Made-up Alpha Prime", "Effect Monster", "effect"),
        card(1003, "7 Made-up Fish", "Normal Monster", "normal"),
        card(1004, "Made-up Beta", "Spell Card", "spell"),
        card(1005, "Made-up Fusion Gamma", "Fusion Monster", "fusion"),
        card(1006, "Made-up Link Delta", "Link Monster", "link"),
        card(1007, "Made-up: Epsilon!", "Trap Card", "trap"),
        card(1008, "Card x2", "Spell Card", "spell"),
        card(1009, "Zeta of the Made-up", "Effect Monster", "effect"),
        card(1010, "Made-up Eta", "XYZ Monster", "xyz", listOf(2010)),
        card(12345678, "Made-up Theta", "Effect Monster", "effect"),
        card(1012, "\u03a9mega Made-up", "Effect Monster", "effect"),
        card(1013, "Made-up Iota", "Synchro Monster", "synchro"),
        card(1014, "Upward Kappa", "Effect Monster", "effect_pendulum"),
        card(1015, "Lambda Upkeep", "Spell Card", "spell"),
    )

    private fun poolJson(cards: List<Card>): JsonArray = buildJsonArray {
        cards.forEach { c ->
            add(buildJsonArray {
                add(JsonPrimitive(c.id.value)); add(JsonPrimitive(c.name)); add(JsonPrimitive(c.type)); add(JsonPrimitive(c.frameType))
                add(buildJsonArray { c.alternateIds.forEach { add(JsonPrimitive(it.value)) } })
            })
        }
    }

    private val raws = listOf(
        "Made-up Alpha", "made-up alpha", "MADE-UP: ALPHA", "  Made-up Alpha  ", "3 Made-up Beta", "3x Made-up Beta", "3X Made-up Beta",
        "3 x Made-up Beta", "3\u00d7 Made-up Beta", "Made-up Beta x3", "Made-up Beta X 2", "Made-up Beta \u00d72", "Made-up Beta x 12",
        "2\u00d7Made-up Beta", "7 Made-up Fish", "3 7 Made-up Fish", "Card x2", "2 Card x2", "Card x2 x3", "12345678", "1001", "2010",
        "[[Made-up Beta]]", "\"Made-up Beta\"", "2 [[Made-up Alpha]]", "Made-up Beta x2]]", "- 1 Made-up Beta", "\u2022 Made-up Beta",
        "-\u2022 2 Made-up Beta", "\u2022-Made-up Beta", "Alph", "Prime", "Made-up", "Zeta", "Nothing like it", "Epsilon", "up",
        "100 Made-up Beta", "0 Made-up Beta", "99 Made-up Beta", "", "   ", "-", "\u2022", "[[]]", "[[ ]]", "\"\"", "\"",
        "Made-up Beta\u3000x3", "\u0661 Made-up Beta", "\u0661\u0662", "\u03a9mega Made-up", "\u03c9mega made-up", "Made-up Theta x",
        "x3 Made-up Beta", "3\tMade-up Beta", "Made-up Beta\tx3", "3 Made-up Beta\nx", "+1001", "-1001", "01001", "1001 ", "\u00a0Made-up Beta",
        "Kappa", "Upkeep", "upward", "Made-up Fish", "7", "3 7", "Made up", "ade", "\u0661\u0660\u0660\u0661", "3 \u0661\u0660\u0660\u0661",
    )

    private fun resolvedJson(r: Resolved): JsonElement = when (r) {
        is Resolved.Found -> buildJsonObject {
            put("found", r.card.id.value); put("count", r.count); put("guessed", r.guessed); put("explicit", r.explicit)
        }
        is Resolved.Unknown -> buildJsonObject { put("unknown", r.text); put("suggestions", strs(r.suggestions)) }
    }

    private val lists = listOf(
        "Main Deck (40)\n3 Made-up Alpha\n2 Made-up Beta\nExtra:\n1 Made-up Fusion Gamma\nSide Deck\n3 Made-up Epsilon\n",
        "3 Made-up Alpha\n1 Made-up Link Delta\nMade-up Iota x2\nNothing at all\nAlph\n",
        "#created by nobody\n#main\n12345678\n1001\n#extra\n1010\n!side\n1004\n",
        "Monsters:\n3 Made-up Alpha\nSpells\n2 Card x2\n// a comment\nTraps (3)\n9 Made-up Beta\n0 Made-up Beta\nmonster::\n2 Made-up Alpha\n",
        "MAIN::\r\n3 Made-up Alpha\r\nextra deck (15):\r\n2 Made-up Eta\r\nside (0)\r\n\r\n   \r\nmade up nonsense words\n",
        "",
        "main\nMade-up\nZzz qqq\nPrime\nup\nade\n",
        "Side\n3 Made-up Fusion Gamma\nMain\n3 Made-up Fusion Gamma\n(40)\n3 Made-up Beta\nmainly\nsideboard: 1 Made-up Beta\n",
        "3 Made-up Alpha\n-\n\u2022\n- \n2 Made-up Beta\n\u2014\n",
        "Extra Pond x2\nSide Deck: 2 Made-up Beta\nMade-up Iota\nSideways Heron\n!side\nMainsail\n#EXTRA\nMade-up Alpha\nMain: Made-up Beta x2\nextra deck for later\nSide 15 cards: x3\n1 Made-up Beta\nSide\ud835\udd18\nExtra (3) monsters x2:\nMade-up Beta\nMain Made-up Beta\nSide Deck\nSide Deck x2",
        "## Extra Deck\nExtra Pond\n**Side Deck** (15)\nMade-up Beta\n__Main__\nMade-up Beta\n== Side ==\nMade-up Iota\n**Extra:** 2 Made-up Beta\n# a comment\n* Side Deck: **\n#side\nMade-up Alpha\n====\n**Made-up Beta**",
        "spells (10)\n2 Made-up Beta\ntraps:\n\u2022 Upward Kappa\nMain (\u0664\u0660)\n1 Made-up Iota\n",
    )

    private val deckIds = listOf(
        "deck-1", "", "a.b", "Deck One!", "x/y", "\u00fcn\u00ef", "\ud835\udd18", "  ", "d".repeat(100), "deck_2-b", "exams", "-",
    )

    private val examFiles = listOf(
        "deck-1.sitting.json", "deck-1.course-a.sitting.json", "deck-1.course-a.control.sitting.json", "deck-10.sitting.json",
        "exams/deck-1.sitting.json", "other/deck-1.sitting.json", "deck-1.json", "deck-1sitting.json", "a_b.sitting.json",
        "Deck_One_.sitting.json", "_.sitting.json", ".sitting.json", "x_y.c.sitting.json", "\u00fcn\u00ef.sitting.json",
        "__.sitting.json", "a/b/deck_2-b.x.sitting.json", "deck-1.x/y.sitting.json", "exams/deck-1.x/y.sitting.json",
    )

    private fun words(): ParityLane {
        val cases = mutableListOf<ParityCase>()
        cases += ParityCase("split", buildJsonObject { put("op", "split"); put("raws", strs(raws)) }, buildJsonArray {
            raws.forEach { r -> val w = CardWords.split(r); add(buildJsonArray { add(JsonPrimitive(w.count)); add(JsonPrimitive(w.text)); add(JsonPrimitive(w.explicit)) }) }
        })
        listOf("pool" to pool, "small pool" to pool.take(4), "empty pool" to emptyList()).forEach { (name, cards) ->
            val index = CardIndex.build(cards)
            cases += ParityCase("resolve \u00b7 $name", buildJsonObject { put("op", "resolve"); put("pool", poolJson(cards)); put("raws", strs(raws)) }, buildJsonArray {
                raws.forEach { add(resolvedJson(CardWords.resolve(it, index))) }
            })
        }
        val index = CardIndex.build(pool)
        val named = pool + listOf(card(1016, "Extra Pond", "Effect Monster", "effect"), card(1017, "Sideways Heron", "Effect Monster", "effect"), card(1018, "Mainsail", "Spell Card", "spell"), card(1019, "Side Deck", "Trap Card", "trap"))
        lists.forEachIndexed { i, text ->
            val held = if ("Pond" in text) named else pool
            val (deck, problems) = CardWords.deckList(text, if (held === named) CardIndex.build(named) else index)
            cases += ParityCase("deck list $i", buildJsonObject { put("op", "deckList"); put("pool", poolJson(held)); put("text", text) }, buildJsonObject {
                put("main", ids(deck.main)); put("extra", ids(deck.extra)); put("side", ids(deck.side)); put("problems", strs(problems))
            })
        }
        val doings = listOf(null, "", "  ", "Reading the deck", "\u3000padded\u3000", "w".repeat(200), "\u00e9".repeat(130))
        val firsts = listOf(null, "", " \n ", "The answer is here.", "  padded first line  ", "f".repeat(170))
        val problems = listOf(null, "", "  The connection dropped.  ", "p".repeat(170))
        cases += ParityCase("work notice", buildJsonObject { put("op", "notice") }, buildJsonObject {
            put("working", buildJsonArray {
                listOf("Helper", "", "A {b}").forEach { n -> doings.forEach { d -> val (t, w) = WorkNotice.working(n, d); add(strs(listOf(t, w))) } }
            })
            put("answered", buildJsonArray {
                firsts.forEach { f -> problems.forEach { p -> val (t, w) = WorkNotice.answered("Helper", f, p); add(strs(listOf(t, w))) } }
            })
        })
        deckIds.forEach { id ->
            cases += ParityCase("deck learning \u00b7 ${deckIds.indexOf(id)}", buildJsonObject { put("op", "learning"); put("id", id); put("exams", strs(examFiles)) }, buildJsonObject {
                put("paths", strs(DeckLearning.paths(id, examFiles)))
                put("pathsAlone", strs(DeckLearning.paths(id)))
                put("folders", strs(DeckLearning.folders(id)))
                put("playbookWords", DeckLearning.playbookWords(id))
                put("outside", strs(DeckLearning.outside(id)))
                put("carried", buildJsonArray { DeckLearning.carried(id, "copy-of-$id").forEach { (a, b) -> add(strs(listOf(a, b))) } })
                put("sitting", buildJsonArray { examFiles.forEach { add(JsonPrimitive(DeckLearning.sitting(id, it))) } })
            })
        }
        cases += ParityCase("forgotten", buildJsonObject { put("op", "forgotten") }, strs(DeckLearning.FORGOTTEN))
        return ParityLane("ai-words", "com.kaiharimoto.mastertool.core.ai.CardWords, WorkNotice, DeckLearning", cases)
    }
}

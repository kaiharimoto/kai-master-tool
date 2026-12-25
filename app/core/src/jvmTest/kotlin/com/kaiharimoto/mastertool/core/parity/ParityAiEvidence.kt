package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.evidence.Numbers
import com.kaiharimoto.mastertool.core.ai.evidence.Proof
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.1b, `ai-evidence`: numbers carry their proof. `Numbers` (what a text claims, what a source states, whether a claim
 * was computed), `Evidence` (whether a guide entry may be written and what the ledger keeps of it, the sources a
 * conversation holds, and its words), and the ledger (`Ledger`: kai's stored `ai/evidence/<deck>.json`, its every shape
 * an older build wrote read, its prints of a deck, its marks). Every text, tool answer, deck and card is made up.
 */
internal object ParityAiEvidence {
    fun lanes(): List<ParityLane> = listOf(evidence())

    private fun strs(xs: Iterable<String>): JsonArray = buildJsonArray { xs.forEach { add(JsonPrimitive(it)) } }

    private fun doubles(xs: List<Double>): JsonArray = buildJsonArray { xs.forEach { add(ParityJson.double(it)) } }

    private fun claim(c: Numbers.Claimed): JsonObject = buildJsonObject {
        put("written", c.written); put("value", ParityJson.double(c.value)); put("decimals", c.decimals)
    }

    private fun proof(p: Proof): JsonObject = buildJsonObject {
        put("tool", p.tool); put("input", p.input); put("excerpt", p.excerpt); put("at", p.at); put("deck", p.deck)
        put("library", p.library); put("code", p.code)
    }

    private fun proven(p: Proven): JsonObject = buildJsonObject {
        put("entry", p.entry); put("proofs", buildJsonArray { p.proofs.forEach { add(proof(it)) } }); put("status", p.status.name)
        put("checkedAt", p.checkedAt); put("note", p.note)
    }

    private fun verdict(v: Evidence.Verdict): JsonObject = when (v) {
        Evidence.Verdict.Words -> buildJsonObject { put("words", true) }
        is Evidence.Verdict.Proved -> buildJsonObject { put("proved", proven(v.proven)) }
        is Evidence.Verdict.Refused -> buildJsonObject { put("refused", v.message) }
    }

    private fun src(tool: String, input: String, content: String) = Evidence.Source(tool, input, content)

    private fun srcJson(s: Evidence.Source): JsonObject = buildJsonObject { put("tool", s.tool); put("input", s.input); put("content", s.content) }

    /** Texts that claim numbers, and texts that only look as though they do. */
    private val texts = listOf(
        "", "words only", "Opens 74.2% of the time", "74 %", "74  %", "1234%", "a12%", ".5%", "x.5%", "12.5.3%", "100%", "0.5% and 7%",
        "1 in 4", "1 IN 4", "1 \u0131n 4", "3 out of 10", "3 OUT OF 10", "5 in 3 copies", "1 in 0", "1 in 40.", "1 in 4.5", "2 in 4x",
        "1in 4", "1 in\t4", "1.5 in 3", "0.42", "0.42%", "x0.42", "0.42x", "0.4.2", "chance 0.875 then 0.1", "12.5%-ish 0.3 and 1 in 8",
        "\u0661\u0662%", "\uff11 in 4", "50% (estimate)", "It is 33.3% per Joe", "7% \u2014 3 out of 4 \u2014 0.25",
        "50% (ESTIMATE)", "4 in 4", "Estimate: 3%",
        "96.4 percent", "96.4 per cent of hands", "96.4\u00a0%", "96.4\u202f\u200b%", "**96.4**%", "**96.4** percent", "`96`\uff05", "7 pct", "7 pcts", "96 percentile", "96 PerCent", "96 per-cent",
        "96 per century", "96         %", "5 percentage points", "5 percents", "74.2percent", "a5 percent", "_96_%", "9/10 hands", "9 / 10 opening hands", "3/3 copies", "10/9 games", "2/3 of it", "**9/10** hands", "12/23/2026 games", "1-in-4 chance", "**3** in **4**",
        "It is 3 in 4.", "13 out of 14.", "The chance is 0.742.", "0.42 %", "0.42 percent", "70\u201375 %", "0.9\u201311.4 percent", "70 to 75%", "70%\u201375%", "from 1 to 4", "3 in 4.5.", "0.7421x", "3  out  of  10",
    )

    private val sourcesText = listOf(
        "", "Starters>=1 first 71.2% \u2192 76.4%", "range 0.9\u201311.4 %", "range 10-20%", "1/4 and 3 / 10 and 5/3 and x1/4",
        "{\"p\": 0.42, \"rate\": 55, \"count\": 40, \"win_rate\": 0.6, \"Probability\": 0.1, \"cards_pct\": 12.5, \"x\": 0.3, \"main\": 40}",
        "{\"chance\": 150, \"expected\": -0.2, \"odds\": 1e-1, \"share\": 2E1}", "result 0.7418", "40 cards, 3 copies",
        "= 0.25", "It came out 3/10.", "about 33.8 percent", "at 0.31.", "printed 96.0%", "1 in 4 hands", "-3.5e2 and 7",
    )

    private fun turn(role: Role, vararg parts: Part, at: Long = 0) = ChatTurn(role, parts.toList(), at)

    private fun input(text: String): JsonObject = kotlinx.serialization.json.Json.parseToJsonElement(text) as JsonObject

    private val conversation: List<ChatTurn> = listOf(
        turn(Role.USER, Part.Text("I open it 70% of the time")),
        turn(Role.ASSISTANT, Part.ToolUse("c1", "hand_odds", input("{\"deck\":\"open\"}")), Part.ToolUse("c2", "mcp__neue__web_fetch", input("{\"url\":\"made-up\"}"))),
        turn(Role.USER, Part.ToolResult("c1", "hand_odds", "line one\nStarters 74.2%\nline three"), Part.ToolResult("c2", "mcp__neue__web_fetch", "their page says 61%"), Part.ToolResult("c9", "calculate", "0.5", isError = true)),
        turn(Role.ASSISTANT, Part.ToolUse("c3", "seminar_read", input("{\"id\":\"s1\"}")), Part.ToolUse("c4", "reader_guide", input("{\"action\":\"suggestions\"}"))),
        turn(Role.USER,
            Part.ToolResult("c3", "seminar_read", "seminar:s1@01:02 \u2014 [01:02] You: \"it opens 55%\"\n[01:05] Builder: added a card\n[01:07\u201301:09] You: \"twice\""),
            Part.ToolResult("c4", "reader_guide", "Suggestions\n  The person wrote: \u201cmake it 40%\u201d\n  The writer said: 30%")),
        turn(Role.ASSISTANT, Part.ToolUse("c5", "reader_guide", input("{\"action\":\"review_queue\"}")), Part.ToolUse("c6", "reader_guide", input("{\"for\":\"writing_style\"}")), Part.ToolUse("c7", "reader_guide", input("{\"action\":\"outline\"}"))),
        turn(Role.USER,
            Part.ToolResult("c5", "reader_guide", "queue 12%"), Part.ToolResult("c6", "reader_guide", "style 13%"),
            Part.ToolResult("c7", "reader_guide", "Private writing_style for this guide only. 14%\nchapter 15%\nquote: Private writing_style for this guide only. 17%"),
            Part.ToolResult("c8", "reader_guide", "  {\"review_queue\":true, 16%}")),
        turn(Role.ASSISTANT, Part.ToolUse("d1", "prep_state", input("{}")), Part.ToolUse("d2", "mcp__neue__prep_state", input("{}")), Part.ToolUse("d3", "prep_state", input("{}"))),
        turn(Role.USER,
            Part.ToolResult("d1", "prep_state", "Events:\n- A cup of 31% (id e)\n\nField: none\nNotes: we win 32%\nCountdown:\n33% said\n\nCountdown:\n- Event: soon\nAt the event: R1 WIN vs the 34%\nPredictions scored: 35%"),
            Part.ToolResult("d2", "mcp__neue__prep_state", "Notes: 36%\n\nCountdown:\nDrills: 37%"),
            Part.ToolResult("d3", "prep_state", "No events yet, 38%. Make one with set_event.")),
        turn(Role.ASSISTANT, Part.ToolUse("d4", "brain_check", input("{}"))),
        turn(Role.USER, Part.ToolResult("d4", "brain_check", "matchup-1: contradicted \u2014 claims 41 %, but won 2 of 10 (42 %\u201343 %)\nline-2: claims 9 %; x claims 100 % claims 5% claims 1234 %")),
        turn(Role.USER, Part.Text("   ")),
        turn(Role.ASSISTANT, Part.Text("an answer of 20%")),
        turn(Role.USER, Part.Text("and the last word 21%")),
    )

    private val deckA = Deck(main = listOf(CardId(3), CardId(1), CardId(3), CardId(100), CardId(99)), extra = listOf(CardId(7)), side = listOf(CardId(8)))
    private val deckB = Deck(main = listOf(CardId(1), CardId(3), CardId(99), CardId(3), CardId(100)), extra = listOf(CardId(7)), side = emptyList())

    private fun evidence(): ParityLane {
        val cases = ArrayList<ParityCase>()
        val figures = listOf("%", " percent", "1 in 3", "40", "0.5", ".5", "1,000", "-", "(estimate)", "(per Ann)", "~", "about ", " to ", "/", "out of ", "half", "twice", "\u2013", "\u00d7", "5", "odds ", " of ", "74.2%", ".", ",", "Turn 1", "3 copies")
        val shaken = ParityStir.texts("figures", texts + sourcesText, figures)
        for (t in texts + shaken) {
            cases += ParityCase("claimed \"$t\"", buildJsonObject { put("op", "claimed"); put("text", t) }, buildJsonArray { Numbers.claimed(t).forEach { add(claim(it)) } })
            cases += ParityCase("estimate \"$t\"", buildJsonObject { put("op", "estimate"); put("text", t) }, JsonPrimitive(Numbers.isEstimate(t)))
            cases += ParityCase("attributed \"$t\"", buildJsonObject { put("op", "attributed"); put("text", t) }, JsonPrimitive(Evidence.attributed(t)))
        }
        for (s in (sourcesText + texts + shaken).distinct()) {
            for (bare in listOf(false, true)) {
                cases += ParityCase("values $bare \"$s\"", buildJsonObject { put("op", "values"); put("text", s); put("bare", bare) }, doubles(Numbers.values(s, bare)))
            }
        }
        val asked = listOf(
            "74.2%" to listOf(0.742), "74.2%" to listOf(0.7418), "74%" to listOf(0.7449), "74%" to listOf(0.7451), "74%" to listOf(0.735),
            "1 in 4" to listOf(0.2504), "1 in 4" to listOf(0.2506), "0.42" to listOf(0.4249), "0.42" to listOf(0.42501), "7%" to emptyList(),
            "7.25%" to listOf(0.07254), "33.3%" to listOf(1.0 / 3),
        )
        for ((t, vs) in asked) {
            val c = Numbers.claimed(t).single()
            cases += ParityCase("found $t $vs", buildJsonObject { put("op", "found"); put("text", t); put("sources", doubles(vs)) }, JsonPrimitive(Numbers.found(c, vs)))
        }
        val unsourced = listOf(
            Triple("74.2% then 1 in 4 then 0.5", listOf("Starters 74.2%", "1 in 4 hands"), emptyList<String>()),
            Triple("74.2% then 1 in 4 then 0.5", emptyList(), listOf("= 0.5", "74.2")),
            Triple("no numbers", listOf("50%"), emptyList()),
            Triple("40% of 40 cards", listOf("40 cards"), emptyList()),
            Triple("40% of 40 cards", emptyList(), listOf("40 cards")),
        )
        for ((t, s, b) in unsourced) {
            cases += ParityCase("unsourced \"$t\" $s $b", buildJsonObject { put("op", "unsourced"); put("text", t); put("sources", strs(s)); put("bare", strs(b)) },
                buildJsonArray { Numbers.unsourced(t, s, b).forEach { add(claim(it)) } })
        }
        val lineTexts = listOf(
            "It gets there 40% of the time", "goes off 1 in 3", "It GOES OFF", "makes the end board 60%", "makes its board 60%",
            "made that board in 0.3", "reaches the board 50%", "reached its end board 50%", "forgets there 40%", "get there40%",
            "it got  there 10%", "going\noff 5%", "Make The Board 9%", "makes a board 9%", "\u00e9gets there 9%", "x_gets there 9%",
        )
        for (t in lineTexts + ParityStir.texts("line claims", lineTexts, figures + listOf("gets there", "goes off", "makes the board", "reaches the end board", "its", "the"))) cases += ParityCase("lineClaims \"$t\"", buildJsonObject { put("op", "lineClaims"); put("text", t) }, JsonPrimitive(Evidence.lineClaims(t)))
        val attributions = listOf(
            "(per Joe, chapter 3)", "(PER Joe)", "(per)", "(per\tJoe)", "(per Joe", "(quoting Ann) 5%", "(quoted a page)", "(source: video)",
            "(SOURCE: video)", "(\u017Fource: video)", "(source:video)", "(from the course)", "according to Ann", "ACCORDING  TO Ann",
            "\u00e9according to x", "xaccording to", "according tox", "once per turn", "(\u0131n per)", "(qu\u0130ting x)", "(quot\u0130ng x)",
        )
        for (t in attributions + ParityStir.texts("attributions", attributions, listOf("(per ", "(", "quoting ", "source:", "according to ", ")", "from the course", "per ", "quoted "))) cases += ParityCase("attribution \"$t\"", buildJsonObject { put("op", "attributed"); put("text", t) }, JsonPrimitive(Evidence.attributed(t)))
        // Which sources play the deck out, by tool and input.
        val toolSources = listOf(
            src("goldfish", "", ""), src("world_tool", "{\"name\":\"goldfish\"}", ""), src("world_tool", "{\"name\" : \"goldfish\",\"x\":1}", ""),
            src("world_tool", "{\"name\":\"openings\"}", ""), src("mapper_map", "", ""), src("line_reach", "", ""), src("world_run", "", ""),
            src("web_fetch", "", ""), src("memory_read", "", ""), src("the guide", "", ""), src("hand_odds", "", ""),
            src("world_read", "", ""), src("brain_read", "", ""), src("get_web", "", ""), src("the person", "", ""), src("consult", "", ""), src("a_new_tool", "", ""), src("reader_guide", "", ""),
            src("reader_guide", "{\"action\" : \"facts\"}", ""), src("reader_guide", "{\"action\":\"read_chapter\",\"id\":\"\\\"action\\\":\\\"facts\\\"\"}", ""),
        )
        for (s in toolSources) cases += ParityCase("kinds ${s.tool} ${s.input}", buildJsonObject { put("op", "kinds"); put("source", srcJson(s)) }, buildJsonObject {
            put("goldfish", Evidence.goldfish(s)); put("simulated", Evidence.simulated(s)); put("quoted", Evidence.quoted(s)); put("reread", Evidence.reread(s)); put("scripted", Evidence.scripted(s)); put("computed", Evidence.computed(s))
        })
        val deck = listOf(
            src("hand_odds", "{}", "74.2%"), src("calculate", "{}", "0.5"), src("world_run", "{}", "96.0%"), src("world_read", "{}", "97%"), src("brain_read", "{}", "98%"), src("consult", "{}", "99%"),
            src("code_run", "{}", "code odds@1 #1a2b3c4d5e6f\nanswer 30%"), src("code_run", "{}", "31%"), src("the person", "", "80%"), src("reader_guide", "{\"action\":\"facts\"}", "12%"), src("reader_guide", "{\"action\":\"outline\"}", "13%"),
        )
        val notes = listOf("Opens 41%", "Opens 42% (estimate)", "Opens 43% (per Ann)", "words")
        for (admitted in listOf(true, false)) cases += ParityCase("the book's sources, code $admitted", buildJsonObject { put("op", "forBook"); put("sources", buildJsonArray { deck.forEach { add(srcJson(it)) } }); put("notes", strs(notes)); put("admitted", admitted) },
            Evidence.forBook(deck, notes) { admitted }.let { b -> JsonArray(listOf(strs(b.sources), strs(b.calculated), strs(b.heard))) })
        val contents = listOf(
            "code odds@1 #1a2b3c4d5e6f", "x\ncode odds@12 #1a2b3c4d5e6f\ny", "code odds@1 #1a2b3c4d5e6f7", "code 9odds@1 #1a2b3c4d5e6f", "code odds@1 #1A2B3C4D5E6F",
            "code o_d2@3 #000000000000\r\nnext", "  code odds@1 #1a2b3c4d5e6f", "library 1a2b3c4d5e6f in use", "xlibrary 1a2b3c4d5e6f", "library 1a2b3c4d5e6fa",
            "the library abcdef012345.", "",
        )
        for (c in contents) cases += ParityCase("code and library \"$c\"", buildJsonObject { put("op", "codeOf"); put("text", c) }, buildJsonObject {
            put("code", Evidence.codeOf(c)); put("library", Evidence.libraryOf(c))
        })
        cases += ParityCase("codeLine", buildJsonObject { put("op", "codeLine") }, strs(listOf(Evidence.codeLine("odds", 2, "1a2b3c4d5e6f7a8b"), Evidence.codeLine("x", 0, "abc"))))
        val spokenTexts = listOf(
            "seminar:s1@01:02 \u2014 [01:02] You: \"it opens\"\n[01:05] Builder: added\n[1:02:03\u20131:02:09] You: \"twice\"\r\n[01:02] You said\n x [01:02] You: \"no\"",
            "", "[01:02] You: \"a\"", "[1] You: \"a\"", "[01:02\u201301] You: \"a\"", "seminar:x@1 \u2014 seminar:y@2 \u2014 [01:02] You: \"a\"",
        )
        for (t in spokenTexts) cases += ParityCase("spoken \"$t\"", buildJsonObject { put("op", "spoken"); put("text", t) }, JsonPrimitive(Evidence.spoken(t)))
        val proofs = listOf(
            Proof("hand_odds", "{\"deck\":\"open\"}"), Proof("calculate", "ab"), Proof("calculate", "x".repeat(81)), Proof("calculate", "x".repeat(80)),
            Proof("code_run", "{}", code = "odds@1#1a2b3c4d5e6f"),
        )
        cases += ParityCase("proofWords", buildJsonObject { put("op", "proofWords") }, strs(proofs.map { Evidence.proofWords(it) }))
        val ledger = listOf(
            Proven("a 50%", listOf(Proof("code_run", "{}", code = "odds@1#1a2b3c4d5e6f")), Proven.Status.CHECKED),
            Proven("b 50%", listOf(Proof("code_run", "{}", code = "odds@2#000000000000")), Proven.Status.CHECKED),
            Proven("c 50%", listOf(Proof("hand_odds", "{}")), Proven.Status.CHECKED),
            Proven("d 50%", listOf(Proof("code_run", "{}", code = "odds@2#000000000000")), Proven.Status.QUOTED, note = "kept"),
        )
        cases += ParityCase("codeOff and unmounted", buildJsonObject { put("op", "codeOff") }, buildJsonObject {
            put("off", buildJsonArray { Evidence.codeOff(ledger).forEach { add(proven(it)) } })
            put("unmounted", buildJsonArray { Evidence.unmounted(ledger, setOf("odds@1#1a2b3c4d5e6f")).forEach { add(proven(it)) } })
        })
        cases += ParityCase("lists", buildJsonObject { put("op", "lists") }, buildJsonObject {
            put("deckTools", strs(Evidence.DECK_TOOLS)); put("opinions", strs(Evidence.OPINIONS)); put("mapperTools", strs(Evidence.MAPPER_TOOLS))
            put("quotedTools", strs(Evidence.QUOTED_TOOLS)); put("scriptTools", strs(Evidence.SCRIPT_TOOLS)); put("rereadTools", strs(Evidence.REREAD_TOOLS)); put("proofs", strs(Evidence.PROOFS))
            put("rerunnable", strs(Evidence.RERUNNABLE)); put("bareTools", strs(Numbers.BARE_TOOLS))
            put("words", strs(listOf(Evidence.PERSON, Evidence.CONSULT, Evidence.LINE_REACH, Evidence.PER_SCRIPT, Evidence.CARRIED, Evidence.GOLDFISH, Evidence.CODE_RUN, Ledger.LIBRARY_MOVED)))
        })
        // The sources a made-up conversation holds, newest first.
        cases += ParityCase("sources", buildJsonObject { put("op", "sources"); put("turns", ParityAiSession.turnsText(conversation)) },
            buildJsonArray { Evidence.sources(conversation).forEach { add(srcJson(it)) } })
        val names = listOf("A cup, about 62% ours", "62% ours", "Round 2", "3 in 4 of them", "", "62%", "\u0661\u0662 0.25", "3 in 5, 62%")
        val said = listOf("A cup, about 62% ours: Round 2, 62%; 62% ours", "3 in 4 of them and \u0661\u0662 0.25", "", "nothing of 61%", "3 in 5, 62% of us")
        cases += ParityCase("names that state a rate", buildJsonObject { put("op", "unproved"); put("texts", strs(said)); put("names", strs(names)) }, strs(said.map { Evidence.unproved(it, names) }))
        judgeCases(cases)
        ledgerCases(cases)
        return ParityLane("ai-evidence", "com.kaiharimoto.mastertool.core.ai.evidence.Evidence, Numbers, Ledger", cases)
    }

    private fun judgeCases(cases: MutableList<ParityCase>) {
        val odds = src("hand_odds", "{\"deck\":\"open\"}", "head\nStarters >= 1: 74.2%\nBricks: 12.0%\ntail")
        val calc = src("calculate", "{\"expression\":\"1/3\"}", "0.3333")
        val web = src("web_fetch", "{\"url\":\"made-up\"}", "Their page: 61% and 1 in 5")
        val memory = src("memory_read", "{}", "- It opens 74.2% (checked)\n- Bricks 9%")
        val guide = src("the guide", "", "- Bricks 9%")
        val gold = src("world_tool", "{\"name\":\"goldfish\"}", "library 1a2b3c4d5e6f\nreached 45.0% of hands")
        val mapper = src("mapper_map", "{}", "boards 33%")
        val script = src("world_run", "{}", "printed 96.0%\n0.5")
        val consult = src("consult", "{}", "I think 74.2%")
        val agent = src("agent_send", "{}", "74.2%")
        val code = src("code_run", "{}", "code odds@1 #1a2b3c4d5e6f\nanswer 30%")
        val codeBare = src("code_run", "{}", "answer 31%")
        val person = src("the person", "", "I think it is 80%")
        val file = src("world_read", "{\"path\":\"a.md\"}", "opens 96.4%")
        val chapter = src("reader_guide", "{\"action\":\"read_chapter\"}", "It wins 57% (estimate)")
        val facts = src("reader_guide", "{\"action\":\"facts\"}", "First hands: 58%")
        val records = listOf(
            Proven("- Bricks 9%", listOf(Proof("hand_odds", "{\"old\":1}", at = 5)), Proven.Status.STALE),
            Proven("- Bricks 9% again", listOf(Proof("calculate", "{\"old\":2}", at = 6)), Proven.Status.CHECKED),
            Proven("- Opens 74.2%", listOf(Proof("hand_odds", "{\"old\":3}")), Proven.Status.CONTRADICTED),
            Proven("- Words 9%", emptyList(), Proven.Status.CHECKED),
            Proven("- Quoted 9%", listOf(Proof("web_fetch", "{}")), Proven.Status.QUOTED),
        )
        val all = listOf(odds, calc, web, memory, guide, gold, mapper, script, consult, agent, code, codeBare, person, file, chapter, facts)
        val entries = listOf(
            "Opens 74.2% of the time", "Opens 74% of the time", "Bricks 12% and opens 74.2%", "One in three: 33.3%", "Their page says 61%",
            "Their page says 61% (per their page)", "Their page says 1 in 5 (estimate)", "It is 80%", "No numbers here", "Bricks 9%",
            "Bricks 9% (per the old guide)", "It gets there 45% of the time", "It gets there 33% of the time", "It gets there 74.2% of the time",
            "It gets there 50% (estimate)", "It goes off 96%", "Printed 96.0%", "Printed 96.0% (per a World script)", "Code says 30%",
            "Code says 31%", "Advisor 74.2%? no", "Unknown 1% and 74.2%", "Opens 74.2% and 61% (per them)", "0.5 is half",
            "Opens 74.2% \u2014 my estimate", "Bricks 9% and 12%", "Opens 74.2% and their 61%", "Opens 74.2%, 61% and 96.0%",
            "Opens 96.4%", "Opens 96.4 percent", "Opens 96.4% (per its notes)", "Wins 57%", "Wins 57% (estimate)", "First hands 58%", "First hands 58 per cent, or 57%",
        )
        val pools = listOf("all" to all, "ours" to listOf(odds, calc, person), "outside" to listOf(web, memory, guide, script, consult, agent, code, codeBare, file, chapter), "none" to emptyList())
        for ((poolName, pool) in pools) {
            for ((admitName, admit) in listOf("none" to { _: Evidence.Source -> false }, "all" to { _: Evidence.Source -> true })) {
                if (poolName != "all" && admitName == "all") continue
                for (carriedName in listOf("none", "records")) {
                    if (poolName == "none" && carriedName == "records") continue
                    val carried = if (carriedName == "records") records else emptyList()
                    for (e in entries) {
                        cases += ParityCase("judge $poolName $admitName $carriedName \"$e\"",
                            buildJsonObject {
                                put("op", "judge"); put("entry", e); put("pool", poolName); put("admitted", admitName); put("carried", carriedName)
                            },
                            verdict(Evidence.judge(e, pool, "print-1", 1000L, carried, admit)))
                    }
                }
            }
        }
        cases += ParityCase("judge inputs", buildJsonObject { put("op", "judgeInputs") }, buildJsonObject {
            put("all", buildJsonArray { all.forEach { add(srcJson(it)) } })
            put("records", buildJsonArray { records.forEach { add(proven(it)) } })
        })
    }

    private fun ledgerCases(cases: MutableList<ParityCase>) {
        // Every shape an older build wrote: before the library, the code and the quoted status, an unknown status, lenient text.
        val stored = listOf(
            "[]", "", "   ", "not json", "{}", "[{\"entry\":\"a 50%\"}]",
            "[{\"entry\":\"a 50%\",\"proofs\":[{\"tool\":\"hand_odds\",\"input\":\"{}\",\"excerpt\":\"x\",\"at\":5,\"deck\":\"d1\"}],\"status\":\"CHECKED\",\"checkedAt\":5,\"note\":\"\"}]",
            "[{\"entry\":\"b\",\"proofs\":[{\"tool\":\"t\",\"input\":\"i\",\"library\":\"lib\",\"code\":\"c@1#0\"}],\"status\":\"QUOTED\"}]",
            "[{\"entry\":\"c\",\"status\":\"FUTURE_STATUS\",\"extra\":1}]",
            "[{\"entry\":\"d\",\"status\":null,\"proofs\":null}]",
            "[{entry:e,status:STALE,proofs:[{tool:t,input:i}]}]",
            "[{\"entry\":\"f\",\"checkedAt\":\"12\"}]",
            "[{\"proofs\":[]}]",
            "[{\"entry\":\"g\",\"proofs\":[{\"tool\":\"t\"}]}]",
            "[{\"entry\":\"h\"},{\"entry\":\"h\",\"status\":\"ESTIMATE\"}]",
        )
        for (t in stored + ParityStir.documents("ledgers", stored)) {
            val read = Ledger.read(t)
            cases += ParityCase("ledger read \"$t\"", buildJsonObject { put("op", "ledgerRead"); put("text", t) }, buildJsonObject {
                put("read", buildJsonArray { read.forEach { add(proven(it)) } })
                put("written", Ledger.write(read))
                put("reads", Ledger.readOrNull(t) != null)
            })
        }
        cases += ParityCase("ledger read null", buildJsonObject { put("op", "ledgerRead"); put("text", JsonNull) }, buildJsonObject {
            put("read", buildJsonArray { }); put("written", Ledger.write(Ledger.read(null))); put("reads", Ledger.readOrNull(null) != null)
        })
        val ids = listOf("deck-1", "a b/c", "\u00e9t\u00e9_1", "\ud83c\udccfx", "x".repeat(90), "", "\u0661-\u00b2")
        cases += ParityCase("paths", buildJsonObject { put("op", "paths"); put("ids", strs(ids)) }, buildJsonObject {
            put("paths", strs(ids.map { Ledger.path(it) })); put("safe", strs(ids.map { AiMemory.safeId(it) }))
        })
        val cards = mapOf(CardId(99) to Card(id = CardId(9), name = "Made-up", type = "Effect Monster", frameType = "effect"), CardId(7) to Card(id = CardId(70), name = "Made-up extra", type = "Fusion Monster", frameType = "fusion"))
        val decks = listOf("a" to deckA, "b" to deckB, "empty" to Deck())
        cases += ParityCase("prints", buildJsonObject { put("op", "prints") }, buildJsonObject {
            decks.forEach { (n, d) ->
                put(n, buildJsonObject {
                    put("plain", Ledger.fingerprint(d)); put("cards", Ledger.fingerprint(d) { cards[it] }); put("v1", Ledger.fingerprintV1(d))
                    put("prints", strs(Ledger.prints(d) { cards[it] }))
                })
            }
        })
        val list = listOf(
            Proven("one 50%", listOf(Proof("hand_odds", "{}", deck = "print-1"), Proof("calculate", "x")), Proven.Status.CHECKED),
            Proven("two 50%", listOf(Proof("world_tool", "{}", deck = "print-2", library = "lib-1")), Proven.Status.CHECKED, note = "old"),
            Proven("three 50%", listOf(Proof("world_tool", "{}", deck = "print-1", library = "lib-2")), Proven.Status.CHECKED),
            Proven("four", emptyList(), Proven.Status.ESTIMATE),
            Proven("five 50%", listOf(Proof("hand_odds", "{}", deck = "print-old")), Proven.Status.QUOTED),
            Proven("six 50%", listOf(Proof("hand_odds", "{}", deck = "print-v1")), Proven.Status.CHECKED),
            Proven("seven 50%", listOf(Proof("world_run", "{}"), Proof("world_run", "{}")), Proven.Status.CHECKED),
            Proven("eight 50%", listOf(Proof("world_run", "{}"), Proof("hand_odds", "{}"), Proof("calculate", "{}"), Proof("hand_odds", "{}")), Proven.Status.CHECKED),
            Proven("nine 50%", listOf(Proof("code_run", "{}", code = "a@1#x"), Proof("code_run", "{}", code = "b@2"), Proof("hand_odds", "{}")), Proven.Status.CHECKED),
            Proven("ten 50%", emptyList(), Proven.Status.CHECKED),
            Proven("eleven", listOf(Proof("world_run", "{}")), Proven.Status.QUOTED),
            Proven("twelve", emptyList(), Proven.Status.QUOTED),
            Proven("thirteen", emptyList(), Proven.Status.CONTRADICTED, note = "  "),
            Proven("fourteen", emptyList(), Proven.Status.CONTRADICTED, note = "now 40%"),
            Proven("fifteen", emptyList(), Proven.Status.STALE, note = Ledger.LIBRARY_MOVED),
            Proven("sixteen", emptyList(), Proven.Status.STALE),
            Proven("one 50%", emptyList(), Proven.Status.ESTIMATE),
        )
        cases += ParityCase("marks", buildJsonObject { put("op", "marks") }, buildJsonObject {
            put("marks", buildJsonArray { list.forEach { p -> add(Ledger.mark(p)?.let { JsonPrimitive(it) } ?: JsonNull) } })
            put("none", Ledger.mark(null)?.let { JsonPrimitive(it) } ?: JsonNull)
            put("annotate", strs(Ledger.annotate(listOf("one 50%", "four", "nothing", "seven 50%"), list)))
        })
        for ((name, now, library, also) in listOf(
            Quad("same deck", "print-1", null, emptySet()), Quad("moved deck", "print-3", null, emptySet()),
            Quad("library", "print-1", "lib-1", emptySet()), Quad("also v1", "print-2", "lib-1", setOf("print-v1", "print-1")),
            Quad("moved both", "print-9", "lib-9", emptySet()),
        )) {
            cases += ParityCase("staleAgainst $name", buildJsonObject { put("op", "stale"); put("now", now); put("library", library?.let { JsonPrimitive(it) } ?: JsonNull); put("also", strs(also)) },
                buildJsonArray { Ledger.staleAgainst(list, now, library, also).forEach { add(proven(it)) } })
        }
        cases += ParityCase("put and prune", buildJsonObject { put("op", "putPrune") }, buildJsonObject {
            put("put", buildJsonArray { Ledger.put(list, Proven("two 50%", emptyList(), Proven.Status.ESTIMATE), replaced = "four").forEach { add(proven(it)) } })
            put("putNew", buildJsonArray { Ledger.put(list.take(2), Proven("new", emptyList())).forEach { add(proven(it)) } })
            put("prune", buildJsonArray { Ledger.prune(list, listOf("one 50%", "four", "missing")).forEach { add(proven(it)) } })
        })
        cases += ParityCase("the ledger asked", buildJsonObject { put("op", "ledgerList") }, buildJsonArray { list.forEach { add(proven(it)) } })
    }

    private data class Quad(val a: String, val b: String, val c: String?, val d: Set<String>)
}

package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.ai.code.Admission
import com.kaiharimoto.mastertool.core.ai.code.CodeCodec
import com.kaiharimoto.mastertool.core.ai.code.CodeManifest
import com.kaiharimoto.mastertool.core.ai.code.CodePackage
import com.kaiharimoto.mastertool.core.ai.code.CodePaths
import com.kaiharimoto.mastertool.core.ai.code.CodeTools
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.evidence.Proof
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.BoardCond
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.EndBoard
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishCodec
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDoc
import com.kaiharimoto.mastertool.core.duel.mapper.BoardPreset
import com.kaiharimoto.mastertool.core.duel.mapper.MapperPaths
import com.kaiharimoto.mastertool.core.duel.mapper.MapperPresets
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.tools.DeckToolScenes.BEGAN
import com.kaiharimoto.neue.tools.DeckToolScenes.badly
import com.kaiharimoto.neue.tools.DeckToolScenes.call
import com.kaiharimoto.neue.tools.DeckToolScenes.chat
import com.kaiharimoto.neue.tools.DeckToolScenes.codes

/**
 * Ai's own code asked of (`AiCodeTools`): packages let in on this device and packages that are not, run, put where they belong,
 * and written from a world. No model is here to judge one, so what the gates let through the critic refuses, as it must.
 */
object CodeToolScenes {
    private const val DECK = "deck-lanterns"
    private val decks = listOf(
        Kept(DECK, "Lanterns", Deck(codes(1, 1, 1, 2), codes(8), codes(7)), null, BEGAN),
        Kept("deck-field", "Embers", Deck(codes(4), emptyList(), emptyList()), null, BEGAN),
    )

    private fun packed(name: String, kind: String, main: String, tests: String = "", version: Int = 1, example: String = "{}") =
        CodePackage(name, version, kind, "What $name does.", main, tests, example = example, at = BEGAN, model = "example-large")

    private val odds = """
        function choose(n, k) { if (k < 0 || k > n) return 0; var r = 1; for (var i = 1; i <= k; i++) { r = r * (n - k + i) / i; } return r; }
        function main(args, ygo) {
          if (args.wrong) throw new Error('No lantern was given.');
          var copies = args.copies || 3;
          var lines = args.lines ? new Array(args.lines + 1).join('a line,').split(',').slice(0, args.lines) : [];
          return { lines: lines.concat(['of ' + copies]), answer: 1 - choose(40 - copies, 5) / choose(40, 5) };
        }
    """.trimIndent()
    /** The same, answering no number for the arguments it gives as its example. */
    private val SHY = odds.replace("  var copies", "  if (args.shy) return { lines: ['Give copies.'], answer: null };\n  var copies")
    private val held = """
        ygo.test.case('agrees with the app', function () { ygo.test.near(main({}, ygo).answer, ygo.atLeast(40, 3, 5, 1), 1e-9); });
        ygo.test.case('a share', function () { var a = main({}, ygo).answer; ygo.test.eq(a > 0 && a < 1, true); });
        ygo.test.case('choose', function () { ygo.test.eq(choose(5, 2), ygo.comb(5, 2)); ygo.test.eq(choose(3, 5), 0); ygo.test.eq(choose(4, 0), 1); });
        ygo.test.case('lines', function () { ygo.test.eq(main({ lines: 2 }, ygo).lines.length, 3); ygo.test.eq(main({ copies: 4 }, ygo).lines[0], 'of 4'); });
    """.trimIndent()
    private const val SORTS = "function main(args, ygo) { var out = {}; for (var k in (args.hands || { 'Two Wardens': [] })) out[k] = k.length > 6 ? 'engine' : 'brick'; return { lines: [], answer: out }; }"
    private const val AIMS = """function main(args, ygo) {
  var t = { name: args.name || 'Two wardens' };
  if (!args.bare) t.goldfish = [{ t: 'controls', n: args.count === undefined ? 2 : args.count }];
  if (args.board) t.goldfish = args.board;
  if (args.mapper) t.mapper = args.mapper;
  return { lines: ['aimed'], answer: args.odd ? [1] : args.neither ? { name: 'x' } : t };
}"""
    private val KINDS = packed("reads", "instrument", """function main(args, ygo) {
  var deck = ygo.deck();
  return { lines: ['deck ' + deck.name, 'main ' + deck.main.length, 'card ' + ygo.card('Lantern Warden').name], answer: { files: (function () { try { return ygo.file('notes.txt'); } catch (e) { return 'none'; } })(), args: args } };
}""")

    // What nothing checked: it answers a number for other arguments than its own, and may print a line that reads as the app's.
    private const val CLAIMS = "function main(args, ygo) { return { lines: args.as ? ['code ' + args.as] : ['Give draws.'], answer: args.draws ? 0.394 : null }; }"
    private val here = listOf(packed("odds", "instrument", odds, held), packed("claims", "instrument", CLAIMS), packed("sorter", "classifier", SORTS), packed("aim", "target", AIMS), KINDS, packed("plain", "instrument", "function main(args, ygo) { return 4; }"))
    private val away = listOf(packed("late", "instrument", odds, held), packed("untested", "instrument", odds), packed("wrong", "instrument", odds, "ygo.test.case('is one', function () { ygo.test.eq(main({}, ygo).answer, 1); });"))
    private fun file(p: CodePackage) = "ai/${CodePaths.version(DECK, p.name, p.version)}" to CodeCodec.write(p)
    private val HELD = Admission.Gate("checked a second way", true, "its number is held to the app's own")
    private fun passed(critic: String, held: Boolean) = Admission(gates = listOfNotNull(HELD.takeIf { held }, Admission.Gate("decodes", true, "")), author = "example-large", critic = critic, at = BEGAN)
    /** Kept as it is after a first conversation, which writes it. */
    private val soul = "ai/SOUL.md" to "You are Ai. You like Fridays."
    private val library = (here + away).associate(::file) + mapOf(
        soul,
        "ai/${CodePaths.manifest(DECK)}" to CodeCodec.write(CodeManifest(inUse = (here + away).associate { it.name to 1 } + mapOf("missing" to 2, "torn" to 1))),
        "ai/${CodePaths.version(DECK, "torn", 1)}" to "{\"name\":",
        "ai/${CodeTools.admittedPath(DECK)}" to CodeTools.writeAdmitted(here.associate { CodeTools.hash(CodeCodec.write(it)) to passed(if (it.name == "odds") "example-large" else "another", held = it.name == "odds") }),
        "ai/${CodePaths.manifest("deck-field")}" to "{",
    )

    private fun ran(name: String, args: String? = null) = call("code_run", *listOfNotNull("name" to name, args?.let { "args" to it }).toTypedArray())
    private fun put(name: String, args: String? = null) = call("code_apply", *listOfNotNull("name" to name, args?.let { "args" to it }).toTypedArray())

    private val running = Scene(
        "a deck's packages run", decks, DECK, session = chat(), banlists = DeckToolScenes.banlists, files = library,
        calls = badly("code_run", "name" to 4) + listOf(
            ran("odds"), ran("odds", " "), ran("odds", "{\"copies\":2}"), ran("odds", "{\"lines\":70}"), ran("odds", "not JSON"), ran("odds", "{\"wrong\":true}"), ran("reads", "{\"a\":[1,2.5,\"x\"]}"), ran("plain"),
            ran("claims"), ran("claims", "{\"draws\":5}"), ran("claims", "{\"as\":\"odds@1 #0123456789ab\"}"), ran("claims", "{\"as\":\"of the road\"}"), ran("sorter"), ran("late"), ran("missing"), ran("torn"), ran("nobody"), ran("Odds"),
            call("code_run", "name" to "odds", "deck_id" to "deck-field"), call("code_run", "name" to "odds", "deck_id" to "deck-gone"), call("code_run", "name" to "odds", "deck_id" to "open"),
        ),
    )
    private val admitting = Scene(
        "a package that arrived is judged here", decks, DECK, session = chat(), banlists = DeckToolScenes.banlists, files = library,
        calls = badly("code_admit", "name" to 4) + listOf("odds", "sorter", "late", "untested", "wrong", "missing", "torn", "nobody").map { call("code_admit", "name" to it) } + call("code_list"),
    )

    private val ours = EndBoard("t1", "Mine (Ai's code aim@1)", DECK, listOf(BoardCond.Controls(n = 1)), EndBoard.PERSON, BEGAN)
    private val applying = Scene(
        "a package put where it belongs", decks, DECK, session = chat(), banlists = DeckToolScenes.banlists,
        files = library + mapOf(
            "effects/${GoldfishCodec.path(DECK)}" to GoldfishCodec.encode(GoldfishDoc(deck = DECK, targets = listOf(ours))),
            "effects/${MapperPaths.presets(DECK)}" to MapperPresets(presets = listOf(BoardPreset(id = "p1", name = "Mine (Ai's code aim@1)"))).encode(),
        ),
        calls = badly("code_apply", "name" to 4) + listOf(
            put("odds"), put("late"), put("sorter"), put("sorter", "{\"hands\":{\"Warden\":[1],\"Two Wardens\":[1,1],\"Keeper and Warden\":[2,1]}}"), put("sorter", "{\"hands\":{}}"),
            put("aim"), put("aim", "{\"count\":3}"), put("aim", "{\"name\":\"Mine\"}"), put("aim", "{\"count\":\"many\"}"), put("aim", "{\"board\":[]}"), put("aim", "{\"board\":4}"), put("aim", "{\"odd\":true}"), put("aim", "{\"neither\":true}"),
            put("aim", "{\"bare\":true,\"mapper\":{\"weights\":{\"interruptions\":2}}}"), put("aim", "{\"bare\":true,\"mapper\":{\"filters\":[{\"head\":\"interruptions\",\"min\":2}],\"uses\":[\"Lantern Warden\"]}}"), put("aim", "{\"bare\":true,\"mapper\":{\"weights\":{\"luck\":2},\"uses\":\"zzzz\"}}"), put("aim", "{\"bare\":true,\"name\":\"Mine\",\"mapper\":{\"weights\":{\"interruptions\":2}}}"),
            put("aim", "{\"name\":\"Both\",\"mapper\":{\"weights\":{\"interruptions\":1}}}"),
        ),
    )

    private val proposing = Scene(
        "packages written from a world", decks, DECK, session = chat(), banlists = DeckToolScenes.banlists,
        files = mapOf(
            soul,
            "ai/${Ledger.path(DECK)}" to Ledger.write(listOf(Proven("One in three.", listOf(Proof("code_run", "{}", "33%", BEGAN, deck = "x", code = "odds@1#0123456789ab"))))),
        ),
        calls = badly("code_propose", "name" to 4) + listOf(
            call("code_propose", "path" to "odds.js", "name" to "odds", "kind" to "instrument", "summary" to "The chance."),
            call("world_new", "title" to "A bench"),
            call("world_write", "path" to "odds.js", "text" to odds), call("world_write", "path" to "odds.test.js", "text" to held), call("world_write", "path" to "shy.js", "text" to SHY), call("world_write", "path" to "shy.test.js", "text" to held), call("world_write", "path" to "empty.js", "text" to " "),
            call("world_write", "path" to "bare.js", "text" to odds), call("world_write", "path" to "broken.js", "text" to "throw new Error('Broken as it is read.');"), call("world_write", "path" to "long.js", "text" to "// " + "x".repeat(12_000)),
            call("code_propose", "path" to "gone.js", "name" to "odds", "kind" to "instrument", "summary" to "x"),
            call("code_propose", "path" to "odds.js", "name" to "9 lives", "kind" to "instrument", "summary" to "x"), call("code_propose", "path" to "odds.js", "name" to "odds", "kind" to "wish", "summary" to "x"),
            call("code_propose", "path" to "odds.js", "name" to "odds", "kind" to "instrument", "summary" to " "), call("code_propose", "path" to "odds.js", "name" to "odds", "kind" to "instrument", "summary" to "x", "example" to "not JSON"),
            call("code_propose", "path" to "empty.js", "name" to "empty", "kind" to "instrument", "summary" to "x"), call("code_propose", "path" to "long.js", "name" to "long", "kind" to "instrument", "summary" to "x"),
            call("code_propose", "path" to "bare.js", "name" to "bare", "kind" to "instrument", "summary" to "x"), call("code_propose", "path" to "broken.js", "name" to "broken", "kind" to "instrument", "summary" to "x"),
            call("code_propose", "path" to "odds.js", "name" to "odds", "kind" to "instrument", "summary" to "The chance of a card.", "example" to "{\"copies\":2}"),
            call("code_propose", "path" to "odds.js", "name" to "odds", "kind" to "classifier", "summary" to "Not one."), call("code_propose", "path" to "shy.js", "name" to "shy", "kind" to "instrument", "summary" to "The chance, once asked.", "example" to "{\"shy\":true}"), call("code_list"), call("code_run", "name" to "odds"), call("code_run", "name" to "shy"),
        ),
    )
    private val nowhere = Scene(
        "code with no deck saved", decks, session = chat(), banlists = DeckToolScenes.banlists, files = library,
        calls = listOf(ran("odds"), put("aim"), call("code_admit", "name" to "odds"), call("code_propose", "path" to "a.js", "name" to "a", "kind" to "instrument", "summary" to "x"), call("code_run", "name" to "odds", "deck_id" to DECK)),
    )

    /** But for [applying]: the goldfish's targets and the Mapper's presets are not in the Rust app yet. */
    val scenes = listOf(running, admitting, proposing, nowhere)
}

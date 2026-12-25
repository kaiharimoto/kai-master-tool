package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.vision.NameMatch
import com.kaiharimoto.mastertool.core.ai.voice.Hints
import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.Attack
import com.kaiharimoto.mastertool.core.duel.BattleOutcome
import com.kaiharimoto.mastertool.core.duel.CardInst
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelBattle
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelEntry
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelRecord
import com.kaiharimoto.mastertool.core.duel.DuelRules
import com.kaiharimoto.mastertool.core.duel.DuelSight
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.DuelVerb
import com.kaiharimoto.mastertool.core.duel.Lock
import com.kaiharimoto.mastertool.core.duel.Outcome
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.effects.CardScript
import com.kaiharimoto.mastertool.core.duel.effects.Effect
import com.kaiharimoto.mastertool.core.duel.effects.FxCodec
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.FxTag
import com.kaiharimoto.mastertool.core.duel.effects.Kind
import com.kaiharimoto.mastertool.core.duel.effects.ScriptBook
import com.kaiharimoto.mastertool.core.duel.text.DuelAnswer
import com.kaiharimoto.mastertool.core.duel.text.DuelCommand
import com.kaiharimoto.mastertool.core.duel.text.DuelCommand.Parsed
import com.kaiharimoto.mastertool.core.duel.text.DuelComplete
import com.kaiharimoto.mastertool.core.duel.text.DuelCoverage
import com.kaiharimoto.mastertool.core.duel.text.DuelLetters
import com.kaiharimoto.mastertool.core.duel.text.DuelNotation
import com.kaiharimoto.mastertool.core.duel.text.DuelPreview
import com.kaiharimoto.mastertool.core.duel.text.DuelWords
import com.kaiharimoto.mastertool.core.duel.text.NameScore
import com.kaiharimoto.mastertool.core.duel.text.Phonetic
import com.kaiharimoto.mastertool.core.duel.text.PileWords
import com.kaiharimoto.mastertool.core.duel.text.PositionGlyphs
import com.kaiharimoto.mastertool.core.duel.text.ShortcutAnswers
import com.kaiharimoto.mastertool.core.duel.text.ShortcutAsk
import com.kaiharimoto.mastertool.core.duel.text.HandWords
import com.kaiharimoto.mastertool.core.duel.text.Spotlight
import com.kaiharimoto.mastertool.core.duel.voice.DuelSpeech
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R7.3a, the duel's words (docs/rust/REMAINING.md): what a person types or says at the table, and what the table says
 * back. Tables from `ParityTables`, lines from `ParityLines`; every card is made up. Kotlin's own words that name a real
 * card (its examples, some refusals) are held by their SHA-256 and length.
 *
 * Nothing hidden is ever named: the lanes `duel-command`, `duel-preview`, `duel-complete`, `duel-spotlight` and
 * `duel-speech` ask each line at a table laid to leak and at its twin, whose cards the seat cannot see are dealt
 * otherwise, from both seats. What the twin answers otherwise is written under `twin`; an empty one is the rule kept.
 */
internal object ParityDuelText {
    fun lanes(): List<ParityLane> = listOf(
        vocabulary(), notation(), names(), lookup(), command(), preview(), wordsLane(), complete(), spotlight(), speech(), typed(),
    )

    private val T = ParityTables
    private val L = ParityLines

    fun text(v: String?): JsonElement = v?.let { JsonPrimitive(it) } ?: JsonNull
    fun int(v: Int?): JsonElement = v?.let { JsonPrimitive(it) } ?: JsonNull
    fun bits(v: Float): JsonElement = JsonPrimitive(Integer.toHexString(v.toBits()))

    /** Kotlin's own words, by their digest and length: some name a real card. */
    private fun held(text: String): JsonElement = JsonPrimitive(ParityJson.sha256(text.encodeToByteArray()) + " " + text.length)

    /** A problem's words: Kotlin's examples in quotes name real cards, so a text that holds one is held by its digest. */
    private fun why(text: String?): JsonElement = when {
        text == null -> JsonNull
        REAL.any { it in text } -> held(text)
        else -> JsonPrimitive(text)
    }

    /** What marks Kotlin's own examples in its refusals, none of them in a made-up name. */
    private val REAL = listOf("ash to hand", "arias", "zeus")

    // ---- a parsed line --------------------------------------------------------------------------------------------

    fun answersJson(a: ShortcutAnswers): JsonElement = buildJsonObject {
        if (a.pick.isNotEmpty()) put("pick", T.words(a.pick))
        if (a.target.isNotEmpty()) put("target", T.words(a.target))
        if (a.zone.isNotEmpty()) put("zone", T.words(a.zone))
        if (a.option.isNotEmpty()) put("option", T.words(a.option))
        if (a.declare.isNotEmpty()) put("declare", T.words(a.declare))
        if (a.order.isNotEmpty()) put("order", T.ints(a.order))
        if (a.pos.isNotEmpty()) put("pos", T.words(a.pos))
    }

    fun askJson(a: ShortcutAsk): JsonElement = when (a) {
        is ShortcutAsk.Use -> buildJsonObject { put("use", a.uid); put("effect", text(a.effect)); put("answers", answersJson(a.answers)) }
        is ShortcutAsk.Resolve -> buildJsonObject { put("all", a.all); put("answers", answersJson(a.answers)) }
    }

    private fun movesJson(a: Parsed.Actions): JsonObject = buildJsonObject {
        put("do", T.actions(a.actions)); put("said", a.said)
        if (a.named.isNotEmpty()) put("named", T.ints(a.named))
        if (a.whole) put("whole", true)
    }

    private fun queryJson(q: Parsed.Query): JsonObject = buildJsonObject {
        put("asks", q.kind.name)
        if (q.theirs) put("theirs", true)
        if (q.arg.isNotEmpty()) put("arg", q.arg)
        q.uid?.let { put("uid", it) }
    }

    private fun parsedJson(p: Parsed): JsonElement = when (p) {
        is Parsed.Actions -> movesJson(p)
        is Parsed.Problem -> buildJsonObject {
            put("no", why(p.text))
            if (p.choices.isNotEmpty()) put("choices", T.words(p.choices))
            p.query?.let { put("query", it) }
        }
        is Parsed.Ruling -> buildJsonObject { put("ruling", p.text); put("card", text(p.card)); put("code", int(p.code)) }
        is Parsed.Many -> buildJsonObject { put("many", JsonArray(p.parts.map { movesJson(it) })); put("lines", T.words(p.lines)) }
        is Parsed.Shortcut -> buildJsonObject { put("shortcut", askJson(p.ask)); put("said", p.said) }
        is Parsed.Query -> queryJson(p)
        is Parsed.Ui -> buildJsonObject {
            put("ui", p.kind.name)
            if (p.arg.isNotEmpty()) put("arg", p.arg)
            p.cue?.let { put("cue", it.name) }
            p.uid?.let { put("uid", it) }
            p.seat?.let { put("seat", it) }
            p.pile?.let { put("pile", it.name) }
        }
    }

    // ---- a case: a table, a seat, and what is asked of it -----------------------------------------------------------

    fun placeJson(p: Place): JsonElement = JsonPrimitive(ParityDuel.placeWord(p))

    /** One thing asked at a table: [op] of every line in [lines], by [seat], with what else it is told in [more]. */
    internal class Ask(val op: String, val seat: Int, val lines: List<JsonElement>, val more: JsonObject = JsonObject(emptyMap()), val ask: (DuelState, JsonElement) -> JsonElement)

    /** [asks] at [t], and where [twin]s are laid, what each seat's twin answers otherwise. */
    fun atTable(name: String, t: ParityTables.Table, asks: List<Ask>, twin: Boolean = false, pool: Map<Int, DuelCardInfo> = T.pool): ParityCase {
        val expect = asks.map { a ->
            val answers = a.lines.map { line -> T.or { a.ask(t.state, line) } }
            buildJsonObject {
                put("answers", JsonArray(answers))
                if (twin) {
                    val other = t.twin(a.seat).state
                    put("twin", buildJsonObject {
                        a.lines.forEachIndexed { i, line ->
                            val said = T.or { a.ask(other, line) }
                            if (said != answers[i]) put(i.toString(), said)
                        }
                    })
                }
            }
        }
        return ParityCase(
            name,
            buildJsonObject {
                put("op", "table"); t.json(this); put("catalog", T.catalogJson(pool))
                put("asks", buildJsonArray {
                    asks.forEach { a ->
                        add(buildJsonObject {
                            put("op", a.op); put("seat", a.seat); put("lines", JsonArray(a.lines))
                            if (twin) put("twin", headerText(t.twin(a.seat).header))
                            a.more.forEach { (k, v) -> put(k, v) }
                        })
                    }
                })
            },
            JsonArray(expect),
        )
    }

    private fun headerText(h: DuelHeader) = DuelCodec.json.encodeToString(DuelHeader.serializer(), h)
    fun actionText(a: DuelAction) = DuelCodec.json.encodeToString(DuelAction.serializer(), a)

    /** A list whose answers repeat: each once, and which of them stands where. */
    fun packed(list: List<JsonElement>): JsonElement {
        val of = list.distinct()
        return buildJsonObject { put("of", JsonArray(of)); if (of.size > 1) put("is", T.ints(list.map { of.indexOf(it) })) }
    }

    private fun strings(lines: List<String>): List<JsonElement> = lines.map { JsonPrimitive(it) }

    private val JsonElement.string: String get() = (this as JsonPrimitive).content

    /** The lines typed at a table by one seat. */
    private class Typed(val t: ParityTables.Table, val seat: Int, val lines: List<String>)

    /** What a line that begins, ends or holds a card's own word is, and what guards it. */
    private val wordyLines = listOf("attack of marrows", "mill vesper", "link fennel", "random plum", "shortcut snare", "lock and marrow", "wool set", "fen that attacks twice", "effect vesper", "plain moth").flatMap { n -> listOf(n, "$n to gy", "set $n", "read $n", "?$n") } + listOf(
        "fen that attacks twice attacks dusk mage", "attack dusk mage with fen that attacks twice", "attack of marrows attacks dusk mage", "attack dusk mage with attack of marrows", "attack of marrows attacks fen that attacks twice", "wyrm attacks", "m1 attacks", "mill", "mill 2", "link plain moth", "link plain", "effect wool set", "random", "random plum to hand", "u shortcut snare", "shortcut shortcut snare e1",
        "plain", "plain to gy", "plain from hand to gy", "plain from gy", "plain from gy to hand", "?plain", "read plain", "target plain", "g plain", "send plain", "special plain", "woo", "woo to gy", "send woo", "summon woo", "wool", "aom", "aom to gy", "wool set to s2", "wool set set", "m2 set", "u plain", "u plain moth e1", "u woo", "u plain mo", "u wren on", "u wren on oars e1", "u wool e1", "u attack of", "lock", "lock and marrow until chain", "token plain", "tokens",
    )
    private val bareWords = listOf("draw", "draw 1", "look", "look 1", "peek 0", "top -1", "mill", "mill 1", "mill 0", "mill -2", "excavate 2", "random dk to gy", "deck", "shuffle", "search m1", "s h1 m3", "h1 to deck; draw")
    private val nextWords = listOf("next", "np", "end", "et", "end turn", "pass", "ep", "bp", "m1", "accept", "yes", "no", "decline")
    private val rollWords = listOf("roll", "dice", "die", "throw", "first", "second", "go first", "go second", "go 1", "go", "draw", "m1")
    /** Lines beside the lists of [ParityLines], each for a word no other line turns on. */
    private val turned = listOf(
        "counter m1 2x", "counter m1 +2x lap", "counter m1 2 3", "counter m1 +1 -1 lap", "counter +2 lap", "c 2 3", "counter e1 -1", "counter m1 -1", "counter m1 +2 counters", "counter m1 +2 lap counters", "counter m1 -2 lap counter", "point om1 with m1", "point m1 with", "negate l2", "negate l2x", "negate cl", "negate cl2x", "negate chain 1", "negate chain link 1", "negate link1", "negate link 1", "negate l2147483647", "negate cl99999999999", "negate link l99999999999", "negate 99999999999", "counter m1 +99999999999", "counter m1 -99999999999 lap", "counter 99999999999", "c m1 2147483648", "g #99999999999", "t #2147483648",
        "resolve all in shortcut", "resolve by shortcuts", "resolve them by shortcut", "resolve all by shortcut", "resolve in shortcut", "h", "oh", "ogy", "oex", "odk", "oban", "e", "fz", "ofz", "e1", "e2", "lock (turn)", "lock (until the end of the turn)", "lock until chain", "lock made-up (until chain) only", "look 0", "peek -1", "mill 0", "mill -1", "draw 0", "look 99", "top 3", "excavate 0",
        "token attack-position", "token atk-pos sheep", "token atkpos", "token defense-position", "token def-pos", "token theirs", "token opp", "token opponent sheep", "token opponents m2", "token opponent's", "token sheep into m4", "token into m4", "token to om4", "token in their m4", "token 3 to m4", "token 2 their", "token 6", "token 0 sheep", "token 5", "token atk 5", "token sheep def 200 atk 100 m5", "token attack 5", "token defense 7", "token atk def", "token to", "token into sheep", "token 1 2", "token e1", "token s2", "token fz", "token theirs m4 atk",
        "random oh to top", "random oh spin", "random h to deck bottom", "random h to bottom", "random h bottom deck", "random h top deck", "random h bottom gy", "random bottom oh", "random top oh", "random k oh", "random h into extra", "random h onto deck", "random oh face-down banish", "random bd oh", "random ban oh", "random h1 h2 h3 to gy", "random 2 h1 h2 h3", "random h to ed", "random x h", "random deck", "random dk to hand", "random gy to hand", "random their hand to top", "random hand deck", "random h h1", "random 2 3 oh", "random kb oh", "random spin oh", "discard 2 random", "random send oh", "random mill dk", "random down h to ban", "random h to ban top",
        "u wyrm", "u wyrm e1", "u wyrm of mage", "u dusk mage", "u dusk", "u m1 e2", "shortcut m1", "shortcut e1 e1", "g h1 gy", "g gy h1", "g h1 gy1", "g gy1 h1", "h gy1 h1", "h h1 gy1", "b h1 ban1", "bd h1 ban1", "x h1 ex1", "k h1 dk1", "kb h1 dk1", "ks h1 dk1", "g m1 gy1", "b gy1 ban1", "h h1 h2", "attack m1 x direct", "attack direct", "attack directly", "at direct", "at m1 direct", "attack om1 withal m1", "attack dusk mage direct", "attack with m1 direct", "attack with m1",
        "def h1", "def m1", "defense h1", "def wyrm", "def h1 m3", "atk m1", "wyrm into gy", "h1 into m3", "h1 onto m3", "h1 in m3 def", "wyrm onto field", "h1 on m3", "h1 in s2 as continuous", "wyrm to", "wyrm to as continuous", "target wyrm to mage", "g wyrm to mage", "wyrm in mage", "wyrm on mage", "attach wyrm on mage", "attach wyrm to mage", "attach h1 on m1", "attach h1 to m1", "attach h1 to gy1", "attach h1 to om1", "attach h1 to s4", "h1 to om1", "g h1 to mage", "attach h1 m4", "attach h1 h2 m4", "attach h1 h2 h1 m1", "back to square nine", "back to square nine to hand", "attach back to square nine to m1", "back to square nine to mage", "summon", "summon def", "set def", "def def", "banish facedown", "banish wyrm facedown", "banish wyrm fd", "summon to m3", "wyrm banish to m3", "wyrm set to s2", "wyrm hand to gy", "wyrm attack", "wyrm defense set",
        "do h1 to deck", "do m1 to deck", "do wyrm to bottom", "do h1 to gy", "do h1 to m3", "do h1 to hand", "h1 to shuffled deck", "h1 to deck shuffled", "h1 to deck and shuffle", "bloom to h1", "pot to h2", "wyrm to grave", "wyrm to graveyard", "wyrm to banish", "wyrm to banished", "wyrm to deck", "wyrm to bottom", "wyrm to extra", "wyrm to ed", "wyrm to hand", "wyrm to field", "wyrm to m4", "place wyrm in m4", "move wyrm to m4", "special wyrm", "your turn", "ai go", "go ahead", "target \u0130\u0130 with wirm", "attack \u0130\u0130 with wirm", "\u0130\u0130 attacks wirm", "note \u0130; wirm to gy",
    ) + ParitySaid.ways("e h3 {|as }{|a |an }{|face-up |faceup |face-down }{continuous|face-up|faceup|face-down|normal}{| spell| trap| card| x}") + ParitySaid.ways("wyrm to s4{ as| as a|} {continuous|face-up|faceup} {spell|trap|card|}") +
        listOf("g", "b", "bd", "h", "k", "kb", "ks", "x", "t", "o", "f", "attach").flatMap { v -> listOf("$v h1 os1", "$v os1 os2", "$v h1 h2", "$v om1 m1", "$v m1 gy1 h1", "$v h1 os1 m1") }

    private val asking = setOf("resolve", "resolve all", "negate", "negate 1", "negate 2", "resolve keep", "chain", "resolve by shortcut", "pass", "a s1; resolve all")
    private val proposing = listOf("accept", "yes", "no", "decline", "accept it", "decline it", "bp", "end", "next", "draw; accept")

    /** Every table lines are typed at, and the lines each is asked: every list at one table, what turns on the table at the rest. */
    private val typedAt: List<Typed> = listOf(
        Typed(T.main, 0, L.table + L.coordinates + L.chance + L.several + L.names + L.asks),
        Typed(T.main, 1, L.coordinates.filterIndexed { i, _ -> i % 2 == 0 } + L.asks.take(40)),
        Typed(T.battle, 0, L.coordinates.filter { l -> listOf("a", "s", "e", "m", "u").any { l.startsWith(it) } } + L.several + L.names.filter { "attack" in it } + listOf("next", "end", "bp", "m2")),
        Typed(T.crowd, 0, L.coordinates + L.names + L.several + L.chance.take(12)),
        Typed(T.crowd, 1, L.coordinates.filterIndexed { i, _ -> i % 2 == 1 } + L.names.filterIndexed { i, _ -> i % 3 == 0 }),
        Typed(T.bare, 0, L.names.filterIndexed { i, _ -> i % 2 == 0 } + L.table.filter { it.startsWith("look") || it.startsWith("d") || it.startsWith("mill") } + L.coordinates.filter { "h1" in it }.take(20)),
        Typed(T.chain, 0, L.table.filter { l -> listOf("res", "neg", "pass", "clear", "unlock", "over", "link", "end").any { l.startsWith(it) } } + listOf("chain", "a h1", "chain bloom", "resolve; resolve", "g s4", "g s1", "chain ?", "resolve; g s4")),
        Typed(T.chain, 1, listOf("resolve", "resolve all", "negate", "negate 2", "pass", "end", "chain", "chain fluffbit", "a h1", "negate dusk mage")),
        Typed(T.bareLink, 0, asking.toList()), Typed(T.bareLink, 1, asking.toList()),
        Typed(T.proposal, 0, proposing), Typed(T.proposal, 1, proposing),
        Typed(T.proposalEnd, 0, listOf("accept", "yes", "no", "decline", "end")), Typed(T.proposalEnd, 1, listOf("accept", "no")),
        Typed(T.solo, 0, L.table.filter { "opp" in it || "their" in it || it.startsWith("lp") || it in setOf("bp", "end", "next", "ep", "lock no Tricks (turn)", "pass", "other seat", "swap") } + L.coordinates.filter { "o" in it }.filterIndexed { i, _ -> i % 2 == 0 } + L.asks.take(40)),
        Typed(T.solo, 1, listOf("draw", "end", "lp", "lp o -100", "g om1", "their hand", "token their")),
        Typed(T.full, 0, listOf("s h1", "s h1 m3", "e h1", "ss h1", "token", "token 2", "token their", "h1 to m3", "h1 to fz", "place h1 in s2", "a h1", "activate gateway to cavern", "do h1", "m1 to m2", "m1 to fz", "cavern to fz", "sheep to gy", "goat to gy", "goat attacks directly", "move goat to m1", "move e1 to e2", "lp", "their field", "field", "read sheep", "move s1 to s2", "s2 to gy", "f s1", "f s2", "f fz", "a s1", "a s2", "a fz")),
        Typed(T.opening, 0, listOf("roll", "dice", "die", "throw", "first", "go second", "draw", "bp", "go", "roll the dice", "hand", "their hand")),
        Typed(T.rolled, 0, listOf("roll", "die", "first", "go second")), Typed(T.rolled, 1, listOf("roll", "dice", "die", "throw", "first", "second", "go first", "go second", "go third", "turn")),
        Typed(T.stranger, 0, listOf("m1", "?m1", "om1", "g m1", "h1", "s h1", "#900000399 to gy", "a m1", "p m1", "hand", "field", "next", "m1 attacks directly", "their m1", "read m1", "do h1", "do m1", "h1 to m3", "e h1", "# to gy", "#1 to gy", "u h1", "wyrm to gy")),
        Typed(T.over, 0, listOf("draw", "s h1 m3", "undo", "lp", "turn", "end", "field")),
        Typed(T.wordy, 0, wordyLines), Typed(T.wordy, 1, listOf("attack of marrows", "fen that attacks twice", "?wool set", "their plain", "?plain", "wool set to gy", "plain moth")),
        Typed(T.wordyBattle, 0, wordyLines.filter { "attack" in it } + listOf("a m1 om1", "a m1 direct", "attack mage")),
        Typed(T.ended, 0, nextWords), Typed(T.ended, 1, nextWords), Typed(T.emptied, 0, bareWords), Typed(T.chosen, 0, rollWords), Typed(T.chosen, 1, rollWords),
        Typed(T.odd, 0, listOf("counter m1 -1", "counter m1 -1 lap", "counter e1 -1", "g om5", "?om5", "read om5", "oex1", "their extra", "negate", "chain", "resolve", "t om5")), Typed(T.odd, 1, listOf("g m5", "f m5", "counter om1 -1", "extra", "ex1", "chain")),
    )

    /** [turned], where it turns: at the table of each kind that has what a line needs. */
    private val turnedAt = listOf(Typed(T.main, 0, turned), Typed(T.crowd, 0, turned), Typed(T.leak, 1, turned.filterIndexed { i, _ -> i % 2 == 0 }), Typed(T.solo, 0, turned.filterIndexed { i, _ -> i % 4 == 1 }), Typed(T.bareLink, 0, turned.filter { "negate" in it || "resolve" in it }))

    /** A lane's cases, a table each, of what [ask] answers to the lines typed at it. */
    private fun typedCases(op: String, what: String, keep: (Int) -> Boolean = { true }, ask: (ParityTables.Table, Int, String, DuelState) -> JsonElement): List<ParityCase> =
        typedAt.groupBy { it.t }.map { (t, list) -> atTable("${t.name}, $what", t, list.map { Ask(op, it.seat, strings(it.lines.filterIndexed { i, _ -> it.lines.size < 40 || keep(i) })) { s, line -> ask(t, it.seat, line.string, s) } }) }

    private fun turnedCases(op: String, what: String, keep: (Int) -> Boolean = { true }, ask: (ParityTables.Table, Int, String, DuelState) -> JsonElement): List<ParityCase> =
        turnedAt.map { at -> atTable("${at.t.name}, $what", at.t, listOf(Ask(op, at.seat, strings(at.lines.filterIndexed { i, _ -> keep(i) })) { s, line -> ask(at.t, at.seat, line.string, s) })) }

    /** The lines pried with at the tables laid to leak, by both seats, each beside its twin. */
    private fun priedCases(op: String, what: String, half: Boolean = false, ask: (ParityTables.Table, Int, String, DuelState) -> JsonElement): List<ParityCase> {
        fun pried(seat: Int) = L.prying.filterIndexed { i, l -> !half || i % 2 == seat || ";" in l }
        val inBattle = L.prying.filter { "attack" in it || it.startsWith("a ") || ";" in it }
        fun asks(t: ParityTables.Table, seat: Int, lines: List<String>) = Ask(op, seat, strings(lines)) { s, line -> ask(t, seat, line.string, s) }
        return listOf(
            atTable("${T.leak.name}, $what", T.leak, listOf(asks(T.leak, 0, pried(0)), asks(T.leak, 1, pried(1))), twin = true),
            atTable("${T.leakBattle.name}, $what", T.leakBattle, listOf(asks(T.leakBattle, 0, inBattle)), twin = true),
            atTable("${T.leakTheirs.name}, $what", T.leakTheirs, listOf(asks(T.leakTheirs, 1, inBattle)), twin = true),
        )
    }

    /** The lines each found by a mistake planted in the port, at their tables; at one laid to leak beside its twin. */
    private fun foundCases(op: String, list: List<ParityFound.At>, ask: (ParityTables.Table, Int, String, DuelState) -> JsonElement): List<ParityCase> =
        list.groupBy { it.table }.map { (t, at) -> atTable("${t.name}, lines a mistake turned on", t, at.map { Ask(op, it.seat, strings(it.lines)) { s, line -> ask(t, it.seat, line.string, s) } }, twin = t === T.leak) }

    /** What the lines [stirred] shakes are made of: every line a lane types, and their words. */
    private val seeds by lazy { (L.table + L.asks + L.coordinates + L.chance + L.several + L.prying + L.starts + L.said + L.names.take(40) + ParityFound.classified).filter { it.isNotBlank() }.distinct() }
    private val pieces by lazy { seeds.flatMap { it.split(' ', ';', ',') }.filter { it.isNotEmpty() }.distinct() }

    /** Lines shaken for each of these tables (`ParityStir`), twenty a case; none in an ordinary run. */
    private fun stirred(op: String, make: (ParityTables.Table, Int, List<String>) -> ParityCase): List<ParityCase> =
        listOf(T.main to 0, T.main to 1, T.crowd to 0, T.leak to 0, T.leak to 1, T.battle to 0, T.chain to 1, T.solo to 0, T.full to 0, T.bareLink to 0, T.stranger to 1, T.opening to 0, T.proposal to 1).flatMap { (t, seat) ->
            ParityStir.texts("duel $op ${t.name} $seat", seeds, pieces).chunked(20).mapIndexed { i, lines -> make(t, seat, lines).let { ParityCase("${it.name}, $op, shaken $seat.$i", it.input, it.expect) } }
        }

    /** A table wandered to by a stir and lines shaken for it, by a seat: every one beside its twin. */
    private fun astray(op: String, make: (ParityTables.Table, Int, List<String>) -> ParityCase): List<ParityCase> =
        ParityStir.made("duel $op astray", 4) { i, r ->
            val t = ParityDuelTable.wandering(r, "random table $i")
            val lines = List(12) { if (r.below(3) == 0) seeds[r.below(seeds.size)] else pieced(r) }.distinct()
            listOf(make(t, i / 4 % 2, lines).let { ParityCase("${it.name}, $op, astray", it.input, it.expect) })
        }

    /** A line of a verb and one or two places, as a person types one, some of them nowhere. */
    private fun pieced(r: SplitMix): String {
        fun <X> pick(list: List<X>) = list[r.below(list.size)]
        fun card(): String = pick(listOf("", "", "o")) + pick(listOf("h", "m", "s", "e", "gy", "ban", "ex", "dk")) + (1 + r.below(6))
        fun place(): String = pick(listOf("m1", "m3", "s2", "e1", "e2", "fz", "gy", "hand", "ban", "deck", "bottom", "ex", "om2", "os4", "ofz"))
        return pick(listOf("s", "a", "e", "ss", "g", "b", "h", "x", "f", "p", "t", "o", "u", "d", "?", "read", "move", "target", "attach", "to")).let { v -> pick(listOf("$v ${card()}", "$v ${card()} ${place()}", "${card()} to ${place()}", "$v ${card()} ${card()}", "$v ${card()}; $v ${card()}", "mill 1; $v ${card()}", "${pick(listOf("mill 2", "excavate 1", "look 2", "draw", "dk1 to gy"))}; $v ${pick(listOf(card(), "ash", "battle", "light", "m", "bloom to hand"))}")) }
    }

    private fun stirredAsk(op: String, ask: (ParityTables.Table, Int, String, DuelState) -> JsonElement): List<ParityCase> =
        stirred(op) { t, seat, lines -> atTable(t.name, t, listOf(Ask(op, seat, strings(lines)) { s, line -> ask(t, seat, line.string, s) })) }

    // ---- duel-vocabulary ------------------------------------------------------------------------------------------

    private fun vocabulary(): ParityLane = ParityLane(
        "duel-vocabulary",
        "DuelLetters ROWS, WORDS, LETTERS, TWO_LETTER, KEY_HINTS, KEYS; PileWords ENTRIES, LINE, RANDOM, QUERY, QUERY_THEIRS, SHUFFLE, prose, randomProse; PositionGlyphs; DuelCommand VERB_WORDS, HEADS, EXAMPLES, CUE_CATCH_UP, CUE_RESPOND; DuelCoverage ROWS, INTENTS, forVerb, forIntent; DuelVerb labels; PileKind and DuelPhase labels",
        listOf(
            ParityCase("the verb letters", buildJsonObject { put("op", "letters"); put("words", T.words(letterWords)) }, buildJsonObject {
                put("rows", buildJsonArray { DuelLetters.ROWS.forEach { r -> add(buildJsonObject { put("letter", r.letter); put("verb", r.verb.name); put("key", text(r.key?.name)); put("hint", text(r.hint)); put("two", r.twoLetter) }) } })
                put("hints", buildJsonArray { DuelLetters.KEY_HINTS.forEach { (a, b) -> add("$a $b") } })
                put("keys", buildJsonArray { DuelLetters.KEYS.forEach { (v, a) -> add("${v.name} ${a.name}") } })
                put("words", buildJsonArray { letterWords.forEach { w -> add(buildJsonObject { put("verb", text(DuelLetters.WORDS[w]?.name)); put("letter", w in DuelLetters.LETTERS); put("line", text(DuelCommand.VERB_WORDS[w]?.name)); put("head", w in DuelCommand.HEADS) }) } })
            }),
            ParityCase("the pile words", buildJsonObject { put("op", "piles"); put("words", T.words(pileWords)) }, buildJsonObject {
                put("entries", buildJsonArray { PileWords.ENTRIES.forEach { e -> add(buildJsonObject { put("kind", e.kind.name); put("code", e.code); put("names", T.words(e.names)); put("phrases", T.words(e.phrases)); put("bare", e.bare); put("prose", e.prose); put("label", e.kind.label) }) } })
                put("words", buildJsonArray { pileWords.forEach { w -> add(JsonArray(listOf(text(PileWords.LINE[w]?.name), text(PileWords.RANDOM[w]?.let { "${it.first} ${it.second}" }), text(PileWords.QUERY[w]?.name), JsonPrimitive(w in PileWords.QUERY_THEIRS), text(PileWords.SHUFFLE[w]?.name)))) } })
                put("prose", buildJsonArray { PileKind.entries.forEach { k -> add(PileWords.prose(k)); add(PileWords.of(k).code); for (b in listOf(false, true)) for (d in listOf(false, true)) add(PileWords.randomProse(k, b, d)) } })
            }),
            ParityCase("the line's words", buildJsonObject { put("op", "line") }, buildJsonObject {
                put("verbs", buildJsonArray { DuelCommand.VERB_WORDS.forEach { (w, v) -> add("$w ${v.name}") } })
                put("heads", T.words(DuelCommand.HEADS))
                put("cues", T.words(listOf(DuelCommand.CUE_CATCH_UP, DuelCommand.CUE_RESPOND)))
                // Kotlin's examples say what players call real cards.
                put("examples", buildJsonArray { DuelCommand.EXAMPLES.forEach { add(held(it)) } })
                put("labels", buildJsonArray { DuelVerb.entries.forEach { add("${it.name} ${it.label}") } })
                put("phases", buildJsonArray { DuelPhase.entries.forEach { add("${it.name} ${it.label} ${it.next().name}") } })
            }),
            ParityCase("a typed form for every gesture", buildJsonObject { put("op", "coverage"); put("asked", T.words(DuelCoverage.INTENTS + listOf("zone", "", "zone.Place"))) }, buildJsonObject {
                put("rows", buildJsonArray { DuelCoverage.ROWS.forEach { r -> add(buildJsonObject { put("gesture", r.gesture); put("typed", r.typed); r.verb?.let { put("verb", it.name) }; r.intent?.let { put("intent", it) }; if (r.needs.isNotEmpty()) put("needs", r.needs) }) } })
                put("intents", T.words(DuelCoverage.INTENTS))
                put("needs", T.words(listOf(DuelCoverage.NEEDS_CHAIN, DuelCoverage.NEEDS_PROPOSAL, DuelCoverage.NEEDS_OPENING, DuelCoverage.NEEDS_CHOICE, DuelCoverage.NEEDS_CHANCE)))
                put("forVerb", buildJsonArray { DuelVerb.entries.forEach { add(text(DuelCoverage.forVerb(it)?.typed)) } })
                put("forIntent", buildJsonArray { (DuelCoverage.INTENTS + listOf("zone", "", "zone.Place")).forEach { add(text(DuelCoverage.forIntent(it)?.typed)) } })
            }),
            ParityCase("the marks of a position", buildJsonObject { put("op", "glyphs"); put("sizes", JsonArray(glyphSizes.map { bits(it) })) }, buildJsonObject {
                put("grid", bits(PositionGlyphs.GRID)); put("stroke", bits(PositionGlyphs.STROKE)); put("sizes", JsonArray(PositionGlyphs.SIZES.map { bits(it) }))
                put("strokes", JsonArray(glyphSizes.map { bits(PositionGlyphs.stroke(it)) }))
                put("marks", buildJsonArray {
                    CardPosition.entries.forEach { p ->
                        add(buildJsonObject {
                            put("word", PositionGlyphs.word(p)); put("key", PositionGlyphs.key(p))
                            put("parts", buildJsonArray { PositionGlyphs.of(p).forEach { g -> add(JsonArray(listOf(JsonPrimitive(g.kind.name), bits(g.x), bits(g.y), bits(g.w), bits(g.h)))) } })
                            put("pixels", JsonArray(glyphSizes.map { px -> JsonArray(PositionGlyphs.pixels(p, px).map { r -> JsonArray(listOf(bits(r.l), bits(r.t), bits(r.r), bits(r.b), bits(r.w), bits(r.h))) }) }))
                        })
                    }
                })
            }),
        ),
    )

    private val letterWords = DuelLetters.ROWS.map { it.letter } + listOf("A", "", "u", "use", "summon", "chain", "z", "draw", "?", "random", "randomly", "ss", "gy", "hand", "even", "flip-coin", "peek", "Draw", "stow", "go", "wyrm", "ns", "bfd", "uncounter", "do", "shortcut", "play")
    private val pileWords = PileWords.ENTRIES.flatMap { e -> listOf(e.code, "o" + e.code) + e.names + e.names.map { "o$it" } + e.phrases }.distinct() + listOf("", "o", "field", "ofield", "GY", "pile", "decks", "the deck", "h", "hand1", "my hand")
    private val glyphSizes = (PositionGlyphs.SIZES + listOf(0f, 1f, 7f, 13.5f, 17f, 25f, 48f, 100f)).distinct()

    // ---- duel-notation --------------------------------------------------------------------------------------------

    private val notationWords = buildList {
        for (o in listOf("", "o")) for (k in listOf("h", "m", "s", "e", "fz", "gy", "ban", "ex", "dk")) for (n in listOf("", "0", "1", "2", "3", "5", "6", "9", "01", "10", "99", "123", "999999999999")) add(o + k + n)
        addAll(listOf("M3", "OM3", "Oh2", "oe1", "e3", " m1", "m1 ", "m 1", "m-1", "m+1", "fz1", "ofz", "o", "", "gy1x", "xgy1", "\u0660", "m\u0663", "h\u0661", "oo1", "omm1", "Gy", "BAN2", "\u017f1", "hand1", "field"))
    }

    private fun notation(): ParityLane = ParityLane(
        "duel-notation",
        "DuelNotation parse, toPlace, at, coordOf, slotCoord, handOrder, label, spoken, zones, piles, Kind; Coord.toString",
        buildList {
            add(ParityCase("the words of a coordinate", buildJsonObject { put("op", "parse"); put("words", T.words(notationWords)) }, JsonArray(notationWords.map { w ->
                DuelNotation.parse(w)?.let { c ->
                    JsonArray(listOf(JsonPrimitive(c.toString()), JsonPrimitive(c.mine), JsonPrimitive(c.kind.name), int(c.index), JsonPrimitive(DuelNotation.label(c)), JsonPrimitive(DuelNotation.spoken(c)), placeJson(DuelNotation.toPlace(c, 0)), placeJson(DuelNotation.toPlace(c, 1))))
                } ?: JsonNull
            })))
            add(ParityCase("the zones and the piles", buildJsonObject { put("op", "zones") }, buildJsonObject {
                for (mine in listOf(true, false)) { put("zones $mine", T.words(DuelNotation.zones(mine).map { it.toString() })); put("piles $mine", T.words(DuelNotation.piles(mine).map { it.toString() })) }
                put("kinds", buildJsonArray { DuelNotation.Kind.entries.forEach { add(JsonArray(listOf(JsonPrimitive(it.name), JsonPrimitive(it.short), text(it.pile?.name), JsonPrimitive(it.onField)))) } })
                put("made", buildJsonArray { for (k in DuelNotation.Kind.entries) for (mine in listOf(true, false)) for (i in listOf(null, 0, 4, 9, 10)) DuelNotation.Coord(mine, k, i).let { c -> add("$c | ${DuelNotation.label(c)} | ${DuelNotation.spoken(c)} | ${ParityDuel.placeWord(DuelNotation.toPlace(c, 1))}") } })
                put("within", JsonArray(listOf(true, false).map { mine -> JsonArray(DuelNotation.zones(mine).map { int(it.index) }) }))
                put("places", JsonArray(allPlaces.map { p -> JsonArray(listOf(text(DuelNotation.slotCoord(p, 0)), text(DuelNotation.slotCoord(p, 1)))) }))
            }))
            for (t in listOf(T.main, T.leak, T.crowd, T.full, T.solo, T.bare, T.leak.with("laid to leak, another secret", 78L))) {
                val words = notationWords.filter { DuelNotation.parse(it)?.index != null }.filter { it.length < 6 }.distinct()
                add(ParityCase(t.name, buildJsonObject { put("op", "table"); t.json(this); put("words", T.words(words)) }, JsonArray((0..1).map { viewer -> buildJsonObject {
                    val s = t.state
                    put("at", JsonArray(words.map { int(DuelNotation.at(s, it, viewer, t.secret)) }))
                    put("coords", JsonArray(s.cards.keys.map { text(DuelNotation.coordOf(s, it, viewer, t.secret)) }))
                    put("hands", JsonArray((0..1).map { T.ints(DuelNotation.handOrder(s, it, viewer, t.secret)) }))
                } })))
            }
        },
    )

    private val allPlaces: List<Place> = buildList {
        for (seat in 0..1) {
            for (k in ZoneKind.entries) for (i in listOf(0, 1, 4)) add(Place.Zone(seat, k, i))
            for (k in PileKind.entries) for (at in listOf(null, 0, 3, -1)) add(Place.Pile(seat, k, at))
        }
        add(Place.Under(1)); add(Place.Void)
    }

    // ---- duel-names -----------------------------------------------------------------------------------------------

    private val heardNames = listOf(
        "", " ", "wyrm", "Blue-Iced White Wyrm", "blue iced", "biww", "BW", "iced", "ic", "white wurm", "blu ised wite wurm", "ashen", "Ashen Bloom & Merry Thaw", "ashen blom and mery thaw", "ab&mt", "abm", "abmt", "abamt", "drawlop and lock wood", "Drollop & Lockwood", "drolop", "Dusk Mage", "dusk maje", "duskmage", "dm", "d", "u", "k m", "bluei", "blueic", "blueice", "duskm", "duskma", "fluff", "fluffb", "signed", "signet", "signs", "edgya", "phrase", "shrine",
        "M3 Runner With 7 Laps", "m3 runner", "3", "7", "m3rw7l", "Back to Square Nine", "back square", "square back", "nine", "Divine Engine AA-ZED - Far Thunder", "aa zed", "aazed", "divine far", "far divine", "deaz", "deazft", "\u0130v\u00e9 Lamplight", "ive lamplight", "\u00e9", "\u00e9 lamp", "e\u0301", "\u00df", "ss", "\u4e16\u754c", "\u4e16", "Gateway to Cavern", "gate way to cavern", "gtc", "knight", "night", "nite", "write", "rite", "right", "phone", "fone", "photograph",
        "ghost", "gost", "though", "tough", "laugh", "laff", "chaos", "kaos", "chorus", "church", "schism", "psychic", "sykik", "xylophone", "zylofone", "wheel", "weel", "whole", "hole", "gnome", "nome", "pneumatic", "numatic", "quick", "kwik", "box", "boks", "success", "sukses", "cell", "sell", "cat", "kat", "judge", "juj", "edge", "ej", "gem", "jem", "game", "aegis", "bomb", "bom", "thumb", "numbness", "castle", "listen", "match", "mach", "nation", "nashun", "vision", "vizhun", "sword", "sord", "rhyme", "rime", "yes", "beyond", "day", "aa", "eau", "h", "ah", "oh", "th", "sh", "tch", "dge", "wr", "x", "mc donald", "macdonald", "why", "y", "eye", "ii", "q", "queue", "fizz", "fiz", "scene", "seen", "scythe", "sci", "schwa", "tion", "sia", "cia", "ck", "kick", "kik", "gh", "ghoul", "sigh", "sign", "signal", "gg", "bb", "Mirror Fens", "mirrorfens", "mirror", "miror fence", "a a a", "one two three four", "four three two one",
    ) + ParityFound.heardNames
    private val shownNames = T.pool.values.map { it.name }.distinct() + listOf("", "Sheep", "A", "Night of the Gnome", "Quick Box", "Phantom Phone", "O", "The Judge's Edge", "Thumb Castle", "Psychic Xylophone", "\u4e16\u754c Tree", "Ghost Church") + ParityFound.shownNames

    /** Every score that is not 0, by its place: "place, the double in hexadecimal". */
    private fun scores(list: List<Double>): JsonElement = T.words(list.mapIndexedNotNull { i, d -> if (d == 0.0) null else "$i ${java.lang.Long.toHexString(d.toBits())}" })

    private fun names(): ParityLane = ParityLane(
        "duel-names",
        "NameScore.of; NameMatch normal, distance, score, SURE; Phonetic word, wordKeys, key, score; DuelSpeech's Hints isNothing, prompt",
        buildList {
            add(ParityCase("a word as it sounds", buildJsonObject { put("op", "sound"); put("names", T.words(heardNames + shownNames)) }, JsonArray((heardNames + shownNames).map { n -> JsonArray(listOf(JsonPrimitive(Phonetic.word(n)), JsonPrimitive(Phonetic.key(n)), T.words(Phonetic.wordKeys(n)), JsonPrimitive(NameMatch.normal(n)))) })))
            for ((n, chunk) in shownNames.chunked(8).withIndex()) {
                val heard = heardNames.filterIndexed { i, _ -> i < 48 || i % 3 == n % 3 }
                add(ParityCase("names matched, ${chunk.first().ifEmpty { "nothing" }} and after", buildJsonObject { put("op", "score"); put("heard", T.words(heard)); put("names", T.words(chunk)) }, buildJsonObject {
                    put("typed", JsonArray(chunk.map { n -> T.ints(heard.map { NameScore.of(it, n) }) }))
                    put("spelt", JsonArray(chunk.map { n -> scores(heard.map { NameMatch.score(it, n) }) }))
                    put("sounds", JsonArray(chunk.map { n -> scores(heard.map { Phonetic.score(it, n) }) }))
                }))
            }
            val pairs = listOf("" to "", "a" to "", "" to "ab", "kitten" to "sitting", "abc" to "abc", "abc" to "acb", "fens" to "lens", "\u0130" to "i", "wyrm" to "wurm", "aaaa" to "aa", "flaw" to "lawn", "\ud83d\ude00" to "\ud83d\ude01", "sunday" to "saturday")
            add(ParityCase("how far apart", buildJsonObject { put("op", "distance"); put("pairs", JsonArray(pairs.map { T.words(listOf(it.first, it.second)) })) }, buildJsonObject {
                put("far", T.ints(pairs.map { NameMatch.distance(it.first, it.second) })); put("sure", java.lang.Long.toHexString(NameMatch.SURE.toBits()))
            }))
            add(ParityCase("what a transcriber writes for silence", buildJsonObject { put("op", "nothing"); put("words", T.words(nothings)) }, JsonArray(nothings.map { JsonPrimitive(Hints.isNothing(it)) })))
            val lists = listOf(emptyList(), listOf("One"), listOf("Dusk Mage", "Dusk Mage", " ", "Fluffbit"), T.pool.values.map { it.name }, List(200) { "Made-up name $it" })
            for ((i, list) in lists.withIndex()) add(ParityCase("a hint of ${list.size} names", buildJsonObject { put("op", "prompt"); put("names", T.words(list)); put("most", T.ints(hintSizes)) }, JsonArray(hintSizes.map { held(Hints.prompt(list, it)) })))
        },
    )

    private val hintSizes = listOf(0, 1, 3, 9, 30, 120, 700, 5000)
    private val nothings = listOf("", " ", ".", "...", "you", "You.", "Thank you.", "Thanks for watching!", "thank you for watching", "Bye.", "[BLANK_AUDIO]", "(silence)", "[ silence ]", "*music*", "the end", "The end.", "end", "Okay", "yes", "h1", "\u266a", "\u266a la \u266a", "(wind blowing) draw", "Subscribe", "so", "you you", "[music] draw", "hmm", "- ", "I", "Dusk Mage", "thank you", "Thanks.", "(", "()", "[]", "[a] [b]", "a (b)", "\t[noise]\n", "you?", "thank you . ", "you .", "thank you ?", "\n", " ?. ", "\ty\u00a0")

    // ---- duel-lookup ----------------------------------------------------------------------------------------------

    private val lookupWords = listOf(
        "", "  ", "their", "their ", "my ", "wyrm", "their wyrm", "my wyrm", "Their MAGE", "OPP mage", "the opponent's mage", "opponent's mage", "opponents mage", "theirs mage", "mine wyrm", "own wyrm", "mage", "fens", "their fens", "ashen", "bloom", "ashen bloom", "engine", "gate", "fluffbit", "their fluffbit", "snare", "drollop", "fennel", "marrow", "plums", "their plums", "sheep", "goat", "token", "carter", "vesper",
        "m1", "om1", "their m1", "their om1", "my om1", "h1", "oh1", "their h1", "gy", "ogy", "their gy", "gy1", "ogy1", "e1", "their e1", "e2", "s1", "os1", "fz", "ofz", "m5", "ex1", "oex1", "dk1", "odk1", "ban", "ban1", "h9", "#1", "#6", "#17", "#1001", "#1005", "#1006", "#0", "#-1", "#1a", " #6 ", "#99999999999",
        "wirm", "duskk maje", "bloom joy", "merry ashen", "lock wood", "drawlop", "zzzz", "qq", "b", "bi", "biww", "ice", "ed", "ced", "thaw bloom", "e4", "ef", "square nine", "nine square", "\u0130v\u00e9", "ive", "light", "lights", "mirror", "their mirror", "enemy", "herald", "their herald", "ash", "their ash", "runner", "m3 runner", "marow", "their blades", "a b c d e",
    ) + ParityFound.lookedFor

    private fun lookupJson(l: DuelCommand.Lookup): JsonElement = when (l) {
        is DuelCommand.Lookup.One -> JsonPrimitive(l.uid)
        is DuelCommand.Lookup.Many -> T.words(l.names)
        is DuelCommand.Lookup.None -> buildJsonObject { put("why", l.why); if (l.choices.isNotEmpty()) put("choices", T.words(l.choices)); l.query?.let { put("query", it) } }
    }

    /** How a card is looked for: what is wanted of it, from which pile, on the field alone, everywhere, either copy. */
    private class How(val want: DuelCommand.Want, val from: PileKind? = null, val field: Boolean = false, val everywhere: Boolean = false, val any: Boolean = false) {
        val json = buildJsonObject { put("want", want.name); put("from", from?.let { JsonPrimitive(it.name) } ?: JsonNull); put("field", field); put("everywhere", everywhere); put("any", any) }
    }

    private val hows = DuelCommand.Want.entries.map { How(it) } + listOf(
        How(DuelCommand.Want.ANY, everywhere = true), How(DuelCommand.Want.ANY, field = true), How(DuelCommand.Want.TARGET, field = true), How(DuelCommand.Want.ANY, any = true),
        How(DuelCommand.Want.AWAY, any = true), How(DuelCommand.Want.PLAY, from = PileKind.GY), How(DuelCommand.Want.HAND, from = PileKind.DECK), How(DuelCommand.Want.ANY, from = PileKind.EXTRA), How(DuelCommand.Want.HAND, from = PileKind.HAND), How(DuelCommand.Want.PLAY, from = PileKind.HAND, field = true),
    )

    private fun lookup(): ParityLane = ParityLane(
        "duel-lookup",
        "DuelCommand.lookup, find, zoneOf",
        buildList {
            for ((t, seats) in listOf(T.main to listOf(0), T.crowd to listOf(0, 1), T.leak to listOf(0, 1), T.bare to listOf(0), T.solo to listOf(0), T.stranger to listOf(0))) {
                val list = if (t === T.main || t === T.crowd || t === T.leak) hows else hows.take(7)
                val asks = seats.map { seat ->
                    Ask("lookup", seat, strings(lookupWords), buildJsonObject { put("hows", JsonArray(list.map { it.json })) }) { s, line ->
                        packed(list.map { h -> T.or { lookupJson(DuelCommand.lookup(line.string, s, seat, T.catalog, h.want, h.from, h.field, h.everywhere, t.secret, h.any)) } })
                    }
                }
                val old = if (t === T.crowd) listOf(Ask("find", 0, strings(lookupWords)) { s, line -> packed(listOf(null, PileKind.GY).flatMap { p -> listOf(false, true).map { f -> int(DuelCommand.find(line.string, s, 0, T.catalog, p, f)) } }) }) else emptyList()
                add(atTable("${t.name}, looked over", t, asks + old, twin = t === T.leak))
            }
            val alike = listOf("plane book", "plian roth", "plan mott", "plain rocks", "plain", "wren on ours", "wren")
            add(atTable("names alike, looked over", T.wordy, listOf(Ask("lookup", 0, strings(alike), buildJsonObject { put("hows", JsonArray(hows.map { it.json })) }) { s, line ->
                packed(hows.map { h -> T.or { lookupJson(DuelCommand.lookup(line.string, s, 0, T.catalog, h.want, h.from, h.field, h.everywhere, T.wordy.secret, h.any)) } })
            })))
            val zones = listOf("m3", "mz3", "monster3", "m6", "m0", "s2", "st2", "s/t2", "S/T-2", "sz5", "spell 1", "trap4", "p1", "p2", "pz1", "pendulum 2", "p3", "emz1", "emz2", "emz3", "emz", "extra monster", "emz left", "left emz", "my left emz", "emz my left", "emz mine", "my emz", "emz right", "right emz", "my right emz", "emz my right", "el", "emzl", "er", "emzr", "fz", "field zone", "field spell", "field-spell zone", "field", "", "e1", "om1", "M 3", "monster 3 ", "mm3") + ParityFound.zones
            add(ParityCase("a zone's old words", buildJsonObject { put("op", "zone"); put("words", T.words(zones)) }, JsonArray(zones.map { w -> JsonArray((0..1).map { seat -> DuelCommand.zoneOf(w, seat)?.let { placeJson(it) } ?: JsonNull }) })))
        },
    )

    // ---- duel-command ---------------------------------------------------------------------------------------------

    private fun command(): ParityLane = ParityLane(
        "duel-command",
        "DuelCommand.parse, clean, queryOf, touchedBy",
        buildList {
            fun parsed(t: ParityTables.Table, seat: Int, line: String, s: DuelState) = parsedJson(DuelCommand.parse(line, s, seat, T.catalog, t.secret))
            addAll(typedCases("parse", "lines typed", ask = ::parsed)); addAll(turnedCases("parse", "a word turned", ask = ::parsed))
            addAll(foundCases("parse", ParityFound.parsed, ::parsed)); addAll(stirredAsk("parse", ::parsed))
            addAll(astray("parse") { t, seat, lines -> atTable(t.name, t, listOf(Ask("parse", seat, strings(lines)) { s, line -> parsed(t, seat, line.string, s) }), twin = true) })
            addAll(priedCases("parse", "lines typed", ask = ::parsed))
            val either = listOf("wyrm to gy", "blue-iced white wyrm to gy", "send wyrm to gy", "wyrm to gy; wyrm to gy", "sheep to gy", "wyrm attacks directly", "target wyrm", "attach bloom to wyrm", "u wyrm", "read wyrm", "?wyrm", "p wyrm", "pos wyrm")
            // A pile's card named after a chance move, and words that begin a line of several.
            val later = listOf("Say wait; what", "Note a; b", "coin; ss ex1 e1", "coin; h ban1", "coin; t oex1", "coin; t odk1", "coin; g oex1", "shuffle; coin; h dk1", "draw; coin; s h7 m3", "s h 1 m 3", "o h 4 m 1", "wash 1 to gy")
            for ((t, seat) in listOf(T.main to 0, T.crowd to 0, T.leak to 1)) add(atTable("${t.name}, a later move", t, listOf(Ask("parse", seat, strings(later)) { s, line -> parsed(t, seat, line.string, s) })))
            add(atTable("a combo's line takes either copy", T.crowd, listOf(Ask("any", 0, strings(either)) { s, line -> JsonArray(listOf(false, true).map { parsedJson(DuelCommand.parse(line.string, s, 0, T.catalog, T.crowd.secret, anyCopy = it)) }) })))
            val texts = L.table + L.asks + ParityFound.cleaned + listOf("  /  S H1  M3 !", "a\n b", "\u2018x\u2019", "hand?.!", "HAND", "lines.", "?m3?", "\u00a0draw\u00a0", "draw\u3000", "draw \u2026", "the their hand", "their the hand", "o hand", "their my hand", "the the opponent's hand", "theirs hand", "their  hand", "my  hand", "mygy", " hand ", "hand ?", "the  hand", "their ogy", "opp ohand", "the opponent's  gy", "s h 1 m 3", "G OGY 2", "o h 1", "b ban 12", "ban 123", "m 3x", "xm 3", "draw 2 ,", "h?", "d?", "?,", ",", "hand of mine", "of", "ofield?", "ograve", "oextra deck", "ohand")
            add(ParityCase("a line cleaned, and what asks", buildJsonObject { put("op", "clean"); put("lines", T.words(texts)) }, JsonArray(texts.map { t -> JsonArray(listOf(JsonPrimitive(DuelCommand.clean(t)), DuelCommand.queryOf(t)?.let { queryJson(it) } ?: JsonNull)) })))
            val touching = listOf(
                DuelAction.Move(5, Place.Zone(0, ZoneKind.MONSTER, 1)), DuelAction.Move(5, Place.Under(9)), DuelAction.Position(3, CardPosition.FACE_UP_ATK), DuelAction.Counter(4, 1), DuelAction.ChainAdd(0, 7, targets = listOf(8, 9)), DuelAction.ChainAdd(0, null), DuelAction.Attack(0, 1, 2), DuelAction.Attack(0, 1, null),
                DuelAction.Target(0, 3, listOf(4, 5)), DuelAction.Target(0, null, listOf(6)), DuelAction.Reveal(0, listOf(1, 2)), DuelAction.Keep(8), DuelAction.Draw(0), DuelAction.Pick(0, Place.Pile(0, PileKind.GY), null, listOf(3, 4), 1), DuelAction.Negate(0, 1), DuelAction.Ping(0, DuelAction.PING_OK, 5), DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 0), uid = 12), DuelAction.EndTurn,
            )
            add(ParityCase("the cards a move touches", buildJsonObject { put("op", "touched"); put("actions", JsonArray(touching.map { JsonPrimitive(actionText(it)) })) }, JsonArray(touching.map { T.ints(DuelCommand.touchedBy(listOf(it))) } + listOf(T.ints(DuelCommand.touchedBy(touching))))))
        },
    )

    // ---- duel-preview ---------------------------------------------------------------------------------------------

    private fun previewJson(p: DuelCommand.Preview): JsonElement = buildJsonObject {
        put("ok", p.ok); put("words", why(p.words))
        if (p.actions.isNotEmpty()) put("moves", p.actions.size)
        // What `duel-command` holds is what is shown, unless something was stamped into it.
        val read = when (val it = p.parsed) { is Parsed.Actions -> it.actions; is Parsed.Many -> it.parts.flatMap { m -> m.actions }; else -> emptyList() }
        if (p.actions != read) put("do", T.actions(p.actions))
        if (p.touched.isNotEmpty()) put("touched", T.ints(p.touched))
        if (p.dest.isNotEmpty()) put("dest", JsonArray(p.dest.map { placeJson(it) }))
        p.problem?.let { put("problem", why(it)) }
        if (p.choices.isNotEmpty()) put("choices", T.words(p.choices))
        if (p.fixes.isNotEmpty()) put("fixes", T.words(p.fixes))
        if (p.parts.isNotEmpty()) put("parts", JsonArray(p.parts.map { JsonPrimitive(it.size) }))
        put("read", p.parsed?.let { JsonPrimitive(it::class.simpleName!!) } ?: JsonNull)
    }

    /** The preview of a line, and that it left the table it read as it was. */
    private fun previewed(line: String, s: DuelState, seat: Int, secret: Long): JsonElement {
        val before = DuelCodec.json.encodeToString(DuelState.serializer(), s)
        val p = DuelCommand.preview(line, s, seat, T.catalog, secret)
        check(DuelCodec.json.encodeToString(DuelState.serializer(), s) == before) { "a preview changed the table" }
        return previewJson(p)
    }

    /** Moves the preview must word though the line never makes them so: every action, every way of a move, and what one says after another. */
    private fun unwritten(t: ParityTables.Table): List<List<DuelAction>> {
        val s = t.state
        val field = s.onField()
        val some = (field.take(3) + s.seats.flatMap { it.hand.take(1) + it.gy.take(1) + it.deck.take(1) }).distinct()
        return sayings(t, false).map { listOf(it) } + some.flatMapIndexed { i, u ->
            val c = s.cards.getValue(u)
            (ways + listOf("battle", "flip", "negate", "pendulum")).filterIndexed { k, _ -> (k + i) % 2 == 0 }.flatMap { how ->
                listOf(listOf(DuelAction.Move(u, Place.Pile(c.owner, if (how == "banish") PileKind.BANISHED else PileKind.HAND), if (how == "banish") CardPosition.FACE_DOWN_DEF else null, how)), listOf(DuelAction.Move(u, Place.Zone(c.controller, ZoneKind.MONSTER, 3), CardPosition.FACE_UP_ATK, how)))
            } + listOf(
                listOf(DuelAction.Move(u, Place.Pile(c.owner, PileKind.HAND), how = "search"), DuelAction.Reveal(c.owner, listOf(u))), listOf(DuelAction.Move(u, Place.Pile(c.owner, PileKind.HAND), how = "return"), DuelAction.Reveal(c.owner, listOf(u))), listOf(DuelAction.Move(u, Place.Pile(c.owner, PileKind.HAND), how = "search"), DuelAction.Reveal(c.owner, field.takeLast(1))),
                listOf(DuelAction.Position(u, CardPosition.FACE_UP_ATK), DuelAction.ChainAdd(c.owner, u)), listOf(DuelAction.Move(u, Place.Pile(c.owner, PileKind.GY), how = "activate"), DuelAction.ChainAdd(c.owner, u)), listOf(DuelAction.Counter(u, 1), DuelAction.ChainAdd(c.owner, u)), listOf(DuelAction.Counter(u, -1), DuelAction.Counter(u, 0)), listOf(DuelAction.Move(u, Place.Pile(c.owner, PileKind.HAND, 0), how = "return")),
            )
        } + listOf(listOf(DuelAction.Draw(0), DuelAction.Draw(1, 3)), listOf(DuelAction.Lp(0), DuelAction.Lp(1, 0), DuelAction.Lp(0, 5)), listOf(DuelAction.ChainAdd(0, null, " ")), listOf(DuelAction.ChainAdd(0, null, "x"), DuelAction.ChainAdd(1, null, "")), listOf(DuelAction.Move(77_777, Place.Void), DuelAction.EndTurn), emptyList())
    }

    private fun preview(): ParityLane = ParityLane(
        "duel-preview",
        "DuelCommand.preview, DuelPreview.of; DuelAnswer.answer, card",
        buildList {
            fun shown(t: ParityTables.Table, seat: Int, line: String, s: DuelState) = previewed(line, s, seat, t.secret)
            // Every other line: `duel-command` asks them all.
            addAll(typedCases("preview", "previewed", { it % 2 == 0 }, ::shown)); addAll(turnedCases("preview", "a word turned", { it % 3 == 0 }, ::shown))
            addAll(foundCases("preview", ParityFound.previewed, ::shown)); addAll(stirredAsk("preview", ::shown))
            addAll(astray("preview") { t, seat, lines -> atTable(t.name, t, listOf(Ask("preview", seat, strings(lines)) { s, line -> shown(t, seat, line.string, s) }), twin = true) })
            for (t in listOf(T.odd, T.crowd, T.leak, T.opening)) add(atTable("${t.name}, moves no line writes", t, (0..1).map { seat ->
                Ask("of", seat, unwritten(t).filterIndexed { i, _ -> i % 2 == seat }.map { actionTexts(it) }) { s, line ->
                    val list = (line as JsonArray).map { DuelCodec.json.decodeFromString(DuelAction.serializer(), it.string) }
                    packed(listOf(emptySet(), DuelCommand.touchedBy(list).toSet()).map { named -> T.or { previewJson(DuelPreview.of("as typed", Parsed.Actions(list, "as said", named), s, seat, T.catalog, t.secret)) } })
                }
            }))
            addAll(priedCases("preview", "previewed", half = true, ask = ::shown))
            // A question answered in words, by each seat, at every table; and every card's own words.
            val questions = DuelCommand.QueryKind.entries.flatMap { k -> listOf(false, true).map { JsonPrimitive("${k.name} $it") as JsonElement } }
            for (t in listOf(T.main, T.leak, T.crowd, T.chain, T.bareLink, T.solo, T.full, T.opening, T.rolled, T.stranger, T.over, T.proposal, T.odd)) add(atTable("${t.name}, asked", t, (0..1).flatMap { seat ->
                val cards = t.state.cards.keys.map { JsonPrimitive(it) as JsonElement } + JsonPrimitive(77_777)
                listOf(
                    Ask("answer", seat, questions) { s, line ->
                        val (k, theirs) = line.string.split(' ')
                        JsonPrimitive(DuelAnswer.answer(Parsed.Query(DuelCommand.QueryKind.valueOf(k), theirs == "true"), s, seat, T.catalog, t.secret))
                    },
                    Ask("card", seat, cards) { s, line -> JsonPrimitive(DuelAnswer.card(s, line.string.toInt(), seat, T.catalog, t.secret)) },
                )
            }, twin = t === T.leak))
        },
    )

    // ---- duel-words -----------------------------------------------------------------------------------------------

    /** Every kind of action, made or not, as the log says it to each viewer. */
    private fun wordsLane(): ParityLane = ParityLane(
        "duel-words",
        "DuelWords.say, opening, seatName, seatLabel, possessive, zoneName, placeName, untilWords, shortcutTag, pileProse",
        buildList {
            for (t in listOf(T.main, T.leak, T.crowd, T.chain, T.bareLink, T.solo, T.opening, T.rolled, T.chosen, T.tied, T.tiedAgain, T.stranger, T.proposal, T.odd)) add(sayCase(t, whole = t === T.leak || t === T.crowd))
            for (viewer in 0..1) add(sayTwin(T.leak, viewer))
            addAll(ParityStir.made("duel say astray", 8) { i, r -> ParityDuelTable.wandering(r, "random table $i").let { t -> listOf(sayCase(t, whole = false), sayTwin(t, 0), sayTwin(t, 1)) } })
            val people = listOf("Marcus", "Tess", "TESS", "", "s", "S", "Ai", "You", "Opponent", "Player", "Player 1", "North", "\u0130s", "you", " You ")
            add(ParityCase("whose", buildJsonObject { put("op", "whose"); put("names", T.words(people)) }, JsonArray(people.map { JsonPrimitive(DuelWords.possessive(it)) })))
            for ((a, b) in listOf("You" to "Opponent", "Marcus" to "Tess", "" to " ", "Player" to "Player", "North" to "North", "Opponent" to "You", "you" to "Ai")) {
                for (solo in listOf(false, true)) {
                    val t = ParityTables.Table("seats named", T.header(solo = solo, north = a, south = b), emptyList())
                    add(ParityCase("seats named ${a.ifBlank { "nothing" }} and ${b.ifBlank { "nothing" }}${if (solo) ", one player" else ""}", buildJsonObject { put("op", "places"); t.json(this); put("places", JsonArray(allPlaces.map { JsonPrimitive(DuelCodec.json.encodeToString(Place.serializer(), it)) })) }, buildJsonObject {
                        put("names", T.words((-1..2).map { DuelWords.seatName(t.state, it) })); put("labels", T.words((0..1).map { DuelWords.seatLabel(t.state, it) }))
                        put("places", T.words(allPlaces.map { DuelWords.placeName(it, t.state) }))
                        put("zones", T.words(allPlaces.filterIsInstance<Place.Zone>().map { DuelWords.zoneName(it) + " | " + DuelWords.zoneName(it, t.state) }))
                    }))
                }
            }
            val untils = listOf(Lock.UNTIL_TURN, Lock.UNTIL_CHAIN, "duel", "", "Turn", "made-up")
            add(ParityCase("how long, and which effect", buildJsonObject { put("op", "until"); put("untils", T.words(untils)); put("tags", JsonArray(tags.map { T.words(listOf(it.first ?: "-", it.second ?: "-")) })) }, buildJsonObject {
                put("untils", T.words(untils.map { DuelWords.untilWords(it) })); put("piles", T.words(PileKind.entries.map { DuelWords.pileProse(it) }))
                put("tags", T.words(tags.flatMap { (c, l) -> listOf(false, true).map { DuelWords.shortcutTag(c, l, it) } }))
            }))
        },
    )

    private val tags = listOf<Pair<String?, String?>>("Dusk Mage" to "Search", null to "Search", "Dusk Mage" to null, null to null, "" to "", "Dusk Mage" to " ")

    private val ways = listOf(null, "normal", "special", "set", "activate", "place", "move", "send", "banish", "return", "search", "attach", "detach", "resolve", "tribute", "draw", "made-up", "negate", "battle", "pendulum")

    /** What is made on [t] for the log to say: at a [whole] table every how with every place, at the rest one card's and the seats' own. */
    private fun sayings(t: ParityTables.Table, whole: Boolean): List<DuelAction> {
        val s = t.state
        val uids = s.cards.keys.filter { s.placeOf(it).let { p -> p is Place.Zone || p is Place.Under || (p is Place.Pile && p.kind != PileKind.DECK && p.kind != PileKind.EXTRA) } }
        val every = (uids + s.seats.flatMap { it.deck.take(2) + it.extra.take(1) }).distinct()
        val some = if (whole) every else every.filterIndexed { i, _ -> i % 4 == 1 }
        fun z(seat: Int, k: ZoneKind, i: Int) = Place.Zone(seat, k, i)
        // A card face-up, one set, one in hand, one in the GY or banished, and the last (a token, or the other seat's).
        val chosen = listOfNotNull(
            every.firstOrNull { s.placeOf(it) is Place.Zone && s.cards.getValue(it).faceUp }, every.firstOrNull { s.placeOf(it) is Place.Zone && !s.cards.getValue(it).faceUp },
            s.seats[1].hand.firstOrNull(), every.firstOrNull { s.placeOf(it).let { p -> p is Place.Pile && (p.kind == PileKind.GY || p.kind == PileKind.BANISHED) } }, every.firstOrNull { s.cards.getValue(it).token } ?: every.lastOrNull(),
        ).distinct().take(if (whole) 5 else 2)
        return buildList {
            for (u in some) {
                add(DuelAction.Position(u, CardPosition.FACE_UP_ATK)); add(DuelAction.Position(u, CardPosition.FACE_DOWN_DEF)); add(DuelAction.Position(u, CardPosition.FACE_UP_DEF))
                add(DuelAction.Move(u, Place.Pile(s.cards.getValue(u).owner, PileKind.GY), how = "send")); add(DuelAction.ChainAdd(s.cards.getValue(u).owner, u))
            }
            for ((n, u) in chosen.withIndex()) {
                val owner = s.cards.getValue(u).owner
                if (whole) for ((h, how) in ways.withIndex()) {
                    val tos = listOf(
                        DuelAction.Move(u, z(owner, ZoneKind.SPELL, 2), CardPosition.FACE_DOWN_ATK, how), DuelAction.Move(u, z(owner, ZoneKind.MONSTER, 4), CardPosition.FACE_UP_DEF, how),
                        DuelAction.Move(u, z(owner, ZoneKind.SPELL, 3), CardPosition.FACE_UP_ATK, how), DuelAction.Move(u, z(owner, ZoneKind.MONSTER, 3), CardPosition.FACE_DOWN_DEF, how),
                    ) + PileKind.entries.map { k -> DuelAction.Move(u, Place.Pile(owner, k, if (k == PileKind.DECK) Place.BOTTOM else null), if (how == "banish") CardPosition.FACE_DOWN_DEF else null, how) }
                    addAll(tos.filterIndexed { i, _ -> n == 0 || (i + h + n) % 3 == 0 })
                }
                add(DuelAction.Move(u, Place.Pile(owner, PileKind.DECK, Place.TOP), how = "return")); add(DuelAction.Move(u, Place.Pile(owner, PileKind.DECK, 2), how = "return")); add(DuelAction.Move(u, Place.Pile(owner, PileKind.HAND, 0), how = "return")); add(DuelAction.Move(u, Place.Void)); add(DuelAction.Move(u, z(owner, ZoneKind.FIELD, 0), CardPosition.FACE_UP_ATK, "activate")); add(DuelAction.Move(u, z(1 - owner, ZoneKind.MONSTER, 2), CardPosition.FACE_UP_ATK, "special"))
                add(DuelAction.Move(u, z(owner, ZoneKind.MONSTER, 3), CardPosition.FACE_UP_ATK, "special"))
                add(DuelAction.Move(u, z(0, ZoneKind.EMZ, 1), CardPosition.FACE_UP_ATK, "special")); add(DuelAction.Move(u, z(0, ZoneKind.EMZ, 0), CardPosition.FACE_DOWN_DEF)); add(DuelAction.Move(u, z(owner, ZoneKind.FIELD, 0), CardPosition.FACE_UP_ATK)); add(DuelAction.Counter(u, 2, " ")); add(DuelAction.ChainAdd(owner, u, " "))
                for (i in listOf(0, 1, 4)) for (how in listOf(null, "activate", "pendulum")) add(DuelAction.Move(u, z(owner, ZoneKind.SPELL, i), CardPosition.FACE_UP_ATK, how))
                every.firstOrNull { it != u && s.placeOf(it) is Place.Zone }?.let { add(DuelAction.Move(u, Place.Under(it), how = "attach")); add(DuelAction.Move(u, z(s.cards.getValue(it).controller, ZoneKind.MONSTER, 0), CardPosition.FACE_UP_ATK, "special", over = true)); add(DuelAction.Target(owner, u, listOf(it))); add(DuelAction.Attack(owner, u, it)) }
                add(DuelAction.Move(u, z(owner, ZoneKind.MONSTER, 3), CardPosition.FACE_UP_ATK)); add(DuelAction.Counter(u, 0)); add(DuelAction.Counter(u, 1)); add(DuelAction.Counter(u, -1)); add(DuelAction.Counter(u, 3, "Lap")); add(DuelAction.Counter(u, -2, "Lap")); add(DuelAction.Keep(u)); add(DuelAction.Target(owner, null, listOf(u))); add(DuelAction.Target(owner, u, emptyList(), on = false)); add(DuelAction.Target(owner, u, every.take(3)))
                add(DuelAction.Reveal(owner, listOf(u))); add(DuelAction.Reveal(owner, listOf(u), owner)); add(DuelAction.Reveal(owner, listOf(u), 1 - owner)); add(DuelAction.Ping(owner, DuelAction.PING_WAIT, u)); add(DuelAction.ChainAdd(owner, u, "a note", every.take(2))); add(DuelAction.Attack(owner, u, null))
                add(DuelAction.Pick(owner, Place.Pile(owner, PileKind.DECK, Place.BOTTOM), null, listOf(u), 1, how = "return"))
            }
            for (seat in 0..1) {
                add(DuelAction.Draw(seat)); add(DuelAction.Draw(seat, 2)); add(DuelAction.Draw(seat, 0)); for (k in PileKind.entries) add(DuelAction.Shuffle(seat, k))
                add(DuelAction.Lp(seat, -1000)); add(DuelAction.Lp(seat, 500)); add(DuelAction.Lp(seat, set = 4000)); add(DuelAction.Lp(seat)); add(DuelAction.Lp(seat, -99_999)); add(DuelAction.Propose(seat, DuelPhase.BATTLE)); add(DuelAction.Propose(seat, null)); add(DuelAction.Propose(seat, null, end = true)); add(DuelAction.Decline(seat))
                add(DuelAction.Lock(seat, "Made-up only")); add(DuelAction.Lock(seat, "Made-up only", Lock.UNTIL_CHAIN)); add(DuelAction.Lock(seat, "Made-up only", "duel")); add(DuelAction.ChainAdd(seat, null)); add(DuelAction.ChainAdd(seat, null, "words of it")); add(DuelAction.Coin(seat)); add(DuelAction.Coin(seat, heads = false)); add(DuelAction.Dice(seat, 4)); add(DuelAction.Stow(seat)); add(DuelAction.Stow(seat, true)); add(DuelAction.Stow(seat, false))
                add(DuelAction.OpeningRoll(seat, listOf(2, 5))); add(DuelAction.OpeningRoll(seat, listOf(6, 1))); add(DuelAction.OpeningRoll(seat, listOf(3, 3))); add(DuelAction.OpeningRoll(seat)); add(DuelAction.GoFirst(seat)); add(DuelAction.GoFirst(seat, false)); add(DuelAction.Chat(seat, "hello")); add(DuelAction.Thinking(seat)); add(DuelAction.Thinking(seat, false)); add(DuelAction.Answer(seat, true)); add(DuelAction.Answer(seat, false)); add(DuelAction.Concede(seat)); add(DuelAction.Note("a note", seat))
                for (w in listOf(DuelAction.PING_OK, DuelAction.PING_NO, DuelAction.PING_WAIT, "made-up", "")) add(DuelAction.Ping(seat, w)); add(DuelAction.Ping(seat, DuelAction.PING_OK, null, Place.Pile(seat, PileKind.GY))); add(DuelAction.Ping(seat, DuelAction.PING_NO, null, z(seat, ZoneKind.EMZ, 0))); add(DuelAction.Reveal(seat, emptyList())); add(DuelAction.Reveal(seat, s.seats[seat].hand)); add(DuelAction.Reveal(seat, s.seats[seat].deck.take(3), seat)); add(DuelAction.Reveal(seat, s.seats[seat].deck.take(2)))
                add(DuelAction.Token(seat, z(seat, ZoneKind.MONSTER, 2))); add(DuelAction.Token(seat, z(1 - seat, ZoneKind.MONSTER, 3), CardPosition.FACE_UP_ATK, 0, "Sheep", 100, 200, null)); add(DuelAction.Negate(seat, 1)); add(DuelAction.Negate(seat, 2)); add(DuelAction.Negate(seat, 9)); add(DuelAction.Target(seat, null, emptyList())); add(DuelAction.Target(seat, null, emptyList(), on = false))
                add(DuelAction.Pick(seat, Place.Pile(seat, PileKind.GY), Place.Pile(1 - seat, PileKind.HAND), n = 2, how = "discard")); add(DuelAction.Pick(seat, Place.Pile(seat, PileKind.BANISHED), Place.Pile(seat, PileKind.EXTRA), n = 1, pos = CardPosition.FACE_DOWN_DEF, how = "banish")); add(DuelAction.Pick(seat, Place.Pile(seat, PileKind.HAND), Place.Pile(seat, PileKind.GY), n = 1)); add(DuelAction.Pick(seat, Place.Pile(seat, PileKind.EXTRA), Place.Pile(seat, PileKind.DECK), n = 1)); add(DuelAction.Pick(seat, Place.Pile(seat, PileKind.DECK, Place.TOP), Place.Pile(seat, PileKind.BANISHED), n = 1))
            }
            // A hand card shown, then Set: no longer named to who saw it. And cards named one by one, chance deciding among them.
            for (u in s.seats.flatMap { it.hand }.filter { u -> (0..1).all { DuelSight.sees(s, u, it) } }) add(DuelAction.Move(u, z(s.cards.getValue(u).owner, ZoneKind.SPELL, 1), CardPosition.FACE_DOWN_ATK, "set"))
            for (seat in 0..1) for (among in listOf(s.seats[seat].hand.take(3), s.seats[seat].hand.take(1) + every.take(1), every.take(2))) for (n in listOf(1, among.size)) {
                add(DuelAction.Pick(seat, Place.Pile(seat, PileKind.GY), null, among, n)); add(DuelAction.Pick(seat, Place.Pile(seat, PileKind.BANISHED), null, among, n))
            }
            for (seat in 0..1) { add(DuelAction.Pick(seat, Place.Pile(seat, PileKind.GY), Place.Pile(seat, PileKind.DECK), n = 1)); add(DuelAction.Token(seat, z(seat, ZoneKind.MONSTER, 2), name = " ")); add(DuelAction.Token(seat, z(seat, ZoneKind.MONSTER, 2), name = "")) }
            for (seat in 0..1) { add(DuelAction.Token(seat, z(0, ZoneKind.EMZ, seat))); add(DuelAction.Token(seat, z(seat, ZoneKind.MONSTER, 2), atk = null, def = 200)); add(DuelAction.Token(seat, z(seat, ZoneKind.MONSTER, 2), atk = 300, def = null)); add(DuelAction.Pick(seat, Place.Pile(seat, PileKind.GY), Place.Pile(seat, PileKind.HAND), n = 1)); add(DuelAction.OpeningRoll(seat, listOf(3, 4))); add(DuelAction.OpeningRoll(seat, listOf(5, 2))) }
            for (p in DuelPhase.entries) add(DuelAction.Phase(p))
            add(DuelAction.EndTurn); add(DuelAction.ChainResolve); add(DuelAction.ChainClear); add(DuelAction.Unlock(1)); add(DuelAction.Unlock(2)); add(DuelAction.Unlock(7)); add(DuelAction.Note("a note of nobody's")); add(DuelAction.Move(77_777, Place.Void)); add(DuelAction.Move(77_777, Place.Pile(0, PileKind.GY), how = "battle")); add(DuelAction.Move(77_777, Place.Pile(0, PileKind.GY), how = "negate")); add(DuelAction.Unknown(buildJsonObject { put("t", "made-up") }))
        }
    }

    /** What is done to each card [viewer] cannot see that leaves it unseen: what the log says of it must not name it. */
    private fun blind(t: ParityTables.Table, viewer: Int): List<DuelAction> = t.state.cards.keys
        .filter { !DuelSight.sees(t.state, it, viewer) }.filterIndexed { i, _ -> i % 2 == 0 || t.state.placeOf(i) is Place.Zone }.flatMap { u ->
            val c = t.state.cards.getValue(u)
            listOf(
                DuelAction.Position(u, CardPosition.FACE_DOWN_DEF), DuelAction.Move(u, Place.Zone(c.owner, ZoneKind.SPELL, 4), CardPosition.FACE_DOWN_ATK, "set"), DuelAction.Move(u, Place.Zone(c.owner, ZoneKind.MONSTER, 4), CardPosition.FACE_DOWN_DEF, "set"), DuelAction.Move(u, Place.Pile(c.owner, PileKind.HAND), how = "return"),
                DuelAction.Move(u, Place.Pile(c.owner, PileKind.HAND), how = "search"), DuelAction.Move(u, Place.Pile(c.owner, PileKind.DECK, Place.TOP), how = "return"), DuelAction.Move(u, Place.Pile(c.owner, PileKind.DECK, Place.BOTTOM), how = "return"), DuelAction.Move(u, Place.Pile(c.owner, PileKind.EXTRA), how = "return"),
                DuelAction.Move(u, Place.Pile(c.owner, PileKind.BANISHED), CardPosition.FACE_DOWN_ATK, "banish"), DuelAction.Target(viewer, null, listOf(u)), DuelAction.Target(1 - viewer, u, emptyList()), DuelAction.Reveal(1 - viewer, listOf(u), 1 - viewer), DuelAction.Ping(viewer, DuelAction.PING_WAIT, u), DuelAction.Attack(c.owner, u, null),
                DuelAction.Counter(u, 1), DuelAction.Keep(u),
            )
        }

    private fun after(s: DuelState, a: DuelAction): DuelState? = runCatching { (DuelRules.apply(s, a, null) as? Outcome.Ok)?.state }.getOrNull()

    /** Two cards' effects, one with names and one without: what a Shortcut's entry calls the effect it used. */
    private val scripts = listOf(
        CardScript(T.WYRM, name = "Made-up Wyrm", effects = listOf(Effect("e1", "Search", Kind.IGNITION), Effect("e2", kind = Kind.IGNITION), Effect("e2", "Never this", Kind.IGNITION))),
        CardScript(T.MAGE, name = "Made-up Mage", effects = listOf(Effect("e7", kind = Kind.IGNITION), Effect("e2", "Return", Kind.IGNITION))),
    )

    /** What the log says of [a] to each viewer: null for the table's own, both seats; after it if it is made, else before. */
    private fun said(s: DuelState, a: DuelAction, book: ScriptBook = ScriptBook.EMPTY, fx: FxTag? = null, by: Int? = 1): JsonElement {
        val next = after(s, a) ?: s
        val each = listOf(null, 0, 1).map { viewer -> T.or { JsonPrimitive(DuelWords.say(s, next, DuelEntry(3, 0L, by, 0, a, fx = fx), viewer, T.catalog, book)) } }
        return each.distinct().singleOrNull() ?: JsonArray(each)
    }

    private fun actionTexts(list: List<DuelAction>) = JsonArray(list.map { JsonPrimitive(actionText(it)) })

    private fun sayCase(t: ParityTables.Table, whole: Boolean): ParityCase {
        val list = sayings(t, whole)
        val tagged = listOf(FxTag(1, "e1", FxTag.ACTIVATE, 1, "abc"), FxTag(1, "e2", FxTag.RESOLVE, 1, "abc", verified = true), FxTag(77_777, "e1", FxTag.ACTIVATE, 1, "abc"), FxTag(1, "x", FxTag.ACTIVATE, 1, "abc"), FxTag(1, FxTag.PROC, FxTag.ACTIVATE, 1, "abc"), FxTag(1, FxTag.RULE, FxTag.ACTIVATE, 1, "abc"), FxTag(ParityTables.uid(1, 5), "e2", FxTag.ACTIVATE, 1, "abc"))
        val book = ScriptBook.all(scripts)
        return ParityCase("said at ${t.name}", buildJsonObject {
            put("op", "say"); t.json(this); put("catalog", T.catalogJson()); put("actions", actionTexts(list)); put("tags", JsonArray(tagged.map { JsonPrimitive(DuelCodec.json.encodeToString(FxTag.serializer(), it)) })); put("scripts", T.words(scripts.map { FxCodec.encode(it) }))
        }, buildJsonObject {
            put("said", JsonArray(list.map { said(t.state, it) }))
            put("tagged", JsonArray(tagged.flatMap { fx -> listOf(DuelAction.ChainResolve, DuelAction.Draw(0)).map { said(t.state, it, fx = fx) } }))
            put("booked", JsonArray(tagged.map { fx -> said(t.state, DuelAction.ChainResolve, book, fx) }))
            put("nobody", JsonArray(list.filterIndexed { i, _ -> i % 7 == 0 }.map { said(t.state, it, by = null) }))
            put("opening", JsonArray(list.filterIsInstance<DuelAction.OpeningRoll>().map { a -> JsonPrimitive(DuelWords.opening(t.state, after(t.state, a) ?: t.state, a)) }))
        })
    }

    /** The log's words to [viewer] of what it cannot see, and what the same seat at the table's twin is told otherwise. */
    private fun sayTwin(t: ParityTables.Table, viewer: Int): ParityCase {
        val list = blind(t, viewer)
        val twin = t.twin(viewer)
        fun ask(s: DuelState, a: DuelAction) = T.or { JsonPrimitive(DuelWords.say(s, after(s, a) ?: s, DuelEntry(3, 0L, 1, 0, a), viewer, T.catalog)) }
        val same = list.map { ask(t.state, it) }
        return ParityCase("said to seat $viewer at ${t.name} and at its twin", buildJsonObject {
            put("op", "twin"); t.json(this); put("catalog", T.catalogJson()); put("seat", viewer); put("actions", actionTexts(list)); put("twin", headerText(twin.header))
        }, buildJsonObject { list.forEachIndexed { i, a -> val b = ask(twin.state, a); if (b != same[i]) put(i.toString(), JsonArray(listOf(same[i], b))) } })
    }

    // ---- duel-complete --------------------------------------------------------------------------------------------

    private fun suggestionJson(x: DuelComplete.Suggestion): JsonElement = JsonPrimitive("${x.kind.name} ${x.from} ${x.insert} | ${x.label}")

    private val histories = listOf("Summon wyrm", "ab", "s h1 m3; bp", "draw", "s h1 m3", "S H2 M4", "draw", "  ", "attack m1 om1", "b gy1", "s h1", "summon wyrm to m3", "zz top", "g om1")

    private fun complete(): ParityLane = ParityLane(
        "duel-complete",
        "DuelComplete.suggest, apply, reach",
        buildList {
            val attacks = L.starts.filter { it.startsWith("a") || it.startsWith("m1") || it.startsWith("t") || it.length < 2 }
            for ((n, t) in listOf(T.battle, T.chain, T.bare, T.solo, T.full, T.opening, T.stranger).withIndex()) add(completeCase(t, listOf(0 to L.starts.filterIndexed { i, _ -> i % 5 == n % 5 } + (if (t === T.battle) attacks else listOf("", "s ", "e ")))))
            add(completeCase(T.main, listOf(0 to L.starts, 1 to L.starts.filterIndexed { i, _ -> i % 4 == 0 })))
            add(completeCase(T.crowd, listOf(0 to L.starts, 1 to L.starts.filterIndexed { i, _ -> i % 4 == 2 })))
            add(completeCase(T.leak, listOf(0 to L.starts, 1 to L.starts), twin = true))
            add(completeCase(T.leakBattle, listOf(0 to attacks), twin = true))
            add(completeCase(T.leakTheirs, listOf(1 to attacks), twin = true))
            for ((t, list) in ParityFound.completed.groupBy { it.table }) add(completeCase(t, list.map { it.seat to emptyList() }, twin = t === T.leak, "completed where a mistake turned on it", list.map { it.lines }))
            addAll(stirred("complete") { t, seat, lines -> completeCase(t, listOf(seat to lines)) })
            addAll(astray("complete") { t, seat, lines -> completeCase(t, listOf(seat to lines), twin = true) })
            for (t in listOf(T.leak, T.crowd, T.bare, T.solo, T.full)) add(atTable("every card in reach at ${t.name}", t, (0..1).map { seat -> Ask("reach", seat, listOf(JsonNull)) { s, _ -> T.ints(DuelComplete.reach(s, seat, T.catalog, t.secret)) } }, twin = t === T.leak))
            val taken = listOf(
                DuelComplete.Suggestion("m3", "M3", DuelComplete.Kind.ZONE, 5), DuelComplete.Suggestion("draw 2", "draw 2", DuelComplete.Kind.HISTORY), DuelComplete.Suggestion("bp", "Battle Phase", DuelComplete.Kind.PHASE, 0), DuelComplete.Suggestion("om1", "x", DuelComplete.Kind.CARD, 2),
                DuelComplete.Suggestion("no response", "x", DuelComplete.Kind.CUE, 0), DuelComplete.Suggestion("ogy", "x", DuelComplete.Kind.QUERY, 99), DuelComplete.Suggestion("s", "x", DuelComplete.Kind.VERB, -1), DuelComplete.Suggestion("s", "x", DuelComplete.Kind.VERB, 7),
            )
            val lines = L.carets + listOf("" to 0, "s h1 m" to 6, "s h1 m rest" to 6, "a b" to 1, "s h1 m3" to 6, "\ud83d\ude00 m" to 4, "s h1  m3" to 5)
            add(ParityCase("a suggestion taken", buildJsonObject { put("op", "apply"); put("lines", JsonArray(lines.map { JsonArray(listOf(JsonPrimitive(it.first), JsonPrimitive(it.second))) })); put("taken", JsonArray(taken.map { JsonArray(listOf(JsonPrimitive(it.insert), JsonPrimitive(it.label), JsonPrimitive(it.kind.name), JsonPrimitive(it.from))) })) }, JsonArray(lines.map { (l, c) -> JsonArray(taken.map { x -> T.or { DuelComplete.apply(l, c, x).let { JsonPrimitive("${it.second} ${it.first}") } } }) })))
        },
    )

    private fun completeCase(t: ParityTables.Table, asks: List<Pair<Int, List<String>>>, twin: Boolean = false, what: String = "completed", carets: List<List<Pair<String, Int>>> = emptyList()): ParityCase =
        atTable("${t.name}, $what", t, asks.mapIndexed { i, (seat, starts) ->
            val lines = starts.distinct().map { it to it.length } + (if (starts.size > 60) L.carets else emptyList()) + carets.getOrElse(i) { emptyList() }
            Ask("complete", seat, lines.map { JsonArray(listOf(JsonPrimitive(it.first), JsonPrimitive(it.second))) }, buildJsonObject { put("history", T.words(histories)) }) { s, line ->
                val (l, c) = (line as JsonArray).let { it[0].string to it[1].string.toInt() }
                val all = DuelComplete.suggest(l, c, s, seat, T.catalog, histories, t.secret, 60)
                // The rest are the same list cut: held as its length, unless it is no cut of it.
                val cuts = listOf(8, 2).map { DuelComplete.suggest(l, c, s, seat, T.catalog, histories, t.secret, it) }
                check(cuts.all { it == all.take(it.size) }) { l }
                JsonArray(listOf(JsonArray(all.map { suggestionJson(it) }), T.ints(cuts.map { it.size }), T.ints(listOf(DuelComplete.suggest(l, c, s, seat, T.catalog, emptyList(), t.secret).size))))
            }
        }, twin)

    // ---- duel-spotlight -------------------------------------------------------------------------------------------

    private fun rowJson(r: Spotlight.Row): JsonElement = buildJsonObject {
        put("kind", r.kind.name); put("words", why(r.words)); r.consequence?.let { put("consequence", why(it)) }; if (r.coords.isNotEmpty()) put("coords", r.coords); put("line", r.line)
        if (r.cursor != r.line.length) put("cursor", r.cursor); r.uid?.let { put("uid", it) }; r.number?.let { put("number", it) }; if (!r.makes) put("makes", false)
    }

    private fun viewJson(v: Spotlight.View): JsonElement = buildJsonObject {
        put("label", v.label); put("rows", JsonArray(v.rows.map { rowJson(it) })); v.answer?.let { put("answer", why(it)) }; v.problem?.let { put("problem", why(it)) }; put("preview", v.preview?.let { JsonPrimitive(it.ok) } ?: JsonNull)
        if (v.recent.isNotEmpty()) put("recent", T.words(v.recent)); if (v.tries.isNotEmpty()) put("tries", JsonArray(v.tries.map { rowJson(it) }))
        put("counts", T.ints(listOf(v.fixes.size, v.choosable.size, if (v.asks) 1 else 0)))
    }

    private val spotLines = listOf(
        "", "  ", "s h1 m3", "s h1 ", "s h1", "s ", "a m1 om1", "a m1 direct", "a e1 om1", "a e1 om2", "a m1 om2", "summon bloom joy", "summon ashen", "their field", "?m1", "?", "hand", "draw", "draw 2", "mill 2", "mill 2; draw", "s h1 m3; e h3 s2", "e h3 s2; bp; end", "s h1 m3; s h2 m3", "g os1", "t os1", "move os1 to os3", "bp", "end", "lp o -500", "lp -500; lp o =3", "undo", "read om1",
        "read os1", "open ogy", "no response", "u h1", "u h1; draw", "say hi", "lock no Tricks", "ruling pot: agreed", "o h1 m1", "g m1", "k h1 h2", "random oh to gy", "resolve", "counter m1 +2", "token m3", "coin", "dice", "f os1", "a s1", "a h4", "b ogy1", "attack", "attack mage", "attack mage with wyrm", "wyrm to", "qq", "zz zz", "?zz", "read zz", "p m1", "x e1", "h om1", "m1 to m5", "detach m1", "look 2", "excavate 1", "ss gy1 m4", "e h1 m2", "e h1 m2; a m1 om1", "stow", "concede", "note x", "shuffle", "negate", "clear", "swap",
    )

    private fun spotlight(): ParityLane = ParityLane(
        "duel-spotlight",
        "Spotlight view, asks, recent, remember, up, down, digitPicks, tries, battleLine, coords, consequence, sentence, seen; State typed; View fixes, choosable, asks",
        buildList {
            for ((n, t) in listOf(T.main, T.chain, T.bareLink, T.solo, T.full, T.bare, T.opening, T.stranger).withIndex()) add(viewCase(t, listOf(0 to if (n == 0) spotLines else spotLines.filterIndexed { i, _ -> i < 4 || i % 7 == n - 1 })))
            for (t in listOf(T.battle, T.crowd)) add(viewCase(t, listOf(0 to spotLines, 1 to spotLines.filterIndexed { i, _ -> i % 3 == 0 })))
            add(viewCase(T.leak, listOf(0 to spotLines, 1 to spotLines), twin = true))
            add(viewCase(T.leakBattle, listOf(0 to spotLines.filter { it.startsWith("a") || it.length < 3 }, 1 to listOf("", "s ")), twin = true))
            add(viewCase(T.leakTheirs, listOf(1 to spotLines.filter { it.startsWith("a") || it.length < 3 }), twin = true))
            for ((t, list) in ParityFound.viewed.groupBy { it.table }) add(viewCase(t, list.map { it.seat to emptyList() }, twin = t === T.leak || t === T.leakBattle, "shown where a mistake turned on it", list.map { it.lines }))
            addAll(stirred("view") { t, seat, lines -> viewCase(t, listOf(seat to lines)) })
            addAll(astray("view") { t, seat, lines -> viewCase(t, listOf(seat to lines), twin = true) })
            // What moves come to, asked of actions the line would never write too.
            for (t in listOf(T.battle, T.leakBattle, T.crowd, T.stranger)) {
                val lists = actionLists(t)
                add(atTable("${t.name}, its moves read", t, (0..1).map { seat ->
                    Ask("moves", seat, lists.map { actionTexts(it) }) { s, line ->
                        val list = (line as JsonArray).map { DuelCodec.json.decodeFromString(DuelAction.serializer(), it.string) }
                        JsonArray(listOf(JsonPrimitive(Spotlight.coords(list, s, seat, t.secret)), T.or { text(Spotlight.consequence(list, s, seat, T.catalog)) }, JsonPrimitive(Spotlight.sentence(list, "=", s, seat, T.catalog))))
                    }
                }, twin = t === T.leakBattle))
            }
            add(battles())
            add(boxes())
            val asksOf = listOf("", "?", " ? ", "?x", "hand", "their hand", "draw", "m1", "hand;", "lp", "chain", "what", "read m1", "the turn", "zz?", "draw?", "draw? ", "zz", "s h1 m3?", "?draw", "bp; end?")
            add(atTable("whether a line asks", T.main, listOf(Ask("asks", 0, strings(asksOf)) { s, line -> JsonArray(listOf(JsonPrimitive(Spotlight.asks(line.string)), JsonPrimitive(Spotlight.asks(line.string, DuelCommand.preview(line.string, s, 0, T.catalog))))) })))
            val pressed = listOf("summon ashen" to 12, "s h1 m" to 6, "s oh" to 4, "s oh " to 5, "lp -" to 4, "lp -1" to 5, "lp o" to 4, "" to 0, "summon bloom joy" to 3, "summon m" to 8, "summon mm" to 9, "s e" to 3, "s fz" to 4, "s gy" to 4, "s ogy" to 5, "x ex" to 4, "x dk" to 4, "x ban" to 5, "draw " to 5, "draw 1" to 6, "look" to 4, "#" to 1, "g #" to 3, "summon h" to -1, "summon h" to 99, "counter wyrm +" to 14, "lp =" to 4, "lp /" to 4, "wyrm 1" to 6, "O" to 1, "M" to 1, "s h1;m" to 6, "token" to 5, "mill" to 4, "lp" to 2, "life" to 4) + ParityFound.pressed
            add(ParityCase("a digit picks", buildJsonObject { put("op", "digits"); put("lines", JsonArray(pressed.map { JsonArray(listOf(JsonPrimitive(it.first), JsonPrimitive(it.second))) })) }, JsonArray(pressed.map { (l, c) -> JsonPrimitive((0..3).flatMap { fixes -> (0..4).map { d -> if (Spotlight.digitPicks(l, c, d, fixes)) '1' else '0' } }.joinToString("")) })))
        },
    )

    private fun viewCase(t: ParityTables.Table, asks: List<Pair<Int, List<String>>>, twin: Boolean = false, what: String = "shown", carets: List<List<Pair<String, Int>>> = emptyList()): ParityCase {
        val battle = if (t === T.battle || t === T.crowd || t === T.leakBattle || t === T.leakTheirs) fought(1, 500, listOf(ParityTables.uid(1, 5))) else null
        return atTable("${t.name}, $what", t, asks.mapIndexed { i, (seat, typed) ->
            val lines = typed.map { it to it.length } + (if (typed.size > 60) L.carets.take(6) else emptyList()) + carets.getOrElse(i) { emptyList() }
            Ask("view", seat, lines.map { JsonArray(listOf(JsonPrimitive(it.first), JsonPrimitive(it.second))) }, buildJsonObject { put("history", T.words(histories)); battle?.let { put("battle", battleJson(it)) } }) { s, line ->
                val (l, c) = (line as JsonArray).let { it[0].string to it[1].string.toInt() }
                JsonArray(listOf(viewJson(Spotlight.view(l, c, s, seat, T.catalog, histories, t.secret, battle = battle)), T.ints(listOf(1, 9).map { Spotlight.view(l, c, s, seat, T.catalog, emptyList(), t.secret, it).rows.size })))
            }
        }, twin)
    }

    /** What a battle came to: who was hurt, by how much, and what died. The attack itself says nothing here. */
    private fun fought(damaged: Int?, damage: Int, destroyed: List<Int>) = BattleOutcome(Attack(0, ParityTables.uid(0, 5), ParityTables.uid(1, 5)), damaged, damage, destroyed)

    private fun battleJson(o: BattleOutcome): JsonElement = JsonArray(listOf(int(o.damaged), JsonPrimitive(o.damage), T.ints(o.destroyed), T.ints(listOf(o.attack.seat, o.attack.attacker, o.attack.target ?: 0))))

    private fun actionLists(t: ParityTables.Table): List<List<DuelAction>> {
        val s = t.state
        val field = s.onField()
        return buildList {
            for (a in field) { for (b in field.filter { s.cards.getValue(it).controller != s.cards.getValue(a).controller && s.placeOf(it).let { p -> p is Place.Zone && p.kind != ZoneKind.SPELL } }) add(listOf(DuelAction.Attack(s.cards.getValue(a).controller, a, b))); add(listOf(DuelAction.Attack(s.cards.getValue(a).controller, a, null))) }
            for (u in (field + s.seats.flatMap { it.hand.take(2) + it.gy.take(1) + it.banished.take(2) + it.deck.take(1) + it.extra.take(1) }).distinct().filterIndexed { i, _ -> t !== T.crowd || i % 3 == 0 }) {
                add(listOf(DuelAction.Move(u, Place.Zone(s.cards.getValue(u).owner, ZoneKind.MONSTER, 4), CardPosition.FACE_UP_ATK, "special"))); add(listOf(DuelAction.Move(u, Place.Pile(s.cards.getValue(u).owner, PileKind.GY), how = "send"), DuelAction.Move(u, Place.Pile(s.cards.getValue(u).owner, PileKind.DECK, Place.TOP))))
                add(listOf(DuelAction.Position(u, CardPosition.FACE_UP_ATK))); add(listOf(DuelAction.ChainAdd(0, u))); add(listOf(DuelAction.Target(0, u, listOf(field.first())))); add(listOf(DuelAction.Target(1, null, listOf(u)))); add(listOf(DuelAction.Target(1, u, listOf(field.last(), u)))); add(listOf(DuelAction.Attack(s.cards.getValue(u).controller, u, null))); add(listOf(DuelAction.Move(u, Place.Under(field.first())))); add(listOf(DuelAction.Counter(u, 1)))
            }
            // A monster just come attacks: weighed on the table it stands on.
            val foe = field.firstOrNull { s.cards.getValue(it).controller == 1 && s.placeOf(it).let { p -> p is Place.Zone && p.kind == ZoneKind.MONSTER } }
            for (u in s.seats[0].hand.take(3)) for (i in 0..4) if (s.at(Place.Zone(0, ZoneKind.MONSTER, i)) == null) add(listOf(DuelAction.Move(u, Place.Zone(0, ZoneKind.MONSTER, i), CardPosition.FACE_UP_ATK, "special"), DuelAction.Attack(0, u, foe)))
            add(emptyList()); add(listOf(DuelAction.Draw(0))); add(listOf(DuelAction.EndTurn, DuelAction.Draw(0))); add(listOf(DuelAction.Token(0, Place.Zone(0, ZoneKind.MONSTER, 3)))); add(listOf(DuelAction.Phase(DuelPhase.MAIN2))); add(listOf(DuelAction.Pick(0, Place.Pile(0, PileKind.GY), Place.Pile(1, PileKind.HAND)))); add(listOf(DuelAction.Pick(0, Place.Pile(0, PileKind.DECK, Place.BOTTOM), null, field.take(2), 2)))
            add(listOf(DuelAction.Reveal(0, field.take(2)))); add(listOf(DuelAction.Lp(1, -500))); add(listOf(DuelAction.Move(field.first(), Place.Void))); add(listOf(DuelAction.ChainAdd(0, null))); add(listOf(DuelAction.Target(0, null, emptyList()))); add(listOf(DuelAction.Attack(0, 77_777, null))); add(listOf(DuelAction.Move(77_777, Place.Void))); add(listOf(DuelAction.ChainResolve)); add(listOf(DuelAction.Draw(0), DuelAction.Move(field.last(), Place.Pile(0, PileKind.HAND))))
        }
    }

    private fun battles(): ParityCase {
        val t = T.crowd
        val field = t.state.onField()
        val list = listOf(fought(1, 500, listOf(ParityTables.uid(1, 5))), fought(0, 700, emptyList()), fought(null, 0, field.take(2)), fought(null, 0, emptyList()), fought(1, 0, listOf(ParityTables.uid(0, 5))), fought(0, 3, field), fought(1, 9, listOf(77_777)), fought(1, 9, listOf(ParityTables.uid(0, 0), ParityTables.uid(0, 5))))
        return atTable("a battle as typed words", t, listOf(Ask("battle", 0, list.map { battleJson(it) }) { s, line ->
            val o = (line as JsonArray).let { l -> fought(l[0].let { if (it is JsonNull) null else it.string.toInt() }, l[1].string.toInt(), (l[2] as JsonArray).map { it.string.toInt() }) }
            JsonArray((0..1).map { seat -> JsonArray(listOf(text(Spotlight.battleLine(s, o, seat, t.secret)), JsonArray(Spotlight.tries(s, seat, T.catalog, t.secret, battle = o).map { rowJson(it) }), T.ints(listOf(0, 1, 9).map { Spotlight.tries(s, seat, T.catalog, t.secret, it, o).size }))) })
        }))
    }

    /** The box walked by keys: what is typed, up, down, each with so many rows, from each kind of box. */
    private fun boxes(): ParityCase {
        val history = listOf("draw", "bp", "s h2 m3", "bp", "  ")
        val steps = listOf("up 0", "up 1", "up 1", "up 1", "up 1", "up 1", "down 1", "down 1", "down 1", "down 1", "down 1", "down 1", "down 3", "down 3", "down 3", "down 3", "up 3", "up 3", "up 3", "type 3 s h1", "down 3", "down 3", "down 3", "down 2", "up 2", "up 2", "up 0", "down 0", "type 99 ab", "type -1 ab", "type 0 ", "type 2   ", "up 0", "type 4 draw", "up 0", "up 5", "down 5")
        val starts = listOf(Spotlight.State(), Spotlight.State("s h1"), Spotlight.State("x", 0, 2, Spotlight.Mode.HEARD, "ex", "an answer", null, "a problem", 4), Spotlight.State(mode = Spotlight.Mode.LISTENING), Spotlight.State("draw", 4, 0, Spotlight.Mode.ANSWER, null, "Your hand: nothing."), Spotlight.State("", 0, -1, Spotlight.Mode.HEARD, "um"), Spotlight.State("bp", 2, 0, Spotlight.Mode.TYPING, null, null, 1))
        fun state(s: Spotlight.State): JsonElement = JsonArray(listOf(JsonPrimitive(s.text), JsonPrimitive(s.cursor), JsonPrimitive(s.chosen), JsonPrimitive(s.mode.name), text(s.heard), text(s.answer), int(s.historyAt), text(s.problem), int(s.shownAt)))
        val lines = listOf("a", " a ", "", "  ", "draw", "a", "b") + List(60) { "line ${it % 57}" }
        return ParityCase("the box by keys", buildJsonObject { put("op", "box"); put("history", T.words(history)); put("steps", T.words(steps)); put("starts", JsonArray(starts.map { state(it) })); put("lines", T.words(lines)) }, buildJsonObject {
            for ((name, past) in listOf("walked" to history, "with no history" to emptyList())) put(name, JsonArray(starts.map { start ->
                var s = start
                JsonArray(steps.map { step ->
                    val (what, n) = step.split(' ', limit = 3)
                    s = when (what) { "up" -> Spotlight.up(s, n.toInt(), past); "down" -> Spotlight.down(s, n.toInt(), past); else -> s.typed(step.split(' ', limit = 3)[2], n.toInt()) }
                    state(s)
                })
            }))
            var kept = emptyList<String>()
            put("kept", JsonArray(lines.map { kept = Spotlight.remember(kept, it); T.ints(listOf(kept.size)) } + listOf(T.words(kept))))
            put("recent", JsonArray(listOf(0, 1, 3, 99).map { T.words(Spotlight.recent(history, it)) })); put("recent of three", T.words(Spotlight.recent(kept)))
            put("words", T.words(listOf(Spotlight.DO, Spotlight.ASK))); put("sizes", T.ints(listOf(Spotlight.MOST, Spotlight.HISTORY)))
            put("fresh", JsonArray(listOf("", "s h1", " ").map { state(Spotlight.State(it)) }))
            put("reopened", JsonArray(starts.map { s -> JsonArray(Spotlight.Mode.entries.map { state(Spotlight.reopened(s, it)) }) }))
            put("a hand's words", T.words(listOf(true, false).flatMap { listOf(HandWords.read(it), HandWords.roll(it, null), HandWords.roll(it, "Shift R")) } + listOf(0, 1, 2, 21).map(HandWords::steps)))
        })
    }

    // ---- duel-speech ----------------------------------------------------------------------------------------------

    private fun spokenJson(p: DuelSpeech.Spoken): JsonElement = when (p) {
        is DuelSpeech.Spoken.Command -> JsonPrimitive("does ${p.line}")
        DuelSpeech.Spoken.Confirm -> JsonPrimitive("confirms")
        DuelSpeech.Spoken.Cancel -> JsonPrimitive("cancels")
        DuelSpeech.Spoken.Undo -> JsonPrimitive("undoes")
        is DuelSpeech.Spoken.Cue -> JsonPrimitive("cues ${p.cue.name}")
        is DuelSpeech.Spoken.Query -> buildJsonObject { put("kind", p.kind.name); queryJson(p.query).forEach { (k, v) -> put(k, v) } }
        is DuelSpeech.Spoken.ToAi -> JsonPrimitive("tells Ai ${p.text}")
        is DuelSpeech.Spoken.Unknown -> JsonPrimitive("is unknown ${p.text}")
    }

    /** Said short, cut off or with its number missing: what each rule asks for more than the words before it. */
    private val cutShort = listOf(
        "go 1st", "I'll go 1st", "I will go 1st", "we'll go second", "well go second", "ill go second", "I will go second", "let me go second",
        "let me go 2nd", "go 2nd", "I'll go 2", "I will go first, and then draw", "lp minus", "life points minus a lot", "minus", "plus", "lp plus",
        "counter m1 plus", "take damage", "lose life points", "gain life points", "gain", "set their life points to", "set their lp to zero",
        "their lp -", "my lp +", "deal damage to them", "do two hundred points", "inflict 300 points of damage", "what is our life points",
        "whats the lp", "how many life points", "what are their life points", "card in my hand", "card number of their hand", "hand card number 2",
        "their hand number 3", "my hand 1", "the 3 monster", "their 2 spell zone", "my 4 trap slot", "their monster number 2", "my s 2", "their h 1",
        "their graveyard", "my graveyard", "their banished cards", "my banished pile", "my extra deck", "their extra deck", "their field spell zone",
        "my field zone", "banish face down", "banish  face down", "set face down", "with attack m1", "with m1 attack", "m1 attack", "m1 attack ",
        "attack using m1", "attack om1 using", "attack om1 using m1 using m2", "respond with", "draw cards", "draw one card", "draw a card",
        "change position of", "change battle position of ", "change to attack", "switch to defense position", "switch m1 to defense", "check",
        "look at", "inspect", "read chain", "the chain", "read the chain", "uhm summon h1 to m3", "ummm draw", "umm draw", "erm draw",
        "well and so draw", "so well then draw", "go ahead and", "hey ok ai", "okay ai what now", "ok hey ai draw", "hey ai", "ai", "ai,",
        "ai draw, then pass", "one hundred and", "a hundred and five", "hundred", "thousand", "two thousand and", "lp twenty hundred", "; draw ;",
        "draw ;", "?", "m1?", "x", "m", "draw and then", "and then draw", "draw then then pass", "draw after that pass", "the other player's hand",
        "his monster 2", "her graveyard", "opponents hand", "my opponents hand", "theirs", "no hand", "yes and",
    )

    private fun speech(): ParityLane = ParityLane(
        "duel-speech",
        "DuelSpeech normalize, classify, hints, COMMANDS, WORDS",
        buildList {
            val said = (L.said + cutShort + ParitySaid.all + DuelSpeech.WORDS + ParityFound.heard + L.names.take(60) + L.coordinates.filterIndexed { i, _ -> i % 5 == 0 }).distinct()
            add(ParityCase("heard, in the line's language", buildJsonObject { put("op", "normalize"); put("heard", T.words(said)) }, T.words(said.map { DuelSpeech.normalize(it) })))
            add(ParityCase("the words a voice begins a line with", buildJsonObject { put("op", "words") }, buildJsonObject { put("commands", T.words(DuelSpeech.COMMAND_HEADS)); put("words", T.words(DuelSpeech.WORDS)) }))
            fun sorted(t: ParityTables.Table, seat: Int, lines: List<String>) = Ask("classify", seat, strings(lines)) { s, line ->
                val alone = spokenJson(DuelSpeech.classify(line.string, s, seat, T.catalog, false, t.secret))
                val ai = spokenJson(DuelSpeech.classify(line.string, s, seat, T.catalog, true, t.secret))
                if (alone == ai) alone else JsonArray(listOf(alone, ai))
            }
            addAll(stirred("classify") { t, seat, lines -> atTable(t.name, t, listOf(sorted(t, seat, lines), sorted(t, seat, lines.map { DuelSpeech.normalize(it) }.distinct()))) })
            for ((i, heard) in ParityStir.texts("duel normalize", seeds, pieces).chunked(20).withIndex()) add(ParityCase("heard, shaken $i", buildJsonObject { put("op", "normalize"); put("heard", T.words(heard)) }, T.words(heard.map { DuelSpeech.normalize(it) })))
            // The transcriber's hint ends in the game's own list of words, real cards' among them: held by its digest, and
            // the part before that list as it is.
            fun hinted(t: ParityTables.Table, seat: Int) = Ask("hints", seat, hintSizes.map { JsonPrimitive(it) }) { s, line -> held(DuelSpeech.hints(s, seat, T.catalog, line.string.toInt())) }
            val sayable = said.map { DuelSpeech.normalize(it) }.distinct()
            for ((n, t) in listOf(T.main, T.crowd, T.chain, T.solo, T.opening, T.bare, T.stranger).withIndex()) add(atTable("${t.name}, spoken at", t, listOf(sorted(t, 0, if (n == 0) sayable else sayable.filterIndexed { i, _ -> i % 6 == n - 1 }), hinted(t, 0), hinted(t, 1)) + (if (n == 0) listOf(sorted(t, 1, sayable.filterIndexed { i, _ -> i % 3 == 0 })) else emptyList())))
            for ((t, seat) in listOf(T.main to 0, T.leak to 1, T.crowd to 0, T.solo to 0)) add(atTable("${t.name}, read as it is", t, listOf(sorted(t, seat, ParityFound.classified + (if (t === T.main) ParityFound.heard else emptyList()))), twin = t === T.leak))
            add(atTable("${T.leak.name}, spoken at", T.leak, listOf(sorted(T.leak, 0, L.prying.filterIndexed { i, _ -> i % 2 == 0 }), sorted(T.leak, 1, L.prying.filterIndexed { i, _ -> i % 2 == 1 }), hinted(T.leak, 0), hinted(T.leak, 1)), twin = true))
        },
    )

    // ---- duel-typed -----------------------------------------------------------------------------------------------

    private val whole: List<Pair<String, Int>> = listOf(
        "draw 5" to 0, "d 5" to 1, "m1" to 0, "s h1 m3" to 0, "e h3 s2" to 0, "a h2" to 0, "chain ashen" to 1, "resolve" to 0, "res" to 0, "say ready; are you" to 1, "ep; end" to 0,
        "draw" to 1, "m1" to 1, "e h1 m1" to 1, "bp" to 0, "accept" to 1, "decline" to 0, "end" to 1,
        "draw" to 0, "m1; s h1 m2; bp; a m2 direct" to 0, "lp o -3000" to 0, "a m3 om1" to 0, "g om1" to 0, "coin" to 0, "dice" to 1, "end" to 0,
        "draw" to 1, "m1" to 1, "summon dusk mage to m1" to 1, "set fens" to 1, "token sheep atk 5 their m5" to 1, "lock Made-up only until chain" to 1, "counter m1 +2 lap" to 1, "t om3 with m1" to 1, "end" to 1,
        "draw" to 0, "m1" to 0, "s h2 m1" to 0, "random h1 to gy" to 0, "bp" to 0, "a m3 om1" to 0, "lp o -500; g om1" to 0, "a m2 direct; lp o -3000" to 0, "m1 attacks directly" to 0, "lp o -3000" to 0, "note a made-up win" to 0,
    )

    private fun typed(): ParityLane = ParityLane(
        "duel-typed",
        "DuelCommand.preview and parse, DuelGame.act and DuelWords.say, line by line through a whole duel; every row of DuelCoverage typed; Spotlight.view of the same lines",
        buildList {
            for ((name, header, lines) in listOf(
                Triple("a duel won by typing alone", T.header(), whole),
                Triple("a duel from the roll", T.header(opening = true, hand = 5), listOf("roll" to 0, "roll" to 1, "roll" to 0, "roll" to 1, "first" to 0, "first" to 1, "go second" to 0, "sp" to 0, "m1" to 0, "sp" to 1, "accept" to 0, "accept" to 1, "random oh to gy" to 0, "discard random" to 1, "mill 2" to 0, "excavate 3" to 1, "k h1 h2" to 0, "ks h1" to 0, "concede" to 1)),
            )) {
                var g = DuelGame.of(DuelRecord(header))
                val answers = lines.map { (line, seat) ->
                    val shown = previewJson(DuelCommand.preview(line, g.state, seat, T.catalog, header.seed))
                    val p = DuelCommand.parse(line, g.state, seat, T.catalog, header.seed)
                    val parts = when (p) { is Parsed.Actions -> listOf(p.actions); is Parsed.Many -> p.parts.map { it.actions }; else -> emptyList() }
                    val from = g.entries.size
                    val problems = parts.map { actions -> g.act(actions, seat, at = from.toLong()).let { r -> g = r.game; text(r.problem) } }
                    buildJsonObject {
                        put("shown", shown); put("problems", JsonArray(problems))
                        put("entries", JsonArray(g.entries.drop(minOf(from, g.entries.size)).map { ParityDuel.out(kotlinx.serialization.json.Json.parseToJsonElement(DuelCodec.json.encodeToString(DuelEntry.serializer(), it))) }))
                        put("said", JsonArray((minOf(from, g.entries.size) until g.entries.size).map { k -> JsonPrimitive(DuelWords.say(g.stateAt(k), g.stateAt(k + 1), g.entries[k], 1 - seat, T.catalog)) }))
                    }
                }
                add(ParityCase(name, buildJsonObject { put("op", "duel"); put("header", headerText(header)); put("catalog", T.catalogJson()); put("lines", JsonArray(lines.map { JsonArray(listOf(JsonPrimitive(it.first), JsonPrimitive(it.second))) })) }, buildJsonObject {
                    put("answers", JsonArray(answers)); put("record", ParityJson.sha256(DuelCodec.encode(g.record()).encodeToByteArray())); put("lp", T.ints(g.state.seats.map { it.lp }))
                }))
            }
            // Every gesture's typed form, on a table that has what it needs.
            val rows = DuelCoverage.ROWS.groupBy { it.needs }
            for ((needs, list) in rows) {
                val t = when (needs) { DuelCoverage.NEEDS_CHAIN -> T.chain; DuelCoverage.NEEDS_PROPOSAL -> T.proposal; DuelCoverage.NEEDS_OPENING -> T.opening; DuelCoverage.NEEDS_CHOICE -> T.rolled; else -> T.battle }
                val seat = if (needs == DuelCoverage.NEEDS_CHOICE) 1 else 0
                add(atTable("every gesture typed${if (needs.isEmpty()) "" else ", needing a $needs"}", t, listOf(Ask("parse", seat, strings(list.map { it.typed })) { s, line -> parsedJson(DuelCommand.parse(line.string, s, seat, T.catalog, t.secret)) })))
            }
        },
    )
}

package com.kaiharimoto.mastertool.core.ai.playbook

import com.kaiharimoto.mastertool.core.ai.course.CardMentions
import com.kaiharimoto.mastertool.core.ai.vision.NameMatch

/**
 * A playbook line read as the cards the engine knows (wave 1, 2026-11, the engine bridge): its needs and steps by passcode,
 * each step's verb where its words say one plainly, and its end board as cards and where each ends. What cannot be read is
 * said ([Read.unread]) and never guessed: a check stands on what the entry says, so an entry read loosely would prove words
 * it does not hold.
 *
 * **The end board's grammar**, which the tool's description teaches: clauses parted by `;`, `+`, `.` or a new line; in each,
 * card names (found as [CardMentions] finds them, whole names, longest first) and where they end — "on the field" (a
 * monster's default), "in GY", "in hand", "banished", "set" / "face-down" — after the cards it is about ("Mirrorjade, Albion
 * on the field") or before them ("set Pond Wall", "GY: Aluber"); a count before a card ("2 Pond Sage", "two …") or "x2"
 * after it. A clause with any other word — "2 negates", "with 2 materials", "a set card" — is unread: the board says more
 * than the check could hold it to.
 */
object LineRead {
    /** What a step's words say is done with its card, when they say one thing plainly. */
    enum class Verb(val words: String) {
        NORMAL_SUMMON("Normal Summon"), SET("Set"), LINK("Link Summon"), SYNCHRO("Synchro Summon"), XYZ("Xyz Summon"),
        RITUAL("Ritual Summon"), FUSION("Fusion Summon"),

        /** "Activate": an effect of the card activated — never the card only arriving somewhere. */
        ACTIVATE("activation"),
    }

    /** Where a card of the end board is. */
    enum class Where(val words: String) { FIELD("on the field"), SET("set"), GY("in the GY"), HAND("in hand"), BANISHED("banished") }

    /** A step read: its card (canonical passcode) and its verb, null when the words name none or more than one. */
    data class StepRead(val card: Int, val verb: Verb?)

    /** At least [n] of [card] [where] at the turn's end. */
    data class BoardCard(val card: Int, val where: Where, val n: Int = 1)

    /**
     * The line read. [unread]: the words it could not read (a name that is no card, a clause of the board). [outside]: cards
     * the entry names that this deck does not hold, with where ("needs", "step 3").
     */
    data class Read(
        val needs: List<Int>,
        val steps: List<StepRead>,
        val board: List<BoardCard>,
        val unread: List<String>,
        val outside: List<Pair<String, String>>,
        /** Spell and Trap steps that only Set the card, at the line's end: read as part of the board ([Where.SET]). */
        val setAtEnd: Int = 0,
    )

    /**
     * [p] read against the deck's cards [deck] (canonical passcode to printed name, Main and Extra Deck), [byName] for any
     * card's canonical passcode by its exact name (the pool), [monster] whether a card is a monster.
     */
    fun read(p: Play, deck: Map<Int, String>, byName: (String) -> Int?, monster: (Int) -> Boolean): Read {
        val unread = ArrayList<String>()
        val outside = ArrayList<Pair<String, String>>()
        val byNorm = HashMap<String, Int>()
        deck.forEach { (code, name) -> byNorm.getOrPut(NameMatch.normal(name)) { code } }
        // The deck's own card first: the same name is the deck's printing, whatever the pool lists first.
        fun card(name: String, where: String): Int? {
            val n = name.trim()
            if (n.isEmpty()) return null
            byNorm[NameMatch.normal(n)]?.let { return it }
            val code = byName(n)
            if (code == null) unread += "“$n” is no card's name" else outside += n to where
            return null
        }
        val needs = p.needs.mapNotNull { card(it, "needs") }
        val read = p.steps.mapIndexedNotNull { i, s -> card(s.card, "step ${i + 1}")?.let { c -> c to s } }
        // A Spell or Trap only Set at the line's end is a rule at the turn's end, not a move: read as the board (a Set
        // mid-line is no move the engine makes, so it is unread).
        var tail = read.size
        while (tail > 0 && !monster(read[tail - 1].first) && verb(read[tail - 1].second.action) == Verb.SET) tail--
        val steps = read.take(tail).mapIndexed { i, (c, s) ->
            val v = verb(s.action)
            if (v == Verb.SET && !monster(c)) unread += "step ${i + 1}: a Spell or Trap is Set only at the turn's end — say it in end_board"
            StepRead(c, v)
        }
        val sets = read.drop(tail).groupingBy { it.first }.eachCount()
        // A Set step and the board's own "set" are one card said twice, never two copies: the larger count stands.
        val board = merge(board(p.endBoard, deck, monster, unread)).toMutableList()
        sets.forEach { (c, n) ->
            val i = board.indexOfFirst { it.card == c && it.where == Where.SET }
            if (i >= 0) board[i] = board[i].copy(n = maxOf(board[i].n, n)) else board += BoardCard(c, Where.SET, n)
        }
        return Read(needs, steps, board, unread, outside, setAtEnd = read.size - tail)
    }

    /** The verb [action] names plainly; null for none or more than one. A monster's Set is a Normal Set, a Spell's or Trap's a rule. */
    fun verb(action: String): Verb? {
        val a = " " + NameMatch.normal(action) + " "
        val found = LinkedHashSet<Verb>()
        if (" normal summon" in a || " tribute summon" in a) found += Verb.NORMAL_SUMMON
        if (" link summon" in a) found += Verb.LINK
        if (" synchro summon" in a) found += Verb.SYNCHRO
        if (" xyz summon" in a) found += Verb.XYZ
        if (" ritual summon" in a) found += Verb.RITUAL
        if (" fusion summon" in a) found += Verb.FUSION
        if (" activat" in a) found += Verb.ACTIVATE
        // "Set" only where it is the step's whole doing: "set it", "normal set", "set face-down", or the words begin with it.
        if (a.startsWith(" set ") || " normal set " in a || " set it " in a || " set face down " in a) found += Verb.SET
        return found.singleOrNull()
    }

    /** The same card in the same place, said twice, is that many copies. */
    private fun merge(cards: List<BoardCard>): List<BoardCard> =
        cards.groupBy { it.card to it.where }.map { (k, v) -> BoardCard(k.first, k.second, v.sumOf { it.n }) }

    // ---- the end board ------------------------------------------------------------------------------------------

    private class Word(val text: String, val from: Int, val to: Int, val hardBefore: Boolean, val softBefore: Boolean)

    private sealed interface Tok {
        /** A class, not a data class: two mentions of one card are two tokens, each with its own count and place. */
        class Card(val card: Int, var n: Int? = null) : Tok
        data class Place(val where: Where) : Tok
        data class Count(val n: Int, val after: Boolean) : Tok
        data object Sep : Tok
        data class Other(val word: String) : Tok
    }

    /** What ends a clause: and the Mapper's "·" between places ("Field: A, B · GY: C", `MapperWords.cards`), so its lines read. */
    private const val HARD = ";+.\n!?·•|"
    private const val SOFT = ",&"

    private val PLACES = mapOf(
        "field" to Where.FIELD, "board" to Where.FIELD, "emz" to Where.FIELD,
        "gy" to Where.GY, "graveyard" to Where.GY, "grave" to Where.GY,
        "hand" to Where.HAND,
        "banished" to Where.BANISHED,
        "set" to Where.SET, "facedown" to Where.SET,
        "faceup" to Where.FIELD,
    )

    /** Words that say nothing a check could miss: articles, the prepositions of a place, and a count's "copies of". */
    private val FILLER = setOf("on", "in", "the", "your", "my", "own", "its", "to", "a", "an", "also", "both", "still", "of", "copy", "copies")

    /** "x2" or "2x": a count after its card. */
    private val TIMES = Regex("x[1-9]|[1-9]x")

    private val NUMBERS = mapOf("one" to 1, "two" to 2, "three" to 3, "four" to 4, "five" to 5)

    /** [text] read as cards and places; every clause it cannot read whole goes to [unread]. */
    private fun board(text: String, deck: Map<Int, String>, monster: (Int) -> Boolean, unread: MutableList<String>): List<BoardCard> {
        val words = words(text)
        if (words.isEmpty()) return emptyList()
        // Which cards it names, as CardMentions reads names; then where each stands, longest first.
        val named = CardMentions.find(text, deck.values)
        val codeOf = HashMap<String, Int>()
        deck.forEach { (code, name) -> codeOf.getOrPut(name) { code } }
        val tokensOf = named.associateWith { n -> words(n).map { it.text } }.filterValues { it.isNotEmpty() }
        val byFirst = tokensOf.entries.groupBy { it.value[0] }.mapValues { (_, v) -> v.sortedByDescending { it.value.size } }
        val out = ArrayList<BoardCard>()
        var clause = ArrayList<Tok>()
        var clauseFrom = words[0].from
        var clauseTo = words[0].to
        fun close() {
            if (clause.isNotEmpty()) out += clause(clause, monster, text.substring(clauseFrom, clauseTo).trim(), unread)
            clause = ArrayList()
        }
        var i = 0
        while (i < words.size) {
            val w = words[i]
            if (w.hardBefore && i > 0) {
                close()
                clauseFrom = w.from
            }
            if (w.softBefore && i > 0) clause += Tok.Sep
            val match = byFirst[w.text]?.firstOrNull { e -> i + e.value.size <= words.size && e.value.indices.all { k -> words[i + k].text == e.value[k] } }
            if (match != null) {
                clause += Tok.Card(codeOf.getValue(match.key))
                clauseTo = words[i + match.value.size - 1].to
                i += match.value.size
                continue
            }
            clauseTo = w.to
            val next = words.getOrNull(i + 1)?.takeIf { !it.hardBefore && !it.softBefore }?.text
            val third = words.getOrNull(i + 2)?.takeIf { !it.hardBefore && !it.softBefore }?.text
            when {
                w.text == "face" && (next == "down" || next == "up") -> {
                    clause += Tok.Place(if (next == "down") Where.SET else Where.FIELD); i += 2; continue
                }
                w.text == "extra" && next == "monster" && (third == "zone" || third == "zones") -> { clause += Tok.Place(Where.FIELD); i += 3; continue }
                w.text == "monster" && (next == "zone" || next == "zones") -> { clause += Tok.Place(Where.FIELD); i += 2; continue }
                w.text in PLACES -> clause += Tok.Place(PLACES.getValue(w.text))
                w.text == "and" || w.text == "plus" -> clause += Tok.Sep
                w.text in FILLER -> {}
                w.text in NUMBERS -> clause += Tok.Count(NUMBERS.getValue(w.text), after = false)
                w.text.all { it.isDigit() } && w.text.length <= 2 -> clause += Tok.Count(w.text.toInt(), after = false)
                TIMES.matches(w.text) -> clause += Tok.Count(w.text.filter { it.isDigit() }.toInt(), after = true)
                else -> clause += Tok.Other(w.text)
            }
            i++
        }
        close()
        return out
    }

    /** One clause's cards with where each is, or none and the clause in [unread]. */
    private fun clause(toks: List<Tok>, monster: (Int) -> Boolean, words: String, unread: MutableList<String>): List<BoardCard> {
        fun refuse(why: String): List<BoardCard> {
            unread += "“$words”: $why"
            return emptyList()
        }
        if (toks.all { it == Tok.Sep }) return emptyList()
        toks.filterIsInstance<Tok.Other>().takeIf { it.isNotEmpty() }?.let { o -> return refuse("not read: ${o.joinToString(" ") { it.word }}") }
        // A count belongs to the card right after it ("2 Pond Sage"), or right before it when it is "x2".
        toks.forEachIndexed { k, t ->
            if (t !is Tok.Count) return@forEachIndexed
            val target = if (t.after) toks.getOrNull(k - 1) else toks.getOrNull(k + 1)
            if (target !is Tok.Card || target.n != null) return refuse("a number that counts no card")
            target.n = t.n
        }
        val cards = toks.filterIsInstance<Tok.Card>()
        if (cards.isEmpty()) return refuse("it names no card of the deck")
        // Each place is about the cards right before it (back to the last place), or — when none stands right before it —
        // the cards right after it (up to the next place). A card given two places is not read.
        val places = HashMap<Tok.Card, MutableSet<Where>>()
        toks.forEachIndexed { k, t ->
            if (t !is Tok.Place) return@forEachIndexed
            val before = toks.getOrNull(k - 1)
            val after = toks.getOrNull(k + 1)
            val run = when {
                before is Tok.Card || (before is Tok.Count && before.after) ->
                    toks.subList(0, k).asReversed().takeWhile { it !is Tok.Place }.filterIsInstance<Tok.Card>()
                after is Tok.Card || (after is Tok.Count && !after.after) ->
                    toks.subList(k + 1, toks.size).takeWhile { it !is Tok.Place }.filterIsInstance<Tok.Card>()
                else -> return refuse("“${t.where.words}” is about no card")
            }
            run.forEach { c -> places.getOrPut(c) { LinkedHashSet() } += t.where }
        }
        val out = ArrayList<BoardCard>()
        for (c in cards) {
            val at = places[c].orEmpty()
            val where = when {
                at.size > 1 -> return refuse("a card with two places (${at.joinToString(" and ") { it.words }}): give each card its own")
                at.size == 1 -> at.single()
                monster(c.card) -> Where.FIELD
                else -> return refuse("a Spell or Trap with no place: say on the field, set, in GY, in hand or banished")
            }
            out += BoardCard(c.card, where, c.n ?: 1)
        }
        return out
    }

    /** [s]'s words, lowercase letters and digits as [CardMentions] reads them, each with what parts it from the one before. */
    private fun words(s: String): List<Word> {
        val out = ArrayList<Word>()
        var hard = false
        var soft = false
        var i = 0
        while (i < s.length) {
            val c = s[i]
            if (c.isLetterOrDigit()) {
                val from = i
                while (i < s.length && s[i].isLetterOrDigit()) i++
                out += Word(s.substring(from, i).lowercase(), from, i, hard, soft)
                hard = false
                soft = false
                continue
            }
            if (c in HARD) hard = true
            if (c in SOFT) soft = true
            i++
        }
        return out
    }
}

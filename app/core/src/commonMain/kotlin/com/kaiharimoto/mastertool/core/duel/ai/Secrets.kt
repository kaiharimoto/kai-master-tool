package com.kaiharimoto.mastertool.core.duel.ai

import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelSight
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.nameOf

/**
 * Ai's own secrets kept out of what it writes where its opponent reads (1.0.81, kai: "it said explicitly
 * 'I drew X'. Private information should be in thinking and not shown unless I want to see it"). The
 * names of Ai's cards the person's seat cannot see — its hand, its Deck, its set cards, a face-down Extra
 * Deck — are put as "a card", unless a card of that name lies open to both seats (a face-up copy, one
 * revealed): one only the person sees, in their own hand, would tell them Ai holds it too, and tell Ai
 * they do. Judged through the person's seat's own eyes, whatever the hot-seat shows. The prompt asks
 * Ai not to say them; this is the guard for when it does.
 *
 * From 1.0.86 it also knows the names players actually say — "Ash Blossom", "Droll", "Nibiru" for
 * "Ash Blossom & Joyous Spring", "Droll & Lock Bird", "Nibiru, the Primal Being" ([shortNames]) — and it
 * guards Ai's questions and their answers in the log's foot too ([options], [answer]).
 */
object Secrets {
    data class Redacted(val text: String, val hidden: List<String>) {
        val changed: Boolean get() = hidden.isNotEmpty()
    }

    fun redact(text: String, s: DuelState, opponent: Int, aiSeat: Int, catalog: DuelCatalog): Redacted {
        if (s.solo || opponent == aiSeat) return Redacted(text, emptyList())
        return redactor(s, opponent, aiSeat, catalog).once(text)
    }

    /** The names to keep out: Ai's hidden cards' full names, then the short names players say for them. */
    fun names(s: DuelState, opponent: Int, aiSeat: Int, catalog: DuelCatalog): List<String> {
        if (s.solo || opponent == aiSeat) return emptyList()
        fun known(uid: Int) = DuelSight.sees(s, uid, aiSeat)
        val seen = s.cards.values.filter { known(it.uid) && DuelSight.sees(s, it.uid, opponent) }.map { catalog.nameOf(it).lowercase() }.toSet()
        val secret = s.cards.values
            .filter { it.owner == aiSeat || it.controller == aiSeat }
            .filter { !it.token && !DuelSight.sees(s, it.uid, opponent) }
            .map { catalog.nameOf(it) }
            .filter { it.length >= 3 && !it.startsWith("#") && it.lowercase() !in seen }
            .distinct()
            // Longer names first, so a name inside a longer one is not cut out of it.
            .sortedByDescending { it.length }
        // Of the cards Ai's seat knows: what it says is cut the same whatever the other seat hides.
        val everyName = s.cards.values.filter { !it.token && (it.owner == aiSeat || known(it.uid)) }.map { catalog.nameOf(it) }.distinct()
        val short = shortNames(secret, seen, everyName).filter { it !in secret }
        return secret + short.sortedByDescending { it.length }
    }

    /** The names of the cards [opponent] sees. */
    fun seen(s: DuelState, opponent: Int, catalog: DuelCatalog): List<String> =
        s.cards.values.filter { DuelSight.sees(s, it.uid, opponent) }.map { catalog.nameOf(it) }.distinct()

    /**
     * Those of [seen] that hold one of the hidden [names]: they are passed over whole, for with a hidden name cut out of it a card
     * everyone reads would say which card that is. A hidden name itself, seen by the other seat alone, is no such one.
     */
    fun over(names: List<String>, seen: List<String>): List<String> =
        seen.filter { v -> names.none { it.equals(v, ignoreCase = true) } && names.any { v.contains(it, ignoreCase = true) && pattern(it).containsMatchIn(v) } }

    /** The pattern that finds [name] in Ai's words: a whole name, one or more of it, any case, with the `[[…]]` round it if it has one. */
    private fun pattern(name: String): Regex =
        Regex("(\\[\\[)?(?<![\\p{L}\\p{N}])" + Regex.escape(name) + "(?:e?s)?(?![\\p{L}\\p{N}])(\\]\\])?", RegexOption.IGNORE_CASE)

    /** The pattern that finds [name] and nothing round it. */
    private fun whole(name: String): Regex = Regex("(?<![\\p{L}\\p{N}])" + Regex.escape(name) + "(?![\\p{L}\\p{N}])", RegexOption.IGNORE_CASE)

    /** A [Redactor] for the table as it stands: what [redact] does, with the names read once. */
    fun redactor(s: DuelState, opponent: Int, aiSeat: Int, catalog: DuelCatalog): Redactor {
        val names = names(s, opponent, aiSeat, catalog)
        return Redactor(names, if (names.isEmpty()) names else over(names, seen(s, opponent, catalog)))
    }

    /**
     * [redact] for one list of [names] (1.0.92): each name's pattern compiled once, and each text redacted once and kept,
     * so the log's every line of Ai's is not read again on every move. The same words out as [redact], name for name.
     * One thread's (the page's), as the log is. The names of [over] stand as they are written ([Secrets.over]).
     */
    class Redactor(val names: List<String>, val over: List<String> = emptyList()) {
        /** What is looked for, in its turn: a hidden name, or, with none, one to pass over, just before the first hidden one it holds. */
        private val steps: List<Pair<String?, Regex>> by lazy {
            var left = over.sortedByDescending { it.length }
            names.flatMap { name ->
                val hidden = pattern(name)
                val (here, later) = left.partition { hidden.containsMatchIn(it) }
                left = later
                here.map { null to whole(it) } + (name to hidden)
            }
        }
        private val kept = HashMap<String, Redacted>()

        /** [text] with the names put as "a card": kept, for text that will be asked after again (a turn of the log). */
        fun redact(text: String): Redacted {
            if (names.isEmpty()) return Redacted(text, emptyList())
            kept[text]?.let { return it }
            val r = once(text)
            if (kept.size >= KEEP) kept.clear()
            kept[text] = r
            return r
        }

        /** [text] redacted and not kept: text that will never be asked after again (an answer still streaming in). */
        fun once(text: String): Redacted {
            if (names.isEmpty()) return Redacted(text, emptyList())
            var parts = listOf(Part(text, passed = false))
            val hidden = mutableListOf<String>()
            steps.forEach { (name, pattern) ->
                if (parts.none { !it.passed && pattern.containsMatchIn(it.text) }) return@forEach
                name?.let(hidden::add)
                parts = parts.flatMap { if (it.passed) listOf(it) else if (name == null) it.around(pattern) else listOf(Part(pattern.replace(it.text, "a card"), false)) }
            }
            return Redacted(parts.joinToString("") { it.text }, hidden)
        }

        /** Words still to be read, or a name [passed] over, which stands as it is. */
        private class Part(val text: String, val passed: Boolean) {
            fun around(pattern: Regex): List<Part> = buildList {
                var from = 0
                pattern.findAll(text).forEach { m ->
                    add(Part(text.substring(from, m.range.first), false))
                    add(Part(m.value, true))
                    from = m.range.last + 1
                }
                add(Part(text.substring(from), false))
            }
        }

        /**
         * [text] as it stands while more of it comes, redacted: a name begun at its end waits until it is told whether it is one, so
         * the first words of a card's name are not read before the last ones make it a secret.
         */
        fun arriving(text: String): String {
            val begun = names + over
            val longest = begun.maxOfOrNull { it.length } ?: return text
            val from = (maxOf(0, text.length - longest)..<text.length).firstOrNull { at ->
                val left = text.length - at
                !wordy(text, at) && begun.any { it.length > left && it.regionMatches(0, text, at, left, ignoreCase = true) }
            }
            // "Foxe" is "Foxes" but for a letter: more than one of a card, one of them whole.
            val several = text.endsWith('e', ignoreCase = true) && names.any {
                val at = text.length - 1 - it.length
                at >= 0 && !wordy(text, at) && it.regionMatches(0, text, at, it.length, ignoreCase = true)
            }
            return once(if (from != null) text.substring(0, from).removeSuffix("[[") else if (several) text.dropLast(1) else text).text
        }

        /** A letter or a number stands before [at]. */
        private fun wordy(text: String, at: Int): Boolean {
            if (at == 0) return false
            val pair = at > 1 && text[at - 1].isLowSurrogate() && text[at - 2].isHighSurrogate()
            return WORDY.matches(text.substring(if (pair) at - 2 else at - 1, at))
        }

        private companion object {
            val WORDY = Regex("[\\p{L}\\p{N}]")

            /** Texts kept at most: a long conversation's turns, never an unbounded store. */
            const val KEEP = 512
        }
    }

    /**
     * The short names of [secret] players say: a name's head before " - ", " & ", ", " or " of the " — when
     * the head is two words or more, or one word of five letters or more that is not an everyday word
     * ([COMMON]). Never one a card the person can see goes by ([seen], lower case), and never the head of
     * two different cards on the table ([everyName]): that is an archetype ("Destiny HERO"), not a card.
     * Conservative on purpose — a word cut out of Ai's every sentence makes it unreadable.
     */
    fun shortNames(secret: List<String>, seen: Set<String>, everyName: List<String>): List<String> {
        val heads = everyName.groupBy { head(it)?.lowercase() }
        return secret.mapNotNull { name ->
            val h = head(name) ?: return@mapNotNull null
            val lower = h.lowercase()
            val words = h.split(' ').filter { it.isNotBlank() }
            val distinctive = words.size >= 2 || (h.count { it.isLetter() } >= 5 && lower !in COMMON)
            when {
                !distinctive -> null
                (heads[lower]?.size ?: 0) > 1 -> null
                seen.any { it == lower || wordRun(it, lower) } -> null
                else -> h
            }
        }.distinct()
    }

    /** The head of a card's name before its first separator, or null when it has none. */
    fun head(name: String): String? {
        val cut = SEPARATORS.mapNotNull { sep -> name.indexOf(sep, ignoreCase = true).takeIf { it > 0 } }.minOrNull() ?: return null
        return name.substring(0, cut).trim().takeIf { it.isNotEmpty() }
    }

    private fun wordRun(text: String, run: String): Boolean =
        Regex("(?<![\\p{L}\\p{N}])" + Regex.escape(run) + "(?![\\p{L}\\p{N}])").containsMatchIn(text)

    /** What a question's options show the person, and which option each stood for. */
    data class Options(val shown: List<String>, val stoodFor: Map<String, String>)

    /**
     * [options] as the person may read them: a hidden card's name put as "a card", numbered when two
     * would read the same ("a card (2)"), so the answer can still be told apart and handed back as Ai wrote
     * it ([answer]) — Ai knows its own cards.
     */
    fun options(options: List<String>, s: DuelState, opponent: Int, aiSeat: Int, catalog: DuelCatalog): Options {
        val redactor = redactor(s, opponent, aiSeat, catalog)
        val shown = ArrayList<String>()
        val stoodFor = LinkedHashMap<String, String>()
        options.forEach { o ->
            val r = if (redactor.names.isEmpty()) o else redactor.once(o).text
            var label = r
            var n = 2
            while (label in stoodFor) label = "$r (${n++})"
            shown += label
            stoodFor[label] = o
        }
        return Options(shown, stoodFor)
    }

    /** The person's answer, its picked options turned back into what Ai wrote; their own words as they are. */
    fun answer(answer: String, o: Options): String =
        answer.split("; ").joinToString("; ") { part -> o.stoodFor[part] ?: part }

    private val SEPARATORS = listOf(" - ", " & ", ", ", " of the ")

    /** Everyday words, and the game's own, that a one-word head must not be (it would be cut out of every sentence). */
    val COMMON: Set<String> = setOf(
        "about", "above", "after", "again", "against", "ancient", "angel", "attack", "battle", "beast", "black", "blade",
        "blast", "blaze", "blood", "bonds", "brave", "break", "burst", "chain", "chaos", "charge", "circle", "cosmic",
        "crystal", "curse", "cyber", "damage", "darkness", "death", "defense", "demon", "destiny", "destroy", "destruction",
        "divine", "double", "dragon", "dream", "earth", "effect", "elemental", "emperor", "empress", "eternal", "evil",
        "extra", "fairy", "field", "fiend", "final", "first", "flame", "force", "fusion", "galaxy", "ghost", "giant",
        "golden", "grand", "grave", "great", "guardian", "heart", "heavy", "hero", "holy", "infinite", "knight", "light",
        "little", "lord", "machine", "magic", "magical", "master", "mirror", "monster", "mystic", "mystical", "night",
        "normal", "number", "phantom", "phase", "power", "queen", "rescue", "return", "ritual", "royal", "sacred",
        "second", "shadow", "silent", "silver", "solemn", "special", "spell", "spirit", "storm", "summon", "super",
        "sword", "their", "there", "these", "third", "those", "thunder", "token", "tribute", "triple", "twilight",
        "ultimate", "under", "water", "where", "which", "white", "while", "witch", "world", "would", "zombie",
    )
}

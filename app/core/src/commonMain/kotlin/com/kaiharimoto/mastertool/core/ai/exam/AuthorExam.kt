package com.kaiharimoto.mastertool.core.ai.exam

import com.kaiharimoto.mastertool.core.ai.course.DbReplay
import com.kaiharimoto.mastertool.core.ai.course.ReplayStats
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.world.WorldStats
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/**
 * The exam (kai, 2026-10: "beat a human player from the guide"; mastery's measure): the replays a course held out — never
 * studied, never shown — become positions the guide's author really faced, and Ai is asked what it would play. Its answer
 * is graded against what the author did, by the app, card by card: whether its first play is the author's first, and how
 * much of the author's turn its plan holds. Taken again after more study, on the same positions, it says whether Ai
 * learned the deck or only read about it.
 *
 * A position is one of the author's turns: the duel so far as the author saw it — their own moves whole, the other
 * player's in the public words of the log alone — up to the turn's first real play, and (wave 1, 2026-11) the table there:
 * the author's hand as far as the record shows it, both fields, the graveyards and the life points ([ExamTable]).
 *
 * **The score that counts is the first play** ([Graded.first]). Every position has one, it is right or wrong, and two
 * sittings on the same positions pair on it, so a change is tested ([ExamPairs], exact McNemar) rather than read off two
 * percentages. The rest say how the turn went beside it: [Graded.recall] and [Graded.precision] stay for the sittings
 * before the hand was shown, but with the hand in view a plan that lists the hand holds every card the author played, so
 * recall no longer measures play; [Graded.order] (the order of the cards both played) and [Graded.heldBack] (the cards the
 * author kept, kept) do, and are left out where a position cannot ask them.
 */
object AuthorExam {
    data class Point(
        val replay: Int,
        val game: Int,
        val turn: Int,
        val author: String,
        val opponent: String?,
        /** The duel so far, as the author saw it. */
        val context: String,
        /** The author's plays this turn, in order: the answer key. */
        val target: List<DbReplay.Action>,
        /**
         * The author's hand as the turn's first play is made, as far as the record shows it; null when it cannot say (a
         * record read from its logs, or one without DuelingBook's card numbers). Its named cards are exactly those the
         * record shows played from the hand before any draw of theirs, or brought into it by a move it shows (a draw, a
         * search), each with the face the record showed somewhere in the game ([ExamTable]).
         */
        val hand: ExamTable.Hand? = null,
        /** Every card the author played this turn, each once in order — not only the first [TARGET] plays: what was kept is read against it. */
        val played: List<String> = emptyList(),
    ) {
        val id: String get() = "r$replay-g$game-t$turn"

        /**
         * The cards the author played this turn, each once, in the order first played: each play's own card, the first it
         * names (1.1.47: every name in the author's words was taken — "targeting \"Ash Blossom\"" put the other player's
         * card in the answer key).
         */
        val cards: List<String> get() = target.mapNotNull { it.cards.firstOrNull() }.distinctBy { norm(it) }
    }

    /** The author's plays a point grades: the first few of the turn. */
    const val TARGET = 6

    /** The duel so far, at most this long: its end kept, its start cut. */
    const val CONTEXT = 24_000

    /** Positions a run asks: the same ones every run (chosen by id), so runs compare. */
    const val MAX_POINTS = 40

    /**
     * Every turn of [author]'s in replay [n] ([r]) that plays a card: its position and its answer key. [raw], the document
     * [r] was read from, gives each position its table ([ExamTable]); without it the position says the hand is not shown.
     */
    fun points(n: Int, r: DbReplay, author: String, raw: String? = null): List<Point> {
        if (author !in r.players) return emptyList()
        val opponent = r.opponentOf(author)
        val table = ExamTable.of(raw, author)
        val out = ArrayList<Point>()
        for (g in r.games) {
            val earlier = r.games.filter { it.n < g.n }.joinToString("\n") { e ->
                "Game ${e.n}: " + (e.loser?.let { l -> if (l == author) "you lost" else "you won" } ?: "result not recorded") + (e.first?.let { f -> if (f == author) ", you went first" else ", you went second" } ?: "")
            }
            for ((k, t) in g.turns.withIndex()) {
                if (t.n < 1 || t.player != author) continue
                val plays = t.actions.withIndex().filter { (_, a) -> !a.chat && a.player == author && a.phase.isEmpty() && a.cards.isNotEmpty() && !drawn(a, author) && !aside(a, author) }
                if (plays.isEmpty()) continue
                val firstAt = plays.first().index
                val target = plays.map { it.value }.take(TARGET)
                val played = plays.mapNotNull { it.value.cards.firstOrNull() }.distinctBy { norm(it) }
                val before = g.turns.take(k) + DbReplay.Turn(t.n, t.player, t.actions.take(firstAt))
                // The table at the turn's first play, found by the play's place in the document (never by game and turn:
                // the converter numbers those by rules of its own).
                val seen = table?.at(plays.first().value.at)
                val context = buildString {
                    before.forEach { turn ->
                        appendLine(if (turn.n == 0) "Before the first turn:" else "Turn ${turn.n} — ${if (turn.player == author) "yours" else (opponent ?: turn.player)}:")
                        turn.actions.forEach { a -> line(a, author)?.let { appendLine("  $it") } }
                    }
                    // The table last, so a long duel cut from its start never loses it.
                    appendLine("Now: your turn ${t.n}.")
                    if (seen == null) {
                        appendLine("Your hand: the record does not show it; work it out from the duel so far.")
                    } else {
                        appendLine("Your hand: ${seen.hand.words()}.")
                        seen.lines.forEach { appendLine(it) }
                    }
                    append("What do you play?")
                }
                // Who and which game always stand at the top; a long duel loses its oldest moves, never them.
                val head = buildString {
                    appendLine("You are $author" + (opponent?.let { ", playing against $it" } ?: "") + ". Game ${g.n}" + (g.first?.let { f -> if (f == author) ", you went first." else ", you went second." } ?: "."))
                    if (earlier.isNotBlank()) appendLine(earlier)
                }
                out += Point(n, g.n, t.n, author, opponent, head + cut(context), target, seen?.hand, played)
            }
        }
        return out
    }

    /** One action as the author saw it; null for what they could not see at all. */
    private fun line(a: DbReplay.Action, author: String): String? {
        val mine = a.player == author
        return when {
            a.chat -> "${if (mine) "You" else a.player} said: “${a.words.replace('\n', ' ')}”"
            mine -> "You: " + a.words.ifBlank { a.play }
            a.public.isNotBlank() -> "${a.player}: ${a.public}"
            a.play.isNotBlank() -> "${a.player}: ${a.play}"
            else -> null
        }?.replace('\n', ' ')
    }

    /**
     * A draw, which is never a play: the play's own name ("Draw card"), or its words starting with "Drew", the player's
     * name before it or not (1.1.47: "kai drew …" was taken as the turn's first play, and its card as the answer).
     */
    private fun drawn(a: DbReplay.Action, author: String): Boolean =
        DRAW_PLAY.containsMatchIn(a.play) || DRAWN.containsMatchIn(a.words.removePrefix(author).trimStart())

    /**
     * A play that is not the author playing a card of their own, so never asked or graded: a card targeted (often the other
     * player's), a reveal, a declaration, a coin, a die, life points, thinking, and an attack — whose card may be the
     * monster attacked. Known by DuelingBook's name for the play, or by its words where the log was read instead.
     */
    private fun aside(a: DbReplay.Action, author: String): Boolean =
        ASIDE_PLAY.containsMatchIn(a.play.trim()) || ASIDE_WORDS.containsMatchIn(a.words.removePrefix(author).trimStart())

    private val ASIDE_PLAY = Regex(
        """^(?:target(?:ed)?\b|reveal|declare|(?:flip|toss)?\s*coin\b|(?:roll\s+)?(?:die|dice)\b|life\s*points\b|thinking\b|attack(?:\s+directly)?\b)""",
        RegexOption.IGNORE_CASE,
    )
    private val ASIDE_WORDS = Regex(
        """^(?:target(?:s|ed)?\b|reveal(?:s|ed)?\b|declare(?:s|d)?\b|flip(?:s|ped)\s+a\s+coin|toss(?:es|ed)\s+a\s+coin|roll(?:s|ed)\s+a\s+die|attack(?:s|ed)?\b)""",
        RegexOption.IGNORE_CASE,
    )

    private val DRAW_PLAY = Regex("""^draw\b""", RegexOption.IGNORE_CASE)
    private val DRAWN = Regex("""^(drew|draws?)\b""", RegexOption.IGNORE_CASE)

    private fun cut(text: String): String = if (text.length <= CONTEXT) text else "(earlier moves left out)\n" + text.takeLast(CONTEXT)

    /** The points a run asks, at most [max]: the same ones every time, spread by their id. */
    fun pick(points: List<Point>, max: Int = MAX_POINTS): List<Point> =
        points.sortedBy { fnv(it.id) }.take(max).sortedWith(compareBy({ it.replay }, { it.game }, { it.turn }))

    private fun fnv(s: String): Long {
        var h = 0x811c9dc5.toInt()
        s.forEach { c -> h = (h xor c.code) * 0x01000193 }
        return h.toLong() and 0xffffffffL
    }

    /**
     * [answer] (the cards Ai would play, in order) graded against the author's [target] cards. With the author's [hand] as the
     * position showed it (its named cards) and every card they [played] this turn, the order and what was kept are graded too.
     */
    fun grade(target: List<String>, answer: List<String>, hand: List<String>? = null, played: List<String> = target): Graded {
        val t = clean(target)
        val all = clean(answer)
        val a = all.take(TARGET + 2)
        if (t.isEmpty()) return Graded(false, 0.0, 0.0)
        val hit = a.count { it in t }
        val turn = clean(played).ifEmpty { t }
        return Graded(a.firstOrNull() == t.first(), hit.toDouble() / t.size, if (a.isEmpty()) 0.0 else hit.toDouble() / a.size, order(turn, all), heldBack(hand, turn, all))
    }

    /**
     * How [ai] ordered the cards it and the [author] both played: of every two such cards, the share it put in the author's
     * order (Kendall's concordance). Null with fewer than two in common, where there is no order to agree on.
     */
    fun order(author: List<String>, ai: List<String>): Double? {
        val mine = clean(ai)
        val at = mine.withIndex().associate { it.value to it.index }
        val shared = clean(author).filter { it in at }
        if (shared.size < 2) return null
        var pairs = 0
        var same = 0
        for (i in shared.indices) for (j in i + 1 until shared.size) {
            pairs++
            if (at.getValue(shared[i]) < at.getValue(shared[j])) same++
        }
        return same.toDouble() / pairs
    }

    /**
     * Of the cards of the known [hand] the author did not play this turn ([played]), the share [ai] did not play either:
     * "held back correctly". Null when the hand is not known or the author played every card of it the record names — a
     * position with nothing kept cannot ask it — and when Ai named no card, which would keep everything by playing nothing.
     * Every card Ai names counts, not only its first few: a plan that empties the hand is charged for all of it.
     */
    fun heldBack(hand: List<String>?, played: List<String>, ai: List<String>): Double? {
        if (hand == null) return null
        val turn = clean(played).toSet()
        val mine = clean(ai).toSet()
        if (mine.isEmpty()) return null
        val kept = clean(hand).filter { it !in turn }
        if (kept.isEmpty()) return null
        return kept.count { it !in mine }.toDouble() / kept.size
    }

    private fun clean(cards: List<String>): List<String> = cards.map(::norm).filter { it.isNotBlank() }.distinct()

    /**
     * One answer's grade. [first] is the exam's score (see [AuthorExam]); [recall] and [precision] are the first exam's
     * measures, kept so its sittings read; [order] and [heldBack] are null where a position cannot ask them.
     */
    data class Graded(val first: Boolean, val recall: Double, val precision: Double, val order: Double? = null, val heldBack: Double? = null) {
        val f1: Double get() = if (recall + precision == 0.0) 0.0 else 2 * recall * precision / (recall + precision)
    }

    fun norm(s: String): String = s.lowercase().map { if (it.isLetterOrDigit()) it else ' ' }.joinToString("").split(' ').filter { it.isNotBlank() }.joinToString(" ")
}

/** One position's result. */
@Serializable
data class ExamAnswer(
    val id: String,
    val replay: Int,
    val game: Int,
    val turn: Int,
    /** The author's cards this turn, in order. */
    val target: List<String>,
    /** Ai's, in order. */
    val answer: List<String> = emptyList(),
    val first: Boolean = false,
    val recall: Double = 0.0,
    val precision: Double = 0.0,
    /** Ai's reason, in its words. */
    val why: String = "",
    /** It did not answer (the step ran out, the model failed): counted as wrong. */
    val missed: Boolean = false,
    /** The share of the cards both played that it put in the author's order; null with fewer than two in common (wave 1, 2026-11). */
    val order: Double? = null,
    /** Of the known hand's cards the author kept, the share it kept too; null where the hand was not shown or nothing was kept. */
    val heldBack: Double? = null,
    /** The hand the position showed, by name (the cards the record never shows left out); null where it showed none. */
    val hand: List<String>? = null,
)

/**
 * One sitting of the exam, with what Ai knew and how hard it thought, so runs compare. [version] is the exam it sat: 1 the
 * first, which never showed the hand; 2 (wave 1, 2026-11) shows it and grades the order and what was kept. Sittings of two
 * versions asked different questions and never mix ([ExamLog.resume], [ExamLog.compare]). [control] is the same positions
 * sat with nothing learned — no playbook, no guide — the measure study is held against.
 */
@Serializable
data class ExamRun(
    val at: Long,
    val deckId: String,
    /** The course whose held-out replays it asked (1.1.47): a deck studied from two courses keeps their sittings apart. */
    val course: String = "",
    val model: String = "",
    val effort: String = "",
    /** The playbook's entries and the guide's characters when it sat. */
    val playbook: Int = 0,
    val guide: Int = 0,
    val answers: List<ExamAnswer> = emptyList(),
    /** Which exam it sat: absent in every sitting before wave 1 (2026-11), which was the first. */
    val version: Int = FIRST,
    /** Sat with nothing learned: the control. */
    val control: Boolean = false,
) {
    val asked: Int get() = answers.size
    val firsts: Int get() = answers.count { it.first }
    val f1: Double get() = if (answers.isEmpty()) 0.0 else answers.sumOf { AuthorExam.Graded(it.first, it.recall, it.precision).f1 } / answers.size

    /** The mean of [ExamAnswer.heldBack] where a position asked it, with how many did; null where none did. */
    val heldBack: Pair<Double, Int>? get() = mean(answers.filter { !it.missed }.mapNotNull { it.heldBack })

    /** The mean of [ExamAnswer.order] where a position asked it, with how many did. */
    val order: Pair<Double, Int>? get() = mean(answers.filter { !it.missed }.mapNotNull { it.order })

    /**
     * The positions whose hand the record showed: said with every sitting of the exam that shows it, so a run of records
     * without DuelingBook's card numbers — where it measures what the first exam did — is seen, never silent.
     */
    val handShown: Int get() = answers.count { it.hand != null }

    /** The first-play agreement with its 80% range. */
    fun range(): Pair<Double, Double> = WorldStats.wilson(firsts, asked, 1.2816)

    fun words(): String {
        if (asked == 0) return (if (control) "The control asked no position." else "No position was asked.")
        val (lo, hi) = range()
        val firstPlay = "first play in $firsts of $asked turns (${pct(firsts.toDouble() / asked)}; 80% range ${pct(lo)}–${pct(hi)})"
        val head = if (control) "With nothing learned (the control), played the author's $firstPlay" else "Played the author's $firstPlay"
        if (version < SHOWS_HAND) return "$head; its plans held ${pct(answers.sumOf { it.recall } / asked)} of the author's cards."
        val more = listOfNotNull(
            "the record showed the hand in $handShown of $asked",
            heldBack?.let { (m, k) -> "kept ${pct(m)} of the cards the author kept in hand ($k turn${if (k == 1) "" else "s"})" },
            order?.let { (m, k) -> "put ${pct(m)} of the author's plays in their order ($k turn${if (k == 1) "" else "s"})" },
        )
        return head + (if (more.isEmpty()) "." else "; " + more.joinToString("; ") + ".")
    }

    companion object {
        /** The first exam (1.1.44–wave 1): the hand never shown, graded on the first play and the cards. */
        const val FIRST = 1

        /** Wave 1 (2026-11): the hand shown, graded on the first play, the order and what was kept. */
        const val SHOWS_HAND = 2

        /** The exam a new sitting sits. */
        const val VERSION = SHOWS_HAND

        /** What [version] was, in words. */
        fun versionWords(version: Int): String = when (version) {
            FIRST -> "the first exam, which never showed the hand"
            SHOWS_HAND -> "the exam that shows the hand"
            else -> "exam $version"
        }

        private fun mean(xs: List<Double>): Pair<Double, Int>? = if (xs.isEmpty()) null else xs.average() to xs.size
    }
}

object ExamLog {
    const val DIR = "exams"
    fun path(deckId: String): String = "$DIR/${AiMemory.safeId(deckId)}.json"

    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = false; prettyPrint = true }

    fun read(text: String?): List<ExamRun> = readOrNull(text).orEmpty()

    /** [read], telling a file that does not read (null) from an empty one: for whoever writes it back. */
    fun readOrNull(text: String?): List<ExamRun>? = if (text.isNullOrBlank()) emptyList() else
        runCatching { json.decodeFromString(ListSerializer(ExamRun.serializer()), text) }.getOrNull()

    fun write(runs: List<ExamRun>): String = json.encodeToString(ListSerializer(ExamRun.serializer()), runs)

    /**
     * A sitting not finished yet (1.1.46): every answer is kept as it is given, so a sitting the model's limit, the network
     * or the app closing stopped goes on from the next position, and is logged with the others only once it is whole.
     */
    fun sitting(deckId: String, course: String = "", control: Boolean = false): String = when {
        // The control keeps a sitting of its own (wave 1, 2026-11): never one file with the learned exam's.
        control -> "$DIR/${AiMemory.safeId(deckId)}${if (course.isBlank()) "" else "." + AiMemory.safeId(course)}.control.sitting.json"
        course.isBlank() -> oldSitting(deckId)
        else -> "$DIR/${AiMemory.safeId(deckId)}.${AiMemory.safeId(course)}.sitting.json"
    }

    /**
     * Where 1.1.46–1.1.47 kept a deck's unfinished sitting, one a deck, so two courses of one deck overwrote each other's.
     * Read when [sitting] for the course holds nothing: it is the course's whose id it carries, which [resume] checks.
     */
    fun oldSitting(deckId: String): String = "$DIR/${AiMemory.safeId(deckId)}.sitting.json"

    fun readSitting(text: String?): ExamRun? = if (text.isNullOrBlank()) null else
        runCatching { json.decodeFromString(ExamRun.serializer(), text) }.getOrNull()

    /** The sitting a course goes on from: its own file's ([text]), else the deck's old one's ([old], [oldSitting]). */
    fun readSitting(text: String?, old: String?): ExamRun? = readSitting(text) ?: readSitting(old)

    fun writeSitting(run: ExamRun): String = json.encodeToString(ExamRun.serializer(), run)

    /**
     * The answers of [sitting] a new sitting keeps: those to positions it still asks ([ids]), when it was sat with the
     * same [model] and [effort] — else none, and it begins again, so one sitting is never two models' answers. [version] and
     * [control], like [playbook] and [guide], are the new sitting's; left out, they are the old one's and not checked.
     */
    fun resume(
        sitting: ExamRun?,
        deckId: String,
        model: String,
        effort: String,
        ids: List<String>,
        course: String = "",
        playbook: Int = sitting?.playbook ?: 0,
        guide: Int = sitting?.guide ?: 0,
        version: Int = sitting?.version ?: ExamRun.VERSION,
        control: Boolean = sitting?.control ?: false,
    ): List<ExamAnswer> {
        if (sitting == null || afresh(sitting, deckId, model, effort, course, playbook, guide, version, control) != null) return emptyList()
        val asked = ids.toSet()
        return sitting.answers.filter { it.id in asked }.distinctBy { it.id }
    }

    /**
     * Why [sitting], found unfinished, is not gone on from, in words; null when it is (or there is none). The reasons
     * [resume] begins again for, said so the person knows the answers kept were set aside on purpose.
     */
    fun afresh(
        sitting: ExamRun?,
        deckId: String,
        model: String,
        effort: String,
        course: String = "",
        playbook: Int = sitting?.playbook ?: 0,
        guide: Int = sitting?.guide ?: 0,
        version: Int = sitting?.version ?: ExamRun.VERSION,
        control: Boolean = sitting?.control ?: false,
    ): String? {
        if (sitting == null) return null
        val kind = if (sitting.control) "control" else "sitting"
        return when {
            sitting.deckId != deckId -> "The $kind stopped before was another deck's: this one begins again."
            // Two versions asked different questions (wave 1, 2026-11): their answers never make one sitting.
            sitting.version != version ->
                "The $kind stopped before was ${ExamRun.versionWords(sitting.version)}, this is ${ExamRun.versionWords(version)}: it begins again."
            sitting.control != control -> if (sitting.control) "The sitting stopped before was the control: this one begins again." else "The sitting stopped before was not the control: this one begins again."
            sitting.model != model || sitting.effort != effort -> "The $kind stopped before was sat with another model or effort: it begins again."
            // Another course's positions share these ids; and what was learned since makes it another sitting (1.1.47).
            sitting.course != course -> "The $kind stopped before was another course's: this one begins again."
            sitting.playbook != playbook || sitting.guide != guide -> "More was learned since the $kind stopped: it begins again."
            else -> null
        }
    }

    /**
     * [run] beside the one before it, in words: what changed — counted on the positions both asked (1.1.47: as more
     * held-out replays are read the forty asked move, and two sittings on different positions do not compare), paired
     * and tested (wave 1, 2026-11: forty positions move ten points by chance, so a change is called only past noise,
     * [ExamPairs]). [other] is the latest sitting of the other kind — the control beside a learned sitting, the learned
     * beside a control — read on the positions both asked: whether what was learned shows at all.
     */
    fun compare(run: ExamRun, before: ExamRun?, other: ExamRun? = null): String = buildString {
        append(run.words())
        if (before != null && before.asked > 0) append(' ').append(since(run, before))
        if (other != null && other.asked > 0 && other.control != run.control) {
            val (learned, control) = if (run.control) other to run else run to other
            append(' ').append(versus(learned, control))
        }
    }

    /** [run] against [before], a sitting of the same kind. */
    private fun since(run: ExamRun, before: ExamRun): String {
        if (before.version != run.version) {
            return "Last time was ${ExamRun.versionWords(before.version)}, this is ${ExamRun.versionWords(run.version)}, so the two do not compare."
        }
        val pair = ExamPairs.of(before, run)
        if (pair.shared == 0) return "Last time asked other positions, so the two do not compare."
        val knew = if (run.control) "" else " (${before.playbook} playbook entries then, ${run.playbook} now)"
        val sat = if (before.model != run.model || before.effort != run.effort) {
            " Last time was sat with ${before.model.ifBlank { "another model" }} at ${before.effort.ifBlank { "its default" }} effort: some of the change is that."
        } else ""
        return "On the ${pair.shared} positions both asked: ${pct(pair.b)} now, ${pct(pair.a)} last time$knew — ${pair.call()}.$sat"
    }

    /** What was learned against nothing learned, on the positions both asked. */
    private fun versus(learned: ExamRun, control: ExamRun): String {
        if (learned.version != control.version) {
            return "The control was ${ExamRun.versionWords(control.version)} and the exam ${ExamRun.versionWords(learned.version)}, so the two do not compare."
        }
        val pair = ExamPairs.of(control, learned)
        if (pair.shared == 0) return "The control asked other positions, so the two do not compare."
        val sat = if (learned.model != control.model || learned.effort != control.effort) " The two were sat with different models or efforts." else ""
        return "Against the control on the ${pair.shared} positions both asked: ${pct(pair.b)} with what it learned, ${pct(pair.a)} with nothing — ${pair.call()}.$sat"
    }
}

private fun pct(x: Double): String = "${kotlin.math.round(x * 100).toInt()}%"

/** Who the exam is about, when the course does not say under which name its author plays. */
object ExamAuthor {
    /** The player in the most of [entries], only when ahead of every other: a tie is nobody (1.1.47). */
    fun lead(entries: List<ReplayStats.Entry>): String? {
        val counts = entries.flatMap { it.replay.players.distinct() }.groupingBy { it }.eachCount().entries.sortedByDescending { it.value }
        val top = counts.firstOrNull() ?: return null
        return if (counts.getOrNull(1)?.value == top.value) null else top.key
    }
}

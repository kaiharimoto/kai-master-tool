package com.kaiharimoto.mastertool.core.ai.style

import kotlin.math.sqrt

/**
 * How Ai writes (kai, 2026-12-08: the guide is to read "like a scientific paper or a textbook"; the writing should not "feel
 * overtly ai generated … eloquent and reading flow/rhythm should not be monotonous"; "this writing style should probably be a
 * part of the harness as well"). **One source**, in the app's own words, read by:
 *
 * - Ai's prompt, in every mode that has the full prompt ([inPrompt]): everything it writes at length — the reader's book, guide
 *   entries, playbook notes, session reports, long chat answers. A short reply stays short: style is not length. Chessy's voice
 *   (`ChessyVoice`) sits above it in the prompt and keeps its own rules; this is how long writing reads, not who is speaking.
 * - the book's prose pass (`claude/guide-textbook`), which reads [TEXT] and [measure], never a text of its own;
 * - the harness lab, as a variant axis: it is a `## ` section ([SECTION]), so an arm words it otherwise or leaves it out.
 *
 * It is about prose alone: it never touches a card's name, a number, a tool's input or the person's own words. Prompts are frozen
 * for a conversation, so a change here reaches the next conversation. Its [measure]s are reported beside kai's own pick ("reads
 * better" apart from "teaches better"), **never gates**: a style number is easy to game, and only a reader can say a page reads well.
 */
object WritingStyle {
    /** Raised when [TEXT] changes, so a measured result names the wording it was measured on. */
    const val VERSION = 2

    /** The prompt's heading for it: what a lab variant names to replace or remove it. */
    const val SECTION = "How you write at length"

    /** Whether a conversation in [mode] has it: every mode with the full prompt; the duel table's lean one has none. */
    fun inPrompt(mode: String): Boolean = mode != "duel"

    val TEXT: String = """
This is for what you write at length: a chapter, a guide entry, a playbook note, a report, a long answer. A short reply stays short; style is not length. Your voice above says who is speaking; this says how long writing reads.
Write for a player who will read every word, the way a good textbook is written: plainly, exactly, and with a pulse.
- Lead with the point, then the reason, then the example from this deck. A paragraph does one job.
- Vary the rhythm. Let a short sentence land after a long one; never three sentences of the same length and shape in a row. Open paragraphs differently.
- Be concrete: name the card, the turn, the zone, the count. "Ash on Arianna's search leaves you a Normal Summon short" teaches; "hand traps can be disruptive" does not.
- Join ideas by the logic between them — because, so, but, unless — never by filler such as Furthermore, Moreover, Additionally or "It is worth noting".
- Leave out the words that mark text as machine-made, and their kin: delve, tapestry, testament, landscape, game-changer, unlock, elevate, seamless, robust, crucial, pivotal, in conclusion, in summary, ultimately. No sentence that only restates the one before it; no closing line that sums up a section.
- A list of three only when there are three things. "Not X, but Y" at most once a chapter. A dash only where a comma will not do.
- Define a term the first time it appears, build from the simple case to the hard one, and show one worked case before the rule.
- Long is welcome when every sentence teaches; padding is not.
- Never change a card's name, a number, a tool's input or the person's own words for the sake of style.
""".trim()

    /** The section as the prompt holds it. */
    fun section(): String = "## $SECTION\n$TEXT"

    /** Phrases a reader takes for machine writing, matched whole and case-blind: counted, never refused. */
    val STOCK: List<String> = listOf(
        "delve", "delves", "delving", "tapestry", "testament", "landscape", "game-changer", "game changer", "unlock", "unlocks",
        "elevate", "elevates", "seamless", "seamlessly", "robust", "crucial", "pivotal", "in conclusion", "in summary", "ultimately",
        "it's worth noting", "it is worth noting", "navigate", "navigating", "embark", "realm", "intricate", "multifaceted",
        "a myriad of", "plays a vital role", "at the end of the day",
    )

    /** How a paragraph's last sentence opens when it only sums up what came before. */
    val SUMMING: List<String> = listOf("in short", "in summary", "to sum up", "overall", "all in all", "in the end", "ultimately", "in conclusion", "in essence", "simply put", "the bottom line")

    /** Connectives that open a sentence without carrying its logic. */
    val FILLER: List<String> = listOf("furthermore", "moreover", "additionally", "in addition", "notably", "importantly", "overall")

    /**
     * What a piece of prose does with its rhythm and its words: [paragraphs] as a reader meets them (a book's text blocks,
     * callouts, captions). Card names in `[[…]]` read as words; nothing is changed.
     */
    data class Measures(
        val words: Int,
        val sentences: Int,
        /** Mean words a sentence. */
        val meanLength: Double,
        /** How much sentence lengths vary: their standard deviation over their mean (0 is every sentence alike). */
        val spread: Double,
        /** The longest run of sentences each within three words of the one before: monotony, said in sentences. */
        val flatRun: Int,
        /** [STOCK] phrases, a thousand words, and which. */
        val stockPerK: Double,
        val stock: List<String>,
        /** Sentences opened by [FILLER], a thousand words. */
        val fillerPerK: Double,
        /** Dashes (— or –) between words, a thousand words. */
        val dashesPerK: Double,
        /** "Not X, but Y" patterns. */
        val notButs: Int,
        /** The share of paragraphs opened by the most common first word (0 with fewer than three paragraphs). */
        val openerRepeat: Double,
        /** Paragraphs whose last sentence opens by summing up ([SUMMING]): the closing line that restates. */
        val summaryEndings: Int = 0,
    )

    private val BRACKETS = Regex("""\[\[([^\]]+)]]""")
    private val MARKUP = Regex("""[*_`#>]+""")
    private val SENTENCE_END = Regex("""(?<=[.!?])\s+(?=[A-Z0-9“"‘'(\[])""")
    private val NOT_BUT = Regex("""\bnot\b[^.!?]{1,80}?,\s*but\b""", RegexOption.IGNORE_CASE)
    private val DASH = Regex("""\s[—–]\s|\w—\w""")

    fun measure(paragraphs: List<String>): Measures {
        val clean = paragraphs.map { p -> MARKUP.replace(BRACKETS.replace(p) { it.groupValues[1] }, "").trim() }.filter { it.isNotEmpty() }
        val byParagraph = clean.map { p -> p.split(SENTENCE_END).map { it.trim() }.filter { it.isNotEmpty() } }
        val sentences = byParagraph.flatten()
        val lengths = sentences.map { s -> s.split(Regex("\\s+")).count { it.any(Char::isLetterOrDigit) } }.filter { it > 0 }
        val words = clean.sumOf { p -> p.split(Regex("\\s+")).count { it.any(Char::isLetterOrDigit) } }
        val mean = if (lengths.isEmpty()) 0.0 else lengths.average()
        val sd = if (lengths.size < 2) 0.0 else sqrt(lengths.sumOf { (it - mean) * (it - mean) } / (lengths.size - 1))
        var run = if (lengths.isEmpty()) 0 else 1
        var best = run
        for (i in 1 until lengths.size) {
            run = if (kotlin.math.abs(lengths[i] - lengths[i - 1]) <= 3) run + 1 else 1
            best = maxOf(best, run)
        }
        val text = clean.joinToString("\n").lowercase()
        val stock = STOCK.flatMap { phrase -> Regex("""(?<![\w-])${Regex.escape(phrase)}(?![\w-])""").findAll(text).map { phrase }.toList() }
        val filler = sentences.count { s -> FILLER.any { f -> s.lowercase().startsWith("$f ") || s.lowercase().startsWith("$f,") } }
        val dashes = clean.sumOf { DASH.findAll(it).count() }
        val openers = clean.mapNotNull { p -> p.split(Regex("\\s+")).firstOrNull()?.lowercase()?.trim { !it.isLetterOrDigit() }?.takeIf { it.isNotEmpty() } }
        val repeat = if (openers.size < 3) 0.0 else openers.groupingBy { it }.eachCount().values.max().toDouble() / openers.size
        fun perK(n: Int) = if (words == 0) 0.0 else n * 1000.0 / words
        return Measures(
            words = words,
            sentences = lengths.size,
            meanLength = mean,
            spread = if (mean == 0.0) 0.0 else sd / mean,
            flatRun = best,
            stockPerK = perK(stock.size),
            stock = stock.distinct(),
            fillerPerK = perK(filler),
            dashesPerK = perK(dashes),
            notButs = clean.sumOf { NOT_BUT.findAll(it).count() },
            openerRepeat = repeat,
            summaryEndings = byParagraph.count { ss -> ss.size > 1 && ss.last().lowercase().let { last -> SUMMING.any { last.startsWith("$it ") || last.startsWith("$it,") } } },
        )
    }
}

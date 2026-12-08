package com.kaiharimoto.mastertool.core.ai.style

import kotlin.math.sqrt

/**
 * How Ai writes at length (kai, 2026-12-08: the guide is to read "like a scientific paper or a textbook", and the writing should
 * not "feel overtly ai generated … eloquent and reading flow/rhythm should not be monotonous"). **One source**, in the app's own
 * words: Ai's prompt reads it for what it writes at length ([MODES]), the harness lab edits it as a variant (it is a `## `
 * section, so a variant replaces or removes it), and the book's prose pass reads it too.
 *
 * It is about prose alone: it never touches a card's name, a number, a tool's input or the person's own words. Its [measure]s
 * are reported beside kai's own pick ("reads better" apart from "teaches better"), **never gates**: a style number is easy to
 * game, and only a reader can say a page reads well.
 */
object WritingStyle {
    /** Raised when [TEXT] changes, so a measured result names the wording it was measured on. */
    const val VERSION = 1

    /** The prompt's heading for it: what a lab variant names to replace or remove it. */
    const val SECTION = "How you write at length"

    /** The modes whose output is long prose for a reader: the reader's guide, and the guide's rewrite. */
    val MODES: Set<String> = setOf("write", "refactor")

    val TEXT: String = """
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
    )

    private val BRACKETS = Regex("""\[\[([^\]]+)]]""")
    private val MARKUP = Regex("""[*_`#>]+""")
    private val SENTENCE_END = Regex("""(?<=[.!?])\s+(?=[A-Z0-9“"‘'(\[])""")
    private val NOT_BUT = Regex("""\bnot\b[^.!?]{1,80}?,\s*but\b""", RegexOption.IGNORE_CASE)
    private val DASH = Regex("""\s[—–]\s|\w—\w""")

    fun measure(paragraphs: List<String>): Measures {
        val clean = paragraphs.map { p -> MARKUP.replace(BRACKETS.replace(p) { it.groupValues[1] }, "").trim() }.filter { it.isNotEmpty() }
        val sentences = clean.flatMap { p -> p.split(SENTENCE_END).map { it.trim() }.filter { it.isNotEmpty() } }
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
        )
    }
}

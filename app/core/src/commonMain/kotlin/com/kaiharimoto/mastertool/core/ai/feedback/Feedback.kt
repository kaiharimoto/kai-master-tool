package com.kaiharimoto.mastertool.core.ai.feedback

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * One-tap feedback (AUTONOMY §3, A1 and A14): the person's good, not good or not now on what the loop made — a crew's write,
 * a Heavy Swarm decision. Each tap is ground truth the loop is graded by, so it is **the person's alone**: the desk's own
 * controls and the phone's signed tap write it, and no tool, action or operator path does (`FeedbackLawTest`). Claude at
 * the desk reads it, never writes it — grading its own work would be A1.
 *
 * Kept in `<data>/ai/feedback.jsonl`, a line a tap, append-only, merged by id in sync ([merge]); the newest tap on a target
 * is the person's word on it ([latest]). Pure.
 */
@Serializable
data class Tap(
    /** Unique: the device's id, the time and a counter; the same tap read twice is one. */
    val id: String,
    val at: Long,
    /** What it is on: `crew:<conversation>/<n>` or `swarm:<campaign>/<n>` ([crew], [swarm]). */
    val target: String,
    /** [Feedback.GOOD], [Feedback.NOT_GOOD] or [Feedback.NOT_NOW]. */
    val kind: String,
    /** Where it was given: [Feedback.DESK], or `phone:<device>`. */
    val via: String = Feedback.DESK,
)

object Feedback {
    const val FILE = "feedback.jsonl"
    const val GOOD = "good"
    const val NOT_GOOD = "not_good"
    const val NOT_NOW = "not_now"
    val KINDS: Set<String> = setOf(GOOD, NOT_GOOD, NOT_NOW)
    const val DESK = "desk"

    /** With no tap for this many days, the loop is held to fixes and measurement (A14). */
    const val QUIET_DAYS = 7

    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = false }

    fun crew(conversation: String, n: Int): String = "crew:$conversation/$n"
    fun swarm(campaign: String, n: Int): String = "swarm:$campaign/$n"

    /** Whether [target] names something a tap may be on. */
    fun known(target: String): Boolean =
        listOf("crew:", "swarm:").any { target.startsWith(it) } && target.substringAfterLast('/').toIntOrNull()?.let { it > 0 } == true &&
            target.length <= 300 && target.none { it == '\n' || it == '\r' }

    /** A tap as its file's line. */
    fun line(t: Tap): String = json.encodeToString(Tap.serializer(), t)

    /** Every tap the text holds, a line each; a line that cannot be read, or of a kind or target not known here, is passed by. */
    fun read(text: String?): List<Tap> = text.orEmpty().lineSequence().filter { it.isNotBlank() }
        .mapNotNull { runCatching { json.decodeFromString(Tap.serializer(), it) }.getOrNull() }
        .filter { it.kind in KINDS && known(it.target) }.toList()

    /** The lines [read] passes by, as they stand: a newer app's, or one cut off. Whoever writes the file again keeps them. */
    fun passedBy(text: String?): List<String> = text.orEmpty().lineSequence().filter { it.isNotBlank() && read(it).isEmpty() }.toList()

    /** Both sides' taps, each once by id, oldest first: nothing either device was told is lost. */
    fun merge(mine: List<Tap>, theirs: List<Tap>): List<Tap> = (mine + theirs).distinctBy { it.id }.sortedWith(compareBy({ it.at }, { it.id }))

    /** The file both sides' taps make, a line each. */
    fun write(taps: List<Tap>): String = taps.joinToString("") { line(it) + "\n" }

    /** The person's word on each target: the newest tap there (they may change their mind). */
    fun latest(taps: List<Tap>): Map<String, Tap> = taps.groupBy { it.target }.mapValues { (_, ts) -> ts.maxWith(compareBy({ it.at }, { it.id })) }

    /** Whole days since the newest tap, at [now]; null when there has never been one. */
    fun quietDays(taps: List<Tap>, now: Long): Long? = taps.maxOfOrNull { it.at }?.let { ((now - it).coerceAtLeast(0)) / DAY_MS }

    /** Whether the loop is held to fixes and measurement (A14): no tap for [QUIET_DAYS] days, or never one. */
    fun held(taps: List<Tap>, now: Long): Boolean = quietDays(taps, now)?.let { it >= QUIET_DAYS } ?: true

    /** The digest's line: the window's taps by kind, and when the person has been quiet, the sentence Claude reads (A14). */
    fun digest(taps: List<Tap>, from: Long, to: Long): String = buildString {
        val window = taps.filter { it.at in from..to }
        append("Feedback: ")
        if (window.isEmpty()) append("no tap in the window") else {
            val by = window.groupingBy { it.kind }.eachCount()
            append("${window.size} tap${if (window.size == 1) "" else "s"} (good ${by[GOOD] ?: 0}, not good ${by[NOT_GOOD] ?: 0}, not now ${by[NOT_NOW] ?: 0})")
        }
        val quiet = quietDays(taps, to)
        if (held(taps, to)) {
            append(". ").append(
                if (quiet == null) "kai has never tapped feedback: hold the loop to fixes and measurement, no new directions (AUTONOMY A14)"
                else "No word from kai for $quiet days: hold the loop to fixes and measurement, no new directions (AUTONOMY A14)",
            )
        }
        append(". [ai/feedback.jsonl]")
    }

    /** What desk_feedback says: the person's word on each target, newest first, with where it was given. */
    fun report(taps: List<Tap>, now: Long, day: (Long) -> String, most: Int = 200): String = buildString {
        appendLine(digest(taps, now - 30 * DAY_MS, now).removePrefix("Feedback: ").let { "The last 30 days: $it" })
        val words = mapOf(GOOD to "good", NOT_GOOD to "not good", NOT_NOW to "not now")
        latest(taps).values.sortedByDescending { it.at }.take(most).forEach { t ->
            appendLine("- ${t.target}: ${words[t.kind]} (${day(t.at)}, ${t.via})")
        }
    }.trimEnd()

    private const val DAY_MS = 24 * 3_600_000L
}

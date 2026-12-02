package com.kaiharimoto.mastertool.core.duel.match.series

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * What the playbook's series last said for a deck on this device (W.5d, the review of slice f), and the person's switch: the
 * search seat at the table reads the deck's checked lines only when [use] is on, the run [pass]ed, and the deck is still the
 * [print] it was judged on. A deck changed since, or a newer run that did not pass, withdraws the offer and the switch
 * with it, said in words — never a quiet carry-over.
 */
@Serializable
data class PlaybookSeriesRecord(
    val deck: String,
    /** The deck's print (`Ledger.fingerprint`) when the run was judged. */
    val print: String,
    val pass: Boolean,
    val words: String,
    val at: Long = 0L,
    /** The person's "Use it at the table": off by default, and only ever on beside a passed run on this print. */
    val use: Boolean = false,
    /**
     * Runs made on each print of the deck, every candidate's (the review of 46658159): the next run's bar is its share of the
     * gate's alpha spread over every attempt (`PlayerSeries.spend`), so trying again until one passes is paid for. Kept here, the record a lines' run writes.
     */
    val attempts: Map<String, Int> = emptyMap(),
) {
    /** Whether a lines' run ever reached a verdict here; a record made only to count a prior's attempts has none. */
    val hasVerdict: Boolean get() = print.isNotBlank()

    /** Whether "Use it at the table" may be offered for the deck as it is now ([printNow]); and if not, why. */
    fun offer(printNow: String?): Pair<Boolean, String> = when {
        !pass -> false to "The last run did not pass: nothing to use."
        printNow == null || printNow != print -> false to "The deck changed since the run passed: run it again to offer it."
        else -> true to "It passed on this version of the deck."
    }

    /** Whether the table's search seat reads the lines now. */
    fun inUse(printNow: String?): Boolean = use && offer(printNow).first

    /** The record with the switch off and why, when [use] is on and the offer is gone; else null (nothing to withdraw). */
    fun withdrawn(printNow: String?): Pair<PlaybookSeriesRecord, String>? {
        if (!use) return null
        val (ok, why) = offer(printNow)
        return if (ok) null else copy(use = false) to "“Use it at the table” is off: $why"
    }

    companion object {
        private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }

        fun path(deck: String) = "brain/$deck/playbook-series.json"
        fun read(text: String?): PlaybookSeriesRecord? = text?.let { runCatching { json.decodeFromString(serializer(), it) }.getOrNull() }
        fun write(r: PlaybookSeriesRecord): String = json.encodeToString(serializer(), r)

        /** A new run's verdict: a pass keeps the switch as it was on this print; anything else turns it off. */
        fun after(was: PlaybookSeriesRecord?, deck: String, print: String, pass: Boolean, words: String, at: Long): PlaybookSeriesRecord =
            PlaybookSeriesRecord(deck, print, pass, words, at, use = pass && was?.use == true && was.print == print, attempts = counted(was, print))

        /** A run that is no lines' run (a prior's): counted among [print]'s attempts, the lines' verdict left as it was. */
        fun tried(was: PlaybookSeriesRecord?, deck: String, print: String): PlaybookSeriesRecord =
            (was ?: PlaybookSeriesRecord(deck, "", false, "")).copy(attempts = counted(was, print))

        /** The attempt a run on [print] would be: one more than those made on it. */
        fun next(was: PlaybookSeriesRecord?, print: String?): Int = (print?.let { was?.attempts?.get(it) } ?: 0) + 1

        private fun counted(was: PlaybookSeriesRecord?, print: String): Map<String, Int> =
            (was?.attempts.orEmpty()) + (print to ((was?.attempts?.get(print) ?: 0) + 1))
    }
}

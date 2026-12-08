package com.kaiharimoto.mastertool.core.operator

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * How long each version of the app has run on this device (AUTONOMY §4.4, paired measures): launches and minutes by version,
 * written by the app's own diagnostic minute line — never by a model, never by the operator. It is the exposure a release's
 * crash and cost figures are read against. Kept in `<data>/operator/hours.json` (an operator folder: this device's alone,
 * never synced). Pure.
 */
@Serializable
data class RunHours(val versions: List<Span> = emptyList()) {
    /** A version's time here: how often it started, its minutes up, and when it first and last ran. */
    @Serializable
    data class Span(
        val version: String,
        val launches: Int = 0,
        val minutes: Long = 0,
        val first: Long = 0,
        val last: Long = 0,
    )

    /** [version] started at [now]. */
    fun launched(version: String, now: Long): RunHours = with(version, now) { it.copy(launches = it.launches + 1) }

    /** [version] has been up [minutes] more, as of [now]. */
    fun ticked(version: String, now: Long, minutes: Long = 1): RunHours = with(version, now) { it.copy(minutes = it.minutes + minutes) }

    private fun with(version: String, now: Long, change: (Span) -> Span): RunHours {
        val v = version.trim().ifEmpty { UNKNOWN }
        val old = versions.firstOrNull { it.version == v } ?: Span(v, first = now)
        val next = change(old).copy(first = old.first.takeIf { it > 0 } ?: now, last = maxOf(old.last, now))
        return copy(versions = (versions.filter { it.version != v } + next).sortedBy { it.first }.takeLast(KEEP))
    }

    companion object {
        const val FILE = "hours.json"
        const val UNKNOWN = "unknown"
        /** The versions kept: a few years of releases. */
        const val KEEP = 400

        private val json = Json { ignoreUnknownKeys = true; encodeDefaults = false }

        /** The record as written, or none when there is none or it cannot be read (a broken file is begun again). */
        fun read(text: String?): RunHours = if (text.isNullOrBlank()) RunHours() else
            runCatching { json.decodeFromString(serializer(), text) }.getOrDefault(RunHours())

        fun write(h: RunHours): String = json.encodeToString(serializer(), h)
    }
}

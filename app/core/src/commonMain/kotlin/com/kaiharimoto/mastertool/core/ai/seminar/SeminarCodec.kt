package com.kaiharimoto.mastertool.core.ai.seminar

import kotlinx.serialization.json.Json

/**
 * A seminar's file (`docs/formats/SEMINAR.md`): one JSON object, read forgivingly — unknown keys passed over, a missing field
 * its default, an event of a kind this build does not know kept and shown as a note — so an older build reads a newer one.
 */
object SeminarCodec {
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true; explicitNulls = false; coerceInputValues = true }

    fun write(s: Seminar): String = json.encodeToString(Seminar.serializer(), s)

    /** A seminar, or null when [text] is not one (or has no id). */
    fun read(text: String?): Seminar? = text?.let { runCatching { json.decodeFromString(Seminar.serializer(), it) }.getOrNull() }?.takeIf { it.id.isNotBlank() }
}

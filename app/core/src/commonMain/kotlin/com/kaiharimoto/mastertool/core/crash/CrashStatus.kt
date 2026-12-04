package com.kaiharimoto.mastertool.core.crash

import com.kaiharimoto.mastertool.core.update.AppVersion
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.Json

/**
 * A fingerprint's standing (`K.md` §3½), computed, never stored: "fixed in vX" when release X's notes name it
 * (`Fixes crash <id>`, or its readable fingerprint), "back in vY" when it was seen on X or later, else "new". Pure.
 */
object CrashStatus {
    const val PHRASE = "Fixes crash "

    /** [seen]: the versions it was seen on; [notes]: each release's version to its notes. */
    fun of(id: String, key: String, seen: Collection<String>, notes: Map<String, String>): String {
        val fixes = notes.filter { (_, body) -> names(body, id, key) }.keys
            .filter { AppVersion.parse(it) != AppVersion.UNKNOWN }
            .minWithOrNull { a, b -> AppVersion.parse(a).compareTo(AppVersion.parse(b)) }
            ?: return "new"
        val fixed = AppVersion.parse(fixes)
        val back = seen.filter { v -> AppVersion.parse(v).let { it != AppVersion.UNKNOWN && it >= fixed } }
            .minWithOrNull { a, b -> AppVersion.parse(a).compareTo(AppVersion.parse(b)) }
        return if (back != null) "back in v$back (fixed in v$fixes)" else "fixed in v$fixes"
    }

    private fun names(body: String, id: String, key: String): Boolean =
        body.lineSequence().any { line ->
            val i = line.indexOf(PHRASE, ignoreCase = true)
            i >= 0 && line.substring(i + PHRASE.length).trim().trim('`', '*', '.', ' ').let { it.startsWith(id) || it.startsWith(key) }
        }
}

/**
 * The release notes the updater reads (`NeueUpdateChecker`), kept as `<data>/updates/notes.json`: version to notes, for
 * [CrashStatus]. GitHub hands the newest thirty; the file keeps every one it has seen. Pure.
 */
object ReleaseNotesBook {
    const val PATH = "updates/notes.json"
    private val json = Json { ignoreUnknownKeys = true; prettyPrint = true }
    private val shape = MapSerializer(String.serializer(), String.serializer())

    fun decode(text: String?): Map<String, String> = text?.let { runCatching { json.decodeFromString(shape, it) }.getOrNull() }.orEmpty()

    fun encode(notes: Map<String, String>): String = json.encodeToString(shape, notes.entries.sortedBy { it.key }.associate { it.key to it.value })

    /** [old] with [fresh] laid over it. */
    fun merge(old: Map<String, String>, fresh: Map<String, String>): Map<String, String> = old + fresh
}

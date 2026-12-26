package com.kaiharimoto.mastertool.core.sync

import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmPaths

/**
 * The one test a path from outside this device passes before it becomes a file (1.0.97, the red team): an item
 * arriving by sync and an entry of a backup being restored. A path is plain segments joined by `/` — no backslash
 * (a separator on Windows), no colon (a drive or a stream), no empty, `.` or `..` segment, nothing hidden (a planted
 * `.claude/settings.json` is read by the command-line apps) — and nothing in Ai's folder that is this device's alone:
 * its keys, the command-line apps' working folder, its caches.
 *
 * Since 1.0.99 the keys live in `<data>/secrets/` and the command-line apps run in `<data>/cli-run/`, both outside
 * Ai's folder and never walked by a sync or a backup ([DEVICE_FOLDERS]). Their old places under `ai/` stay refused,
 * so an item from a device still on 1.0.98 cannot plant one there either.
 */
object InboundPath {
    /**
     * Folders of the data folder that are this device's alone (1.0.99): its keys, and the command-line apps' working
     * folder — and (1.1.1) the banlists read from Yugipedia, a cache each device fetches for itself — and (Phase D step 2)
     * `fxcache/`, the effects' verdicts and test runs, which each device recomputes: a planted "verified" never arrives —
     * and (Phase G, G.5) `field/`, the tournament lists last read, a cache each device reads for itself — and (2026-12)
     * `seminar-audio/`, the sound of the person's seminars, kept beside them to transcribe again and never sent anywhere —
     * and (2026-12) `site/`, where this device publishes the guide (`SitePublish`): an arriving file never points it elsewhere — and (Phase K) `operator/`, what Claude did at this desk: never synced, never
     * brought back by a restore — and (Phase K) `crashes/`, the crash journal, and `updates/`, the release notes read here — and (2026-12) `lab/`,
     * the harness lab's trials (`docs/harness/LAB.md`): copies of a deck's guide written by trial runs, never a store.
     */
    val DEVICE_FOLDERS = setOf("secrets", "cli-run", "banlists", "fxcache", "field", "seminar-audio", "site", "operator", "crashes", "updates", "lab",
        // Imported by hash through GuideArtwork's archive checks, never by a manifest-supplied filename.
        "guide-art")

    /** A guide and its two companion files use the same deck lock. No nested or temporary paths. */
    fun guideDeck(path: String): String? {
        if (!path.startsWith("ai/guides/")) return null
        val leaf = path.removePrefix("ai/guides/")
        val id = leaf.substringBefore('.')
        if (id.isEmpty() || id != AiMemory.safeId(id)) return null
        return when (leaf.substringAfter('.', "")) {
            "book.json", "notes.json", "suggestions.json" -> id
            else -> null
        }
    }

    /** Under Ai's folder (`ai/`), what never travels: [rel] is the path inside it. */
    fun aiPrivate(rel: String): Boolean =
        rel.startsWith("credentials.") || rel.startsWith("run/") || rel.startsWith("cache/") || rel.startsWith("traces/") ||
            // A crew's log (Phase O): written while it runs, by this device alone; it never travels until O.2 says how.
            rel.startsWith("crews/") ||
            // The brain's own check records (W.2a): the same from their seeds, so each device runs them, never trusts a copy.
            // Sleep's marks and its archive travel since 2026-12 ([brainSynced]); its records stay each device's own.
            (rel.startsWith("brain/") && !brainSynced(rel)) ||
            // The phones paired with this desk (O.3e): their pins are this desk's alone — never synced, never backed up.
            rel.startsWith("remote/") ||
            // Heavy Swarm (Phase X, `X.md` §4.6): drafts, verdicts, the journal and reversals are the desk's own; no synced file
            // is an authority for a decision. A backup carries the campaign's record by name (`SwarmPaths.backedUp`).
            rel.startsWith("swarm/") ||
            // A seat's conversation (O.5c): its reasoning about its own hidden hand stays on the device that played it.
            rel.startsWith("sessions/seat-")

    /**
     * Sleep's files that travel (`W.md` §12.9, 2026-12), [rel] inside Ai's folder: a deck's marks (`brain/<deck>/items.json`:
     * pins, cold marks, the guide's forwards) and its archive (`brain/<deck>/archive.json`), merged by their own rules
     * ([ConflictRule.BRAIN_MARKS], [ConflictRule.BRAIN_ARCHIVE]). Nothing else under `brain/`.
     */
    fun brainSynced(rel: String): Boolean {
        val parts = rel.split('/')
        return parts.size == 3 && parts[0] == "brain" && parts[1].isNotEmpty() && (parts[2] == "items.json" || parts[2] == "archive.json")
    }

    /**
     * [path] if a **backup** may restore it, else null: anything [safe] takes, and — never by sync — a Heavy Swarm campaign's
     * record (`ai/swarm/<campaign>/campaign.json`, `log.jsonl`, `journal.jsonl`, `gates.jsonl`; `SwarmPaths.backedUp`),
     * which is the desk's own and so refused by [safe].
     */
    fun restorable(path: String): String? {
        safe(path)?.let { return it }
        if (!path.startsWith("ai/") || !shaped(path)) return null
        return path.takeIf { SwarmPaths.backedUp(it.removePrefix("ai/")) }
    }

    private fun shaped(path: String): Boolean {
        if (path.isEmpty() || path.length > 1024) return false
        if (path.any { it == '\\' || it == ':' || it.code < 0x20 }) return false
        return path.split('/').none { it.isEmpty() || it == "." || it == ".." || it.startsWith(".") }
    }

    /** Names Windows gives to its devices in every folder, with or without an ending. */
    private val DEVICES = setOf("con", "prn", "aux", "nul", "conin$", "conout$") + "123456789¹²³".flatMap { listOf("com$it", "lpt$it") }

    /**
     * Whether a system has files of the name [path] (B572). Windows has none called `con.js`, `what?.md` or `a.`, which a Mac, Linux
     * and Android have: such a file is left where it is, and neither stops a sync or a restore nor is taken for deleted.
     */
    fun named(path: String, windows: Boolean): Boolean = !windows || path.split('/').none { part ->
        part.any { it in "<>:\"|?*" || it.code < 0x20 } || part.endsWith('.') || part.endsWith(' ') || part.substringBefore('.').trimEnd(' ').lowercase() in DEVICES
    }

    /** [path] if it may be written, else null. */
    fun safe(path: String): String? {
        if (path.isEmpty() || path.length > 1024) return null
        if (path.any { it == '\\' || it == ':' || it.code < 0x20 }) return null
        val segments = path.split('/')
        if (segments.any { it.isEmpty() || it == "." || it == ".." || it.startsWith(".") }) return null
        if (segments.first() in DEVICE_FOLDERS) return null
        if (segments.first() == "ai" && aiPrivate(segments.drop(1).joinToString("/"))) return null
        return path
    }
}

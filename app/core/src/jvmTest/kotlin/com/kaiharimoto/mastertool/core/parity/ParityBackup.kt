package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.backup.BackupDeck
import com.kaiharimoto.mastertool.core.backup.BackupManifest
import com.kaiharimoto.mastertool.core.backup.Backups
import com.kaiharimoto.mastertool.core.deck.DeckVersions
import com.kaiharimoto.mastertool.core.duel.effects.FxPaths
import com.kaiharimoto.mastertool.core.present.record.TakePaths
import com.kaiharimoto.mastertool.core.shootout.store.ShootoutPaths
import com.kaiharimoto.mastertool.core.sync.InboundPath
import com.kaiharimoto.mastertool.core.web.WebLibrary
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * What a `.nmtbackup` restore does with each entry, by its name (docs/formats/NMTBACKUP.md): the one path check a file
 * from outside this device passes (`InboundPath.safe`, and `restorable` for Heavy Swarm's records), the folders' own
 * filters (`TakePaths.syncs`, `FxPaths.syncs`), and the route `BackupCenter.restore` takes. That route is in `:neue`,
 * which this module cannot call, so its order is written out below as it stands there; the Rust side pins that
 * Kotlin text (`rust/crates/neue-store/tests/backup_pins.rs`), so a change to it there fails until both move. And the
 * manifest and a deck as `Backups.json` reads and writes them. Made-up names only.
 */
internal object ParityBackup {

    /** `BackupCenter.restore`'s `when`, in its order: which branch takes the entry, or none. */
    private fun route(name: String): String = when {
        name.startsWith("${DeckVersions.FOLDER}/") && InboundPath.safe(name) != null -> "file"
        name.startsWith("decks/") -> "deck"
        name.startsWith("ai/") && InboundPath.safe(name) != null -> "ai"
        name.startsWith("ai/") && InboundPath.restorable(name) != null -> "ai-campaign"
        name.startsWith("custom-art/") && InboundPath.safe(name) != null -> "file"
        name.startsWith("present/") && InboundPath.safe(name) != null && TakePaths.syncs(name.removePrefix("present/")) -> "file"
        name.startsWith("duel/") && InboundPath.safe(name) != null -> "file"
        name.startsWith("world/") && InboundPath.safe(name) != null -> "file"
        name.startsWith("${ShootoutPaths.FOLDER}/") && InboundPath.safe(name) != null -> "file"
        name.startsWith("${FxPaths.FOLDER}/") && InboundPath.safe(name) != null && FxPaths.syncs(name.removePrefix("${FxPaths.FOLDER}/")) -> "file"
        else -> "none"
    }

    private val names = listOf(
        // The decks, and what the name of a deck's entry does not matter to.
        "decks/d1.json", "decks/", "decks/../x.json", "decks/a/b.json",
        // Ai's folder: notes, guides, and what is this device's alone.
        "ai/MEMORY.md", "ai/decks/d1.md", "ai/guides/d1.book.json", "ai/credentials.json", "ai/credentials.anthropic",
        "ai/run/x.txt", "ai/cache/a", "ai/traces/2026-12-01.jsonl", "ai/crews/c1/log.jsonl", "ai/remote/pins.json",
        "ai/brain/d1/items.json", "ai/brain/d1/archive.json", "ai/brain/d1/checks.json", "ai/brain/d1/x/items.json",
        "ai/sessions/seat-1.json", "ai/sessions/s1.json",
        // Heavy Swarm: its record by name, nothing else of it.
        "ai/swarm/c1/campaign.json", "ai/swarm/c1/log.jsonl", "ai/swarm/c1/journal.jsonl", "ai/swarm/c1/gates.jsonl",
        "ai/swarm/c1/drafts/x.json", "ai/swarm//campaign.json", "ai/swarm/c1/.campaign.json", "ai/swarm/c1/x/campaign.json",
        // The folders that travel.
        "custom-art/1.png", "present/p1/deck.json", "present/p1/takes/t1/camera.mkv", "present/takes", "present/p1/takes",
        "duel/current.json", "duel/replays/r1.json", "world/w1/board.json", "shootout/d1/alone.json",
        "deckversions/d1/p1.json", "deckversions/d1/p1.txt",
        // The effects library: sources, compiled scripts, reviews, helpers, lists, decks, goldfish and the mapper.
        "effects/900000001.js", "effects/900000001.json", "effects/900000001.review.json", "effects/_branded.js",
        "effects/_.js", "effects/_a.js", "effects/asked.json", "effects/played.json", "effects/decks/d1.json",
        "effects/goldfish/d1.json", "effects/mapper/d1/x.json", "effects/mapper/d1/train/x.json", "effects/0123.js",
        "effects/9999999999.js", "effects/2147483647.js", "effects/2147483648.js", "effects/x.js", "effects/1.js.tmp",
        "effects/decks/.d1.json", "effects/other/d1.json",
        // Device folders and paths no folder rule takes.
        "secrets/key.bin", "cli-run/x", "banlists/tcg.json", "fxcache/x", "field/x", "seminar-audio/x", "site/x",
        "operator/x", "crashes/x", "updates/x", "lab/x", "guide-art/x", "manifest.json", "prefs/neue.ui.json",
        "unknown/x.json", "duel/.hidden", "duel/a\\b", "duel/a:b", "duel/a\u0001b", "duel//x", "duel/./x", "/duel/x",
        "duel/x/", "", "duel/" + "x".repeat(1020), "duel/" + "x".repeat(1019), "duel/\u00e9t\u00e9.json",
        // Names Windows has no files of, and some that only look so.
        "world/w1/files/con.js", "world/w1/files/CON", "world/w1/files/lpt1/x.js", "ai/nul.a.md", "ai/com0.md", "ai/com10.md", "ai/console.md",
        "ai/what?.md", "ai/a*b.md", "ai/a|b.md", "ai/a<b>.md", "ai/a\"b.md", "ai/a.", "ai/a /b.md", "ai/a b.md", "ai/con .md",
        "ai/COM\u00b9.md", "ai/lpt\u00b3", "ai/com\u2074.md", "ai/conin$", "ai/CONOUT$.md", "ai/conin.md",
    )

    private val manifests = listOf(
        """{"format":1,"app":"Neue Master Tool","version":"1.1.95","at":1760259000000,"reason":"Weekly","device":"made-up","decks":42,"files":1873}""",
        """{"format":2,"version":"9.9.9","later":{"a":1}}""", """{}""", """[]""", """{"at":"soon"}""", """{"decks":null}""", "not json",
    )

    private val decks = listOf(
        """{"id":"d1","name":"Made-up","main":[1,2,2],"extra":[3],"side":[],"notes":"n","extended":{"groups":{"x":1},"later":[1]},"createdAt":5,"updatedAt":6}""",
        """{"id":"d2","name":"Bare"}""", """{"id":"d3","name":"No payload","extended":null}""", """{"name":"No id"}""",
        """{"id":"d4","name":"Later","fromLater":true,"main":[]}""", """{"id":"d5","name":"Wrong","main":["x"]}""",
    )

    fun lane(): ParityLane = ParityLane(
        "backup-paths",
        "core.sync.InboundPath (safe, restorable), TakePaths.syncs, FxPaths.syncs, SwarmPaths.backedUp; BackupCenter.restore's routes; BackupManifest and BackupDeck through Backups.json; Backups.fileName, freeName, toDelete, due; WebLibrary.put as Webs.restore folds it",
        buildList {
            (names + ParityStir.texts("backup entries", names, listOf("/", "..", "../", "./", "\\", "ai/", "decks/", ".json", "secrets/", "C:", "\u0000", "neue", "~"))).forEachIndexed { i, name ->
                add(ParityCase(
                    "entry ${i + 1}", buildJsonObject { put("op", "entry"); put("name", name) },
                    buildJsonObject {
                        put("safe", InboundPath.safe(name)?.let { JsonPrimitive(it) } ?: JsonNull)
                        put("restorable", InboundPath.restorable(name)?.let { JsonPrimitive(it) } ?: JsonNull)
                        put("named", InboundPath.named(name, windows = true))
                        put("route", route(name))
                    },
                ))
            }
            (manifests + ParityStir.documents("manifests", manifests)).forEachIndexed { i, text ->
                add(ParityCase(
                    "manifest ${i + 1}", buildJsonObject { put("op", "manifest"); put("text", text) },
                    buildJsonObject {
                        val read = runCatching { Backups.json.decodeFromString(BackupManifest.serializer(), text) }.getOrNull()
                        put("written", read?.let { JsonPrimitive(Backups.json.encodeToString(BackupManifest.serializer(), it)) } ?: JsonNull)
                    },
                ))
            }
            listOf(
                "Weekly", "By hand", "Before 1.1.95 (from 1.1.94)", "Before restoring", "  a  //  b  ", "", "\u00e9t\u00e9 \u2028x",
                "x\ud83d\ude00y", "a_b*c?d", "...", "\u0661\u0662",
            ).forEachIndexed { i, reason ->
                add(ParityCase(
                    "file name ${i + 1}", buildJsonObject { put("op", "fileName"); put("stamp", "2026-10-01 0900"); put("reason", reason) },
                    buildJsonObject { put("name", Backups.fileName("2026-10-01 0900", reason)) },
                ))
            }
            val names = listOf("2026-10-03 0900 Weekly.nmtbackup", "2026-10-01 0900 Weekly.nmtbackup", "2026-10-02 0900 By hand.nmtbackup", "2026-10-02 0900 Before restoring.nmtbackup", "Z", "a")
            listOf(0, 1, 2, 5, 6, 10).forEach { keep ->
                add(ParityCase(
                    "kept $keep", buildJsonObject { put("op", "toDelete"); put("names", buildJsonArray { names.forEach { add(JsonPrimitive(it)) } }); put("keep", keep) },
                    buildJsonObject { put("delete", buildJsonArray { Backups.toDelete(names, keep).forEach { add(JsonPrimitive(it)) } }) },
                ))
            }
            val weekly = "2026-10-01 0900 Weekly.nmtbackup"
            val second = "2026-10-01 0900 Weekly_2.nmtbackup"
            val third = "2026-10-01 0900 Weekly_3.nmtbackup"
            listOf(
                weekly to emptyList(), weekly to listOf(second), weekly to listOf(weekly), weekly to listOf(third, weekly), weekly to listOf(third, second, weekly),
                second to listOf(second), "Z" to listOf("Z"), weekly to listOf(weekly.uppercase()),
            ).forEachIndexed { i, (name, taken) ->
                add(ParityCase(
                    "a name not taken ${i + 1}", buildJsonObject { put("op", "freeName"); put("name", name); put("taken", buildJsonArray { taken.forEach { add(JsonPrimitive(it)) } }) },
                    buildJsonObject { put("name", Backups.freeName(name, taken)) },
                ))
            }
            data class Due(val last: String?, val current: String, val at: Long?, val now: Long, val data: Boolean)
            listOf(
                Due(null, "1.1.95", null, 0, false), Due(null, "1.1.95", null, 0, true), Due("1.1.94", "1.1.95", 5, 6, true),
                Due("1.1.95", "1.1.95", null, 9, true), Due("1.1.95", "1.1.95", 0, Backups.WEEK, true), Due("1.1.95", "1.1.95", 1, Backups.WEEK, true),
                Due("1.1.94", "1.1.95", 0, 1, false),
            ).forEachIndexed { i, d ->
                add(ParityCase(
                    "due ${i + 1}",
                    buildJsonObject {
                        put("op", "due"); put("lastVersion", d.last); put("current", d.current); put("lastAt", d.at); put("now", d.now); put("hasData", d.data)
                    },
                    buildJsonObject { put("reason", Backups.due(d.last, d.current, d.at, d.now, d.data)) },
                ))
            }
            val webs = Json { ignoreUnknownKeys = true; encodeDefaults = true }
            listOf(
                """{"webs":[{"id":"w1","name":"Here","entries":[{"deckId":"d1"},{"deckId":"d2"}]},{"id":"w2","name":"Kept","entries":[{"deckId":"d3"}]}]}""" to
                    """{"webs":[{"id":"w2","name":"Backed","entries":[{"deckId":"d2"}]},{"id":"w3","name":"New"}]}""",
                """{}""" to """{"webs":[{"id":"w1","name":"Only","entries":[{"deckId":"d1","mine":true,"share":30}]}]}""",
                """{"webs":[{"id":"w1","name":"Here","entries":[{"deckId":"d1"}]}]}""" to """{}""",
                """{"webs":[{"id":"w1","name":"A","entries":[{"deckId":"d1"},{"deckId":"d2"}]},{"id":"w2","name":"B","entries":[{"deckId":"d2"}]}]}""" to
                    """{"webs":[{"id":"w3","name":"C","entries":[{"deckId":"d2"}]},{"id":"w1","name":"A again","entries":[{"deckId":"d9"}]}]}""",
            ).forEachIndexed { i, (here, from) ->
                // `Webs.restore` (`:neue`): each of the backup's webs put into the library in turn.
                val restored = webs.decodeFromString(WebLibrary.serializer(), from).webs
                    .fold(webs.decodeFromString(WebLibrary.serializer(), here)) { library, web -> library.put(web) }
                add(ParityCase(
                    "webs restored ${i + 1}", buildJsonObject { put("op", "websRestore"); put("here", here); put("from", from) },
                    buildJsonObject { put("written", webs.encodeToString(WebLibrary.serializer(), restored)) },
                ))
            }
            (decks + ParityStir.documents("backed decks", decks)).forEachIndexed { i, text ->
                add(ParityCase(
                    "deck ${i + 1}", buildJsonObject { put("op", "deck"); put("text", text) },
                    buildJsonObject {
                        val read = runCatching { Backups.json.decodeFromString(BackupDeck.serializer(), text) }.getOrNull()
                        put("written", read?.let { JsonPrimitive(Backups.json.encodeToString(BackupDeck.serializer(), it)) } ?: JsonNull)
                    },
                ))
            }
        },
    )
}

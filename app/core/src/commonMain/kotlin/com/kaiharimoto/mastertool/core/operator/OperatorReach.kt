package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.ai.ToolTiers

import com.kaiharimoto.mastertool.core.prefs.TierPrefs

import com.kaiharimoto.mastertool.core.prefs.AiPrefs

import com.kaiharimoto.mastertool.core.ai.BlindWork
import com.kaiharimoto.mastertool.core.ai.ClaudeTools
import com.kaiharimoto.mastertool.core.ai.CrewTools
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.world.WorldPaths
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull

/**
 * What the operator may never do, whoever asks (`K.md` §2 law 5, "no path around it"): run code with the disk in reach.
 * Keys are never readable only while nothing it starts can read the disk for it. Pure: the operator asks these before it acts.
 */
object OperatorReach {
    /**
     * Why the settings [after] would let Ai do more than [before] does, or null (`docs/operator/REDTEAM.md` X4, AUTONOMY A5:
     * the loop never widens its own permissions; only kai does, by hand). The operator may move Ai's guards only toward safety:
     * a tier stricter, Heavy Swarm off, Ai's code no longer a proof, the fact-check on, deleting asking again — and never put
     * the panel or an agent's route on a connection whose own limit lets it do more than the one it replaces.
     */
    fun widening(before: AiPrefs, after: AiPrefs): String? {
        fun rank(p: String) = TierPrefs.POLICIES.indexOf(p).coerceAtLeast(0)
        val b = before.tiers.sanitised()
        val a = after.tiers.sanitised()
        listOf(Triple("write", b.write, a.write), Triple("outward", b.outward, a.outward), Triple("destructive", b.destructive, a.destructive))
            .firstOrNull { (_, was, now) -> rank(now) < rank(was) }
            ?.let { (tier, was, now) -> return "ai.tiers.$tier from $was to $now lets Ai do more: only the person widens what Ai may do." }
        if (!before.alwaysAllow && after.alwaysAllow) return WIDEN_WORDS("ai.alwaysAllow on")
        if (before.factCheck && !after.factCheck) return WIDEN_WORDS("ai.factCheck off")
        if (!before.codeProofs && after.codeProofs) return WIDEN_WORDS("ai.codeProofs on")
        if (!before.heavySwarm && after.heavySwarm) return WIDEN_WORDS("ai.heavySwarm on")
        val byId = after.connections.associateBy { it.id }
        val was = before.connection
        if (after.active != before.active) after.connection?.let { to -> ToolTiers.switchRefusal(was, to)?.let { return it } }
        val routesBefore = before.routes.roles.mapValues { it.value.connection } + before.routeConnections
        val routesAfter = after.routes.roles.mapValues { it.value.connection } + after.routeConnections
        routesAfter.forEach { (role, id) ->
            if (routesBefore[role] == id) return@forEach
            val to = byId[id] ?: return@forEach
            val from = routesBefore[role]?.let { byId[it] } ?: was
            ToolTiers.switchRefusal(from, to)?.let { return "$role's route: $it" }
        }
        return null
    }

    private fun WIDEN_WORDS(what: String) = "$what lets Ai do more: only the person widens what Ai may do, in Settings."

    /**
     * A setting that names a program to run, or lets code run: never the operator's to change (law 5, and "it cannot widen
     * itself") — and the harness lab's budget (`docs/harness/LAB.md`, AUTONOMY A5), which only kai's Settings changes.
     */
    val REFUSED_PREFS = setOf("world", "mapperTrain", "lab")

    /** Ai's settings that name a program or an address to reach with a key: never the operator's either. */
    val REFUSED_AI_PREFS = setOf("connections", "courseBrowser")

    /**
     * Sync's service and addresses: where the WebDAV password and Drive's token in `SecretStore` are sent (`SyncCenter`), the
     * same class as `ai.connections`. `sync.auto` and `sync.deviceName` stay Claude's to change.
     */
    val REFUSED_SYNC_PREFS = setOf("service", "folder", "webdavUrl", "webdavUser", "account")

    /** The Lounge's address: the links friends are given are made from it, and they type the passcode there (B1201). */
    val REFUSED_LOUNGE_PREFS = setOf("address")

    /** Each settings object with fields the operator may not change, and those fields. */
    val REFUSED_UNDER: Map<String, Set<String>> = mapOf("ai" to REFUSED_AI_PREFS, "sync" to REFUSED_SYNC_PREFS, "lounge" to REFUSED_LOUNGE_PREFS)

    /**
     * Why a run on [providers] (the connections the work would use: the panel's and every agent's route) may not start under
     * the operator, or null: none may be a command-line app with its own shell (Codex, as [BlindWork] knows it). Claude Code runs
     * with its own tools off, so it is allowed.
     */
    fun shellRefusal(providers: Collection<String?>, what: String): String? =
        providers.firstNotNullOfOrNull { BlindWork.refusal(it, what) }?.let {
            "$what is refused for Claude at your desk: a connection it would use is Codex, whose own shell can read this computer's " +
                "files, keys included. Switch the panel's connection and the agents' routes to Claude Code or an API connection first."
        }

    /**
     * Why [tool] with [input] is refused under the operator, or null: a World's Python, Mapper training's Python (law 5); the
     * crew's tools, which would run as the root of whatever conversation is open with no profile (REDTEAM X8: desk_crew is the
     * door); and Ai's word to Claude, which Claude never writes for Ai (S5).
     */
    fun toolRefusal(tool: String, input: JsonObject): String? = when (tool) {
        "train_start", "train_gate" -> "Mapper training runs your own Python with the disk in reach: refused for Claude at your desk."
        in CrewTools.names -> "$tool runs as the root of whatever conversation is open, with no profile: Claude's door to crews is desk_crew."
        in ClaudeTools.names -> "$tool is Ai's word to you: Claude never writes it for Ai."
        "world_run" -> {
            val lang = ToolArgs.string(input, "lang")?.trim()?.lowercase()
            val path = ToolArgs.string(input, "path").orEmpty()
            if (lang == "py" || lang == "python" || WorldPaths.runsIn(path) == WorldPaths.LANG_PY) PYTHON else null
        }
        else -> null
    }

    /** The World editor's Run (a person's action) when the file open in it is Python. */
    fun actionRefusal(action: DeskAction, worldFileIsPython: Boolean): String? =
        if (action == DeskAction.WORLD_RUN && worldFileIsPython) PYTHON else null

    const val PYTHON = "A World's Python is refused for Claude at your desk: it runs with your permissions and the disk in reach, " +
        "keys included. JavaScript (Rhino, shut in) runs."
}

/**
 * desk_set_prefs's merge-patch (RFC 7396) on the settings' JSON, its refusals decided before anything is applied (`K.md` §3,
 * §2 law 5): the operator's own switches may only be turned off, and nothing that runs a program or code may change. The result
 * is decoded whole by the caller, so a wrong field is refused, never half written. Pure.
 */
object OperatorPatch {
    class Result(val merged: JsonObject?, val refusal: String?)

    fun apply(current: JsonObject, patch: JsonObject): Result {
        refusal(patch)?.let { return Result(null, it) }
        return Result(merge(current, patch) as JsonObject, null)
    }

    /** Why [patch] may not be applied, or null. */
    fun refusal(patch: JsonObject): String? {
        patch["operator"]?.let { op ->
            val o = op as? JsonObject ?: return OWN_WORDS
            // An allowlist, so a switch added later is the person's alone until someone decides otherwise.
            if (o.isEmpty() || !OWN.containsAll(o.keys)) return OWN_WORDS
            o["on"]?.let { if ((it as? JsonPrimitive)?.takeIf { p -> !p.isString }?.booleanOrNull != false) return OWN_WORDS }
            o["keepRunning"]?.let { if ((it as? JsonPrimitive)?.takeIf { p -> !p.isString }?.booleanOrNull == null) return OWN_WORDS }
        }
        OperatorReach.REFUSED_PREFS.firstOrNull { it in patch }?.let {
            return if (it == "lab") "lab is kai's alone: the harness lab's budget changes only in Settings, never from here (AUTONOMY A5)."
            else "$it is the person's alone: it names a program to run or lets code run (a World's Python, Mapper training)."
        }
        // A parent replaced whole — null resets it, any non-object replaces it — touches every refused field under it.
        OperatorReach.REFUSED_UNDER.forEach { (parent, refused) ->
            val v = patch[parent] ?: return@forEach
            val hit = if (v is JsonObject) refused.firstOrNull { it in v } else refused.first()
            if (hit != null) return "$parent.$hit is the person's alone: it names a program to run or an address a key or a passcode is given to."
        }
        return null
    }

    /**
     * The operator's own switches it may change: turning itself off, and Keep Neue running either way (kai, 2026-12-08: "i
     * thought you could change settings. i want you to be able to", then "yes build the change", after having to switch it
     * off by hand for an update). Keep Neue running names no program: the keeper starts the app's own executable
     * (`DeskLaunch`). What it adds is that Claude can make the app, and this server with it, come back after a crash or a
     * sign-in. The door, the port, the hostname, Only Claude and turning itself on stay the person's alone.
     */
    val OWN = setOf("on", "keepRunning")

    const val OWN_WORDS = "Claude at your desk cannot widen itself: of its own switches it may only turn itself off " +
        "({\"operator\":{\"on\":false}}) and set Keep Neue running ({\"operator\":{\"keepRunning\":true}} or false)."

    /** RFC 7396: objects merge key by key, null deletes, anything else replaces. */
    fun merge(target: JsonElement, patch: JsonElement): JsonElement {
        if (patch !is JsonObject) return patch
        val base = (target as? JsonObject)?.toMutableMap() ?: mutableMapOf()
        for ((k, v) in patch) {
            if (v is JsonNull) base.remove(k) else base[k] = merge(base[k] ?: JsonNull, v)
        }
        return JsonObject(base)
    }

    /**
     * The first place [patch] asked for that [decoded] (the merged settings decoded and encoded again, every default written)
     * does not hold as asked — a field the settings do not have, or a value they would not keep — or null when every one
     * came through. A deletion (null) is the field's default, and is not checked.
     */
    fun unkept(patch: JsonObject, decoded: JsonObject, at: String = ""): String? {
        for ((k, v) in patch) {
            val path = if (at.isEmpty()) k else "$at.$k"
            if (v is JsonNull) continue
            val got = decoded[k] ?: return "$path is not a setting"
            if (v is JsonObject && got is JsonObject) unkept(v, got, path)?.let { return it } else if (!same(v, got)) return "$path was not taken as given"
        }
        return null
    }

    /** Equal as JSON, a number by its value (1 and 1.0 alike). */
    private fun same(a: JsonElement, b: JsonElement): Boolean {
        if (a is JsonPrimitive && b is JsonPrimitive && !a.isString && !b.isString) {
            val x = a.content.toDoubleOrNull()
            val y = b.content.toDoubleOrNull()
            if (x != null && y != null) return x == y
        }
        if (a is JsonArray && b is JsonArray) return a.size == b.size && a.indices.all { same(a[it], b[it]) }
        return a == b
    }

    /** Settings read as the app reads them, every default written, so a patch can be checked against what it became. */
    val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }
}

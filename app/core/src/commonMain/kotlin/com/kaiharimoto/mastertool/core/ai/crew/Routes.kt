package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.ai.usage.Spend
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.Json

/**
 * One kind of agent's model (Phase O, O.3c; `O.md` §7.3): a connection ([connection], empty for the panel's), and either a
 * pinned model id ([model]) or a family resolved against the live list when a run starts ([family]: the newest of it), or
 * neither — the connection's own model. [effort] empty is the role's own.
 */
@Serializable
data class Route(
    val connection: String = "",
    val family: String = "",
    val model: String = "",
    val effort: String = "",
)

/**
 * Which model each kind of agent runs on: a preset, or the person's own routes (O.3c). **The default is the panel's**: every
 * agent on the panel's connection and model, as before routes existed — nothing changes what the person pays until they
 * choose (the review of the O.3 plan). The person's alone: Ai never changes it (`AiSettings.GUARDS`).
 */
@Serializable
data class RoutePrefs(
    val preset: String = Routes.SAME,
    /** The person's own routes by role, read when [preset] is [Routes.CUSTOM]. */
    val roles: Map<String, Route> = emptyMap(),
) {
    fun sanitised(): RoutePrefs = copy(
        preset = preset.takeIf { it in Routes.PRESETS } ?: Routes.SAME,
        roles = roles.filterKeys { it in Routes.ROLES }.mapValues { (_, r) ->
            r.copy(
                connection = r.connection.trim().take(80),
                family = r.family.trim().lowercase().takeIf { it in Routes.FAMILIES }.orEmpty(),
                model = r.model.trim().take(120),
                effort = r.effort.takeIf { it in Routes.EFFORTS }.orEmpty(),
            )
        },
    )

    /**
     * The person's own routes, started from what they had (the routes editor, 2026-12): each role as the current preset
     * routes it, so choosing "Your own" changes nothing until a role is edited.
     */
    fun custom(): RoutePrefs =
        if (preset == Routes.CUSTOM) this
        else RoutePrefs(Routes.CUSTOM, Routes.ROLES.associateWith { Routes.routeFor(this, it) }.filterValues { it != Route() })

    /** [role]'s route edited to [route], kept clean ([sanitised]); a role reset to the panel's is dropped. */
    fun withRole(role: String, route: Route): RoutePrefs {
        if (role !in Routes.ROLES) return this
        val clean = copy(preset = Routes.CUSTOM, roles = roles + (role to route)).sanitised()
        return if (clean.roles[role] == Route()) clean.copy(roles = clean.roles - role) else clean
    }
}

object Routes {
    const val SAME = "same"
    const val BALANCED = "balanced"
    const val BEST = "best"
    const val CHEAPEST = "cheapest"
    const val CUSTOM = "custom"
    val PRESETS = listOf(SAME, BALANCED, BEST, CHEAPEST, CUSTOM)

    /**
     * The roles a route is chosen for: the ones a model runs (a checker is code). Workers since the provider mix (2026-12,
     * kai: "agents be deepseek"); the other roles keep their own paths and guards (blind work, `KeeperPick`, seats).
     */
    val ROLES = listOf(Roles.SCOUT.name, Roles.WORKER.name, Roles.ADVISOR.name)

    /** [name]'s role among [ROLES]; never a way to start one (an advisor is `consult`'s alone). */
    fun roleOf(name: String): AgentRole? = listOf(Roles.SCOUT, Roles.WORKER, Roles.ADVISOR).firstOrNull { it.name == name }

    /** The families a route may name, by rank in their maker's line-up. */
    val FAMILIES = listOf("haiku", "sonnet", "opus", "fable")

    val EFFORTS = listOf("low", "medium", "high", "xhigh", "max")

    /** A role's name in Settings' routes editor. */
    fun roleWords(role: String): String = when (role) {
        Roles.SCOUT.name -> "Scouts (agents that look things up)"
        Roles.WORKER.name -> "Workers (agents that write)"
        Roles.ADVISOR.name -> "Advisors (consulted on hard calls)"
        else -> role
    }

    /** One route in words, for the editor's line under its controls: what a run will resolve it to. */
    fun routeWords(route: Route): String {
        val on = if (route.connection.isBlank()) "the panel's connection" else "connection '${route.connection}'"
        val model = when {
            route.model.isNotBlank() -> route.model
            route.family.isNotBlank() -> "the newest ${route.family.replaceFirstChar { it.uppercase() }}"
            else -> "its own model"
        }
        return "$model on $on" + (route.effort.takeIf { it.isNotBlank() }?.let { ", thinking $it" } ?: "")
    }

    /** What the presets are called, for Settings and the start dialog. */
    fun words(preset: String): String = when (preset) {
        SAME -> "Same as the panel"
        BALANCED -> "Balanced: scouts and workers on the newest Haiku, advisors on the newest Opus"
        BEST -> "Best: scouts and workers on the newest Sonnet, advisors on the newest Fable"
        CHEAPEST -> "Cheapest: scouts and workers on the newest Haiku, advisors on the newest Sonnet"
        CUSTOM -> "Your own"
        else -> preset
    }

    /** [role]'s route under [prefs]: the preset's, or the person's own; the panel's when it names none. */
    fun routeFor(prefs: RoutePrefs, role: String): Route = when (prefs.preset) {
        BALANCED -> when (role) {
            Roles.ADVISOR.name -> Route(family = "opus", effort = "high")
            else -> Route(family = "haiku", effort = "low")
        }
        BEST -> when (role) {
            Roles.ADVISOR.name -> Route(family = "fable", effort = "high")
            else -> Route(family = "sonnet", effort = "low")
        }
        CHEAPEST -> when (role) {
            Roles.ADVISOR.name -> Route(family = "sonnet")
            else -> Route(family = "haiku", effort = "low")
        }
        CUSTOM -> prefs.roles[role] ?: Route()
        else -> Route()
    }

    /** What a route comes to now: the connection, with the model it resolves to, and its list price when known. */
    sealed interface Resolved {
        data class To(val connection: AiConnection, val model: String, val effort: String, val price: Prices.Price?, val note: String = "") : Resolved {
            /** The model in words, with its price or "price unknown", and [note] when the route's own connection is not here. */
            val words: String get() = "${model.ifBlank { "the connection's default" }} · " + (price?.let { "$${it.input}/$${it.output} per million tokens" } ?: "price unknown") +
                (if (note.isBlank()) "" else " · $note")
        }

        data class Not(val why: String) : Resolved
    }

    /**
     * [route] resolved now: its connection among [connections] (the [panel]'s when it names none), and its model — pinned,
     * or the newest of its family in [live]'s list for that connection (null when it could not be read). A family a list
     * does not hold, or a connection gone, is [Resolved.Not] with why: never a guess at a model.
     */
    fun resolve(route: Route, connections: List<AiConnection>, panel: AiConnection?, live: (AiConnection) -> List<String>?): Resolved {
        // A connection is this device's own (the review of the brain's finish): one not set up here is read as the panel's, said
        // so, never a refusal: another device's choice never stops this one.
        val own = if (route.connection.isBlank()) null else connections.firstOrNull { it.id == route.connection }
        val note = if (route.connection.isNotBlank() && own == null) NOT_HERE else ""
        val on = own ?: panel ?: return Resolved.Not("No connection is set up.")
        val model = when {
            route.model.isNotBlank() -> route.model
            route.family.isNotBlank() -> {
                // A family is Claude's (provider mix, 2026-12): on another maker's connection a preset falls back to the
                // connection's own model and says so — never a silent refusal of the spawn.
                val list = live(on)
                val found = list?.let { newest(it, route.family) }
                when {
                    found != null -> found
                    // Claude's own connections: a family unread or missing is said, never guessed (O.3c).
                    list == null && on.provider in FAMILY_PROVIDERS -> return Resolved.Not("The models ${on.named()} offers could not be read, so the newest ${route.family} is not known.")
                    on.provider in FAMILY_PROVIDERS -> return Resolved.Not("${on.named()} offers no ${route.family} model.")
                    else -> return Resolved.To(on, on.model, route.effort, Prices.of(on), listOf(note, noFamily(on, route.family)).filter { it.isNotBlank() }.joinToString("; "))
                }
            }
            else -> on.model
        }
        return Resolved.To(on, model, route.effort, Prices.of(on, model), note)
    }

    /** The providers whose model lists hold Claude's families: a family is read there, and a list unread is said. */
    val FAMILY_PROVIDERS = setOf("anthropic", "claude-code", "openrouter")

    /** Said when a route names a family [on] does not offer: its own model stands in. */
    fun noFamily(on: AiConnection, family: String): String =
        "${on.named()} offers no ${family.replaceFirstChar { it.uppercase() }}: its own model (${on.model.ifBlank { "its default" }}) instead"

    /**
     * A route inside a Heavy Swarm campaign (`X.md` §9, the provider mix): **the campaign's order decides the connection** —
     * [step], never the route's — and the step's [pinned] model wins over the route's. The route's family or model and its
     * thinking apply on that connection, a family falling back to the connection's own model where it offers none.
     */
    fun inCampaign(route: Route, step: AiConnection, pinned: String): Route =
        route.copy(connection = step.id, model = pinned.ifBlank { route.model }, family = if (pinned.isNotBlank()) "" else route.family)

    /** Said when a route's connection is not set up on this device, so the panel's stands in. */
    const val NOT_HERE = "its own connection is not set up on this device: the panel's instead"

    /**
     * [route] with this device's own connection for [role] ([deviceConnections], `AiPrefs.routeConnections`, never synced):
     * the synced route keeps the family, model and thinking, each device its own connection. A route an older build wrote
     * with a connection in it keeps that one until this device chooses.
     */
    fun onDevice(route: Route, role: String, deviceConnections: Map<String, String>): Route =
        deviceConnections[role]?.let { route.copy(connection = it) } ?: route

    private fun AiConnection.named(): String = label.ifBlank { provider }

    /**
     * The newest model of [family] in [models]: the highest version in its id ("claude-opus-5-5" is 5.5, above
     * "claude-opus-4-8"), a dated id below the same version undated. Null when none is of the family.
     */
    fun newest(models: List<String>, family: String): String? {
        val f = family.lowercase()
        return models.filter { m -> m.lowercase().split('-', '.', '_', ':', '/').contains(f) }
            .maxWithOrNull(compareBy<String>({ version(it, f).getOrElse(0) { 0 } }, { version(it, f).getOrElse(1) { 0 } }, { version(it, f).getOrElse(2) { 0 } }, { if (dated(it)) 0 else 1 }))
    }

    /**
     * What a dollar budget may be counted in for a crew on [panel] whose routes resolved to [routes] (O.3c's review):
     * priced only when every model is, and a plan's app anywhere in it — the panel's or any route's — makes it a plan's,
     * whose dollars the app cannot count. [CrewForm.read]'s `priced` and `plan`.
     */
    fun budgetable(panel: AiConnection, routes: List<Resolved>): Pair<Boolean, Boolean> {
        val to = routes.filterIsInstance<Resolved.To>()
        val priced = Prices.of(panel) != null && to.all { it.price != null }
        val plan = Spend.isPlan(panel.provider) || to.any { Spend.isPlan(it.connection.provider) }
        return priced to plan
    }

    /** The version numbers after the family's name in [id]; a date (eight digits) is not one. */
    private fun version(id: String, family: String): List<Int> {
        val parts = id.lowercase().split('-', '.', '_', ':', '/')
        val at = parts.indexOf(family)
        return parts.drop(at + 1).takeWhile { it.length in 1..3 && it.all(Char::isDigit) }.map { it.toInt() }
    }

    private fun dated(id: String) = id.split('-').any { it.length == 8 && it.all(Char::isDigit) }

    /**
     * What each role's route resolved to the last time the person started a profile, kept on this desk alone
     * (`<data>/ai/run/routes-seen.json`, a bare object): the start dialog says when a route resolves to another model now
     * — "the newest Opus" moves the day a new one appears, and with it what a run costs (the review of the O.3 plan).
     */
    const val SEEN_PATH = "run/routes-seen.json"

    private val SEEN_JSON = Json { ignoreUnknownKeys = true }
    private val SEEN = MapSerializer(String.serializer(), MapSerializer(String.serializer(), String.serializer()))

    fun readSeen(text: String?): Map<String, Map<String, String>> = text?.let { runCatching { SEEN_JSON.decodeFromString(SEEN, it) }.getOrNull() }.orEmpty()

    fun writeSeen(seen: Map<String, Map<String, String>>): String = SEEN_JSON.encodeToString(SEEN, seen)

    /** The roles whose model under [profile] is not what it was when the person last started it: role to (then, now). */
    fun changed(seen: Map<String, Map<String, String>>, profile: String, now: Map<String, String>): Map<String, Pair<String, String>> {
        val then = seen[profile] ?: return emptyMap()
        return now.mapNotNull { (role, model) -> then[role]?.takeIf { it != model }?.let { role to (it to model) } }.toMap()
    }
}

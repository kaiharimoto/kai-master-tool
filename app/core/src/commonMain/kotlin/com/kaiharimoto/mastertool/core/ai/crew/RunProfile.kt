package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.AgentLoop
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.ToolTier
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.prefs.TierCeiling
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * What a crew may do and spend (Phase O, O.2; `docs/phases/O.md` §8.1), the person's and only the person's: Ai may
 * propose one (`profile_propose`, a card), never accept or widen it. It is kept in the crew's log as its first entry, so
 * a restart reads the same limits.
 *
 * Its tiers only ever make the person's stricter: what a call may do under a profile is the stricter of the profile's
 * tier, the person's choice in Settings › Ai and the connection's ceiling ([policy]) — a profile of *Free hand* under a
 * person who turned writing off still writes nothing.
 */
@OptIn(ExperimentalSerializationApi::class)
@Serializable
data class RunProfile(
    val version: Int = VERSION,
    /** A preset's id ([PRESETS]) or the person's own name for it. */
    val name: String = LOOK_ONLY,
    /** Write, outward and destructive as Allow, Ask or Off; reading is always allowed. */
    val tiers: TierCeiling = TierCeiling(write = TierPrefs.OFF, outward = TierPrefs.OFF, destructive = TierPrefs.OFF),
    /** What it may touch: "deck:<id>", "web:<id>", "world:*" … Empty is nothing named: reading only, by the tiers. */
    val scope: List<String> = emptyList(),
    /** Writing card effects (§9): never a preset's decision, the person's in every profile. Starts at Ask. */
    val writeEffects: String = TierPrefs.ASK,
    /**
     * O.4e: with [writeEffects] Allow, the most cards' effects the crew may have written without asking, over its whole run
     * (0: none). The person's, in every profile.
     */
    val effectsBudget: Int = 0,
    val budget: RunBudget = RunBudget(),
    /** Agents at work at once, and how deep they may start others: never above [CrewBounds]. */
    val parallel: Int = 4,
    val depth: Int = 2,
    /** When an agent needs the person: wait in the tray, assume and say so, or ask the agent that started it. */
    val asks: String = WAIT,
    /** Go on by itself after the app restarts. */
    val resume: Boolean = false,
    /**
     * Consults each task may make (O.3a), within [ConsultBrief.MOST_CAP]; debited from the budget like any task. Never written
     * at its default, so a schedule's print — what the desk said yes to — is the same as before it existed.
     */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val consults: Int = ConsultBrief.DEFAULT_CAP,
    /**
     * The parts the work is made of (G1, IMPROVEMENTS #1): while one is not marked done in the root's plan and budget remains,
     * the supervisor cues the root to carry on ([CrewCarryOn]). Never written empty, so an older profile's print is unchanged.
     */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val parts: List<String> = emptyList(),
    /**
     * The rounds of tools the crew's root may take in one answer (G1, IMPROVEMENTS #12): 0 is the panel's own
     * (`AgentLoop.MAX_STEPS`). Within [ROOT_STEPS_MAX]; never written at 0.
     */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val rootSteps: Int = 0,
    /**
     * Nothing from outside the app (IMPROVEMENTS #74, crew 1054d497): the root and every agent are offered no tool that
     * brings outside words in ([Taint.readsOutside]: the web, rulings sites, the community's lists, a course's kept pages and
     * replays), the provider's own search is off, and the outward tier is Off — so what the crew writes from the app and the
     * person's own words stays an inside write. Only ever narrows; never written false, so an older profile's print is
     * unchanged, and an older build that drops it still holds the outward tier Off ([sanitised]).
     */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val insideOnly: Boolean = false,
) {
    /** Unknown words read as the strictest, numbers within the engine's bounds: a profile from anywhere is safe to run. */
    fun sanitised(bounds: CrewBounds = CrewBounds()): RunProfile = copy(
        version = VERSION,
        name = name.trim().take(60).ifBlank { LOOK_ONLY },
        tiers = TierCeiling(
            strictest(tiers.write),
            if (insideOnly) TierPrefs.OFF else strictest(tiers.outward),
            strictest(tiers.destructive).let { if (it == TierPrefs.ALLOW) TierPrefs.ASK else it },
        ),
        scope = scope.map { it.trim() }.filter { it.isNotEmpty() }.distinct().take(50),
        writeEffects = strictest(writeEffects),
        budget = budget.sanitised(),
        parallel = parallel.coerceIn(1, bounds.atOnceApi),
        depth = depth.coerceIn(1, bounds.depth),
        asks = asks.takeIf { it in ASKS } ?: WAIT,
        consults = consults.coerceIn(0, ConsultBrief.MOST_CAP),
        parts = parts.map { it.trim().take(PART_MAX) }.filter { it.isNotEmpty() }.distinct().take(PARTS_MAX),
        rootSteps = rootSteps.coerceIn(0, ROOT_STEPS_MAX),
    )

    /**
     * What a call of [tier] may do under this profile, for a person whose settings are [prefs], on [connection]: the
     * strictest of the three. Destructive is never Allow unattended (§8.2): [sanitised] keeps it at Ask at most.
     */
    fun policy(tier: ToolTier, prefs: AiPrefs, connection: AiConnection?): String {
        val person = ToolTiers.policy(tier, prefs, connection)
        val mine = sanitised().tiers
        return when (tier) {
            ToolTier.READ -> person
            ToolTier.WRITE -> TierCeiling.stricter(person, mine.write)
            ToolTier.OUTWARD -> TierCeiling.stricter(person, mine.outward)
            ToolTier.DESTRUCTIVE -> TierCeiling.stricter(person, mine.destructive)
        }
    }

    /** Whether this is a profile for the deck [deckId] and for no other: of decks, its scope names that one alone. */
    fun studies(deckId: String): Boolean = "*" !in scope && scope.filter { it.startsWith("deck:") || it.startsWith("decks:") } == listOf("deck:$deckId")

    /**
     * Why a change may not be made under this profile's scope, or null when it may (O.2a's review): its [targets] are what
     * the tool declares it touches (`ScopeTargets.of`); null — a tool with no declaration — touches what no scope names.
     * Every target must be in the scope; "*" is everything. An empty target (no deck open, no web in view) is never in it.
     */
    fun scopeRefusal(targets: List<String>?): String? {
        val sc = sanitised().scope
        if ("*" in sc) return null
        if (targets != null && targets.isNotEmpty() && targets.all { t -> t in sc && !t.endsWith(":") }) return null
        val allowed = sc.joinToString { it.substringAfter(':') }.ifEmpty { "nothing" }
        return "This swarm may change only what its profile names ($allowed): that change is outside it."
    }

    /**
     * What this crew may change, in words for its root's brief and the operator's answer (the study crew that wrote nothing,
     * 2026-12-08): nothing when the scope names nothing, anything its tiers allow under "*", else each target — a deck by
     * [deckName] where that knows it. Information only: the host holds every change to the scope ([scopeRefusal]).
     */
    fun mayChange(deckName: (String) -> String? = { null }): String {
        val sc = sanitised().scope
        return when {
            "*" in sc -> "anything its tiers allow"
            sc.isEmpty() -> "nothing: it reads only"
            else -> sc.joinToString { t ->
                if (t.startsWith("deck:")) deckName(t.removePrefix("deck:"))?.let { "the deck $it" } ?: t else t
            }
        }
    }

    /**
     * Whether [tool] is closed to this crew because it brings outside words in (IMPROVEMENTS #74): under [insideOnly], every
     * tool [Taint.readsOutside] names — a course's kept pages and the replay library too, which no tier names.
     */
    fun barsOutside(tool: String): Boolean = insideOnly && Taint.readsOutside(tool.removePrefix("mcp__neue__"))

    /**
     * Whether a run under this profile may reach the provider's own web (`TurnRequest.serverWeb`): only where its outward
     * tier, the person's and the connection's all allow the outside without asking (IMPROVEMENTS #74). A profile whose outward
     * tier is Off — Look only, or nothing from outside — has none, as it has no `web_search`.
     */
    fun serverWeb(prefs: AiPrefs, connection: AiConnection?): Boolean =
        !insideOnly && policy(ToolTier.OUTWARD, prefs, connection) == TierPrefs.ALLOW

    /**
     * Whether [spec] is offered to the crew's root (IMPROVEMENTS #74): never a tool that needs the outside where this profile
     * turns it off, nor one [barsOutside] closes. The host refuses both besides, whatever is offered.
     */
    fun offersOutward(spec: ToolSpec, prefs: AiPrefs, connection: AiConnection?): Boolean =
        !barsOutside(spec.name) && (ToolTier.OUTWARD !in ToolTiers.tiersOf(spec, null) || policy(ToolTier.OUTWARD, prefs, connection) != TierPrefs.OFF)

    /** The rounds the root may take in one answer: [rootSteps], or the panel's own when 0. */
    val rootRounds: Int get() = if (rootSteps > 0) rootSteps else AgentLoop.MAX_STEPS

    /** True when [other] gives nothing this one does not: the only change Ai's proposals may make to one in use. */
    fun narrows(other: RunProfile): Boolean {
        val a = sanitised()
        val b = other.sanitised()
        return a.tiers.within(b.tiers) && strict(a.writeEffects) >= strict(b.writeEffects) && a.effectsBudget <= b.effectsBudget && a.scope.toSet().let { s -> b.scope.containsAll(s) || "*" in b.scope } &&
            a.parallel <= b.parallel && a.depth <= b.depth && a.budget.within(b.budget) && (!a.resume || b.resume) &&
            a.rootRounds <= b.rootRounds && (a.insideOnly || !b.insideOnly)
    }

    /**
     * Whether the person is asked near the end of the budget: not on Overnight nor in a campaign's unit, which use the whole of it
     * unattended (kai, 2026-12).
     */
    val asksNearEnd: Boolean get() = name != OVERNIGHT && name != CAMPAIGN

    companion object {
        const val VERSION = 1

        /** A root's rounds in one answer at most (G1): the budget still bounds the run. */
        const val ROOT_STEPS_MAX = 400
        const val PARTS_MAX = 40
        const val PART_MAX = 200

        /** The host's word to a crew started with nothing from outside (IMPROVEMENTS #74). */
        const val INSIDE_ONLY_REFUSAL = "This swarm was started to read nothing from outside the app: no web, rulings sites, " +
            "community lists, course pages or replays. Work from the app and the person's own words, and say in your report what " +
            "an outside source would have settled."

        /**
         * Tools whose only write is a proof the app computed — a check's record, never the model's words — which a crew's
         * profile never blocks (the review of the W.2 plan, 6): the person's own tiers still do, as for any write.
         */
        val PROOF_TOOLS: Set<String> = setOf("playbook_check", "brain_check")

        const val LOOK_ONLY = "look-only"
        const val STUDY = "study"
        const val FREE_HAND = "free-hand"
        const val OVERNIGHT = "overnight"

        /** The profile of a Heavy Swarm campaign's unit, which is no preset. */
        const val CAMPAIGN = "heavy-swarm"

        const val WAIT = "wait"
        const val ASSUME = "assume"
        const val PARENT = "parent"
        val ASKS = listOf(WAIT, ASSUME, PARENT)

        private fun strictest(word: String): String = word.takeIf { it in TierPrefs.POLICIES } ?: TierPrefs.OFF
        private fun strict(word: String): Int = when (word) {
            TierPrefs.ALLOW -> 0
            TierPrefs.ASK -> 1
            else -> 2
        }

        /**
         * The presets, each a starting point the person edits (§8.1). None decides the engine: [writeEffects] is the
         * person's last choice, handed in.
         */
        fun preset(id: String, writeEffects: String = TierPrefs.ASK, deck: String? = null, deckWeb: String? = null): RunProfile = when (id) {
            // A deck in a web keeps its notes in the web's file: Study may write those notes, never the web itself.
            STUDY -> RunProfile(
                name = STUDY,
                tiers = TierCeiling(write = TierPrefs.ALLOW, outward = TierPrefs.ALLOW, destructive = TierPrefs.OFF),
                scope = listOfNotNull(deck?.let { "deck:$it" }, deckWeb?.takeIf { deck != null }?.let { ScopeTargets.notes(it) }),
                writeEffects = writeEffects,
                budget = RunBudget(RunBudget.CLOCK, minutes = 60),
            )
            FREE_HAND -> RunProfile(
                name = FREE_HAND,
                tiers = TierCeiling(write = TierPrefs.ALLOW, outward = TierPrefs.ALLOW, destructive = TierPrefs.ASK),
                scope = listOf("*"),
                writeEffects = writeEffects,
                budget = RunBudget(RunBudget.CLOCK, minutes = 60),
            )
            OVERNIGHT -> RunProfile(
                name = OVERNIGHT,
                tiers = TierCeiling(write = TierPrefs.ALLOW, outward = TierPrefs.ALLOW, destructive = TierPrefs.OFF),
                scope = listOf("*"),
                writeEffects = writeEffects,
                budget = RunBudget(RunBudget.CLOCK, minutes = 8 * 60),
                asks = ASSUME,
                resume = true,
                // An overnight root works long answers (IMPROVEMENTS #12): its budget, not 24 rounds, is what ends it.
                rootSteps = 200,
            )
            else -> RunProfile(name = LOOK_ONLY, writeEffects = writeEffects, budget = RunBudget(RunBudget.CLOCK, minutes = 30))
        }.sanitised()

        val PRESETS = listOf(LOOK_ONLY, STUDY, FREE_HAND, OVERNIGHT)

        private val JSON = Json { ignoreUnknownKeys = true; encodeDefaults = true }

        fun encode(p: RunProfile): String = JSON.encodeToString(serializer(), p)

        /** Forgiving: a profile that cannot be read is Look only, the strictest, never an error. */
        fun decode(text: String?): RunProfile =
            text?.let { runCatching { JSON.decodeFromString(serializer(), it) }.getOrNull() }?.sanitised() ?: preset(LOOK_ONLY)
    }
}

/**
 * What a crew may spend (kai: "a time, or a certain amount of usage … or … pricing"): nothing set, a wall clock, a share
 * of a plan's limit, or dollars. Held by the engine in code ([CrewBudget]); never a word in a prompt.
 */
@Serializable
data class RunBudget(
    val kind: String = NONE,
    val minutes: Int = 0,
    /** Points of the plan's week, 1–100: "this run may use up to 20 % of your week". */
    val planPercent: Int = 0,
    val dollars: Double = 0.0,
) {
    fun sanitised(): RunBudget = when (kind) {
        CLOCK -> RunBudget(CLOCK, minutes = minutes.coerceIn(1, 7 * 24 * 60))
        PLAN -> RunBudget(PLAN, planPercent = planPercent.coerceIn(1, 100))
        DOLLARS -> RunBudget(DOLLARS, dollars = dollars.takeIf { it.isFinite() }?.coerceIn(0.01, 10_000.0) ?: 1.0)
        else -> RunBudget()
    }

    /** True when this budget allows no more than [other]: the same kind, no larger, or [other] is none. */
    fun within(other: RunBudget): Boolean {
        val a = sanitised()
        val b = other.sanitised()
        return when {
            b.kind == NONE -> true
            a.kind != b.kind -> false
            else -> a.minutes <= b.minutes && a.planPercent <= b.planPercent && a.dollars <= b.dollars
        }
    }

    /** In words, for the start dialog and the crew's line. */
    val words: String get() = when (sanitised().kind) {
        CLOCK -> "${sanitised().minutes} minutes"
        PLAN -> "${sanitised().planPercent} % of the plan's week"
        DOLLARS -> "$" + ((sanitised().dollars * 100).toLong() / 100.0).let { if (it == it.toLong().toDouble()) it.toLong().toString() else it.toString() }
        else -> "no limit set"
    }

    companion object {
        const val NONE = "none"
        const val CLOCK = "clock"
        const val PLAN = "plan"
        const val DOLLARS = "dollars"
    }
}

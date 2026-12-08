package com.kaiharimoto.neue.ai.crew

import com.kaiharimoto.neue.ai.ModelPicker
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.providers.ModelNames
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.duel.effects.FxCost
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.crew.CrewForm
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.Route
import com.kaiharimoto.mastertool.core.ai.crew.Routes
import com.kaiharimoto.neue.ai.use
import com.kaiharimoto.neue.kit.MuSelect
import com.kaiharimoto.neue.kit.MuSwitch
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.kit.BtnVariant
import com.kaiharimoto.neue.kit.FieldLabel
import com.kaiharimoto.neue.kit.Help
import com.kaiharimoto.neue.kit.MuButton
import com.kaiharimoto.neue.kit.MuDialog
import com.kaiharimoto.neue.kit.MuInput
import com.kaiharimoto.neue.kit.Segmented
import com.kaiharimoto.neue.kit.Small
import com.kaiharimoto.neue.theme.Mu

/** A crew Ai proposed (`profile_propose`, O.2): the start dialog's first values, nothing more. */
data class CrewProposal(val brief: String, val preset: String, val minutes: Int? = null, val dollars: Double? = null)

/**
 * A crew started by the person (Phase O, O.2; `docs/phases/O.md` §8.1): what to do, a preset to start from and the
 * budget, read by core's [CrewForm] — the profile is the person's, set here and nowhere else. It begins a new conversation whose
 * agents run under it, held by the engine in code. Desk only: runs are the desk's (kai, 2026-11-30).
 */
@Composable
fun CrewStartDialog(ai: AiState) {
    if (!ai.crewStartOpen) return
    val c = Mu.colors
    // Ai's proposal, when there is one, fills it in; the person's edits and Start are the only way it runs.
    val p = ai.crewProposal
    var brief by remember(p) { mutableStateOf(p?.brief.orEmpty()) }
    var preset by remember(p) { mutableStateOf(p?.preset?.takeIf { it in CrewForm.OFFERED } ?: RunProfile.LOOK_ONLY) }
    var kind by remember(p) { mutableStateOf(if (p?.dollars != null && p.minutes == null) RunBudget.DOLLARS else RunBudget.CLOCK) }
    var minutes by remember(p) { mutableStateOf((p?.minutes ?: 30).toString()) }
    var dollars by remember(p) { mutableStateOf(p?.dollars?.toString() ?: "2") }
    var effects by remember(p) { mutableStateOf(TierPrefs.ASK) }
    var effectCards by remember(p) { mutableStateOf("") }
    // Nothing from outside the app (IMPROVEMENTS #74): the person's, never a preset's or a proposal's; off by default.
    var insideOnly by remember(p) { mutableStateOf(false) }
    // The form read by core (CrewForm): a profile the engine can hold, or why not — never a quiet default.
    val connection = ai.prefs.connection
    // Each agent's model as its route resolves now (O.3c): said, priced or "price unknown", before the person starts.
    var routes by remember { mutableStateOf<Map<String, Routes.Resolved>?>(null) }
    LaunchedEffect(connection, ai.prefs.routes, ai.prefs.routeConnections) {
        routes = connection?.let { panel -> Routes.ROLES.associateWith { role -> ai.crews.route(Routes.roleOf(role), panel) } }
    }
    // A budget in dollars needs every model priced, and no plan's app anywhere in the crew (O.3c's review).
    val (priced, plan) = connection?.let { Routes.budgetable(it, routes.orEmpty().values.toList()) } ?: (false to false)
    val read = CrewForm.read(
        CrewForm.Fields(brief, preset, kind, minutes, dollars, ai.h.builder.deckId, ai.h.builder.deckId?.let { ai.h.webs.library.webOf(it)?.id }, effects, effectCards, insideOnly),
        priced = priced,
        plan = plan,
    )
    val unrouted = routes.orEmpty().entries.firstOrNull { it.value is Routes.Resolved.Not }
    val why = when {
        !ai.crews.here -> "Crews run on the desktop app."
        connection == null -> "Set up a connection first."
        ai.running -> "Wait for the answer under way."
        unrouted != null -> "The ${unrouted.key}s' model: " + (unrouted.value as Routes.Resolved.Not).why
        else -> read.refusal
    }
    val presetLabel = read.profile?.name ?: preset
    val seen = remember(ai.crewStartOpen) { Routes.readSeen(ai.files.read(Routes.SEEN_PATH)) }
    val models = routes.orEmpty().mapNotNull { (r, v) -> (v as? Routes.Resolved.To)?.let { r to it.model } }.toMap()
    val changed = Routes.changed(seen, presetLabel, models)
    val close = {
        ai.crewStartOpen = false
        ai.crewProposal = null
    }
    MuDialog(
        title = if (p != null) "${ai.name} proposes a crew" else "Start a crew",
        onDismiss = close,
        width = 560.dp,
        description = "${ai.name} works on it with agents of its own, at once. What they may do and spend is yours, set here; " +
            "they never go past your settings in Settings › Ai.",
        footer = {
            MuButton("Cancel", close, variant = BtnVariant.SECONDARY)
            MuButton("Start", {
                val profile = read.profile
                if (profile != null) {
                    close()
                    // What each route came to as the person said yes, to say next time if it moves.
                    ai.files.write(Routes.SEEN_PATH, Routes.writeSeen(seen + (profile.name to models)))
                    ai.startCrew(brief, profile)
                }
            }, variant = BtnVariant.PRIMARY, enabled = why == null, reason = why)
        },
    ) {
        Column(Modifier.fillMaxWidth().padding(top = 8.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Column {
                FieldLabel("What to do")
                MuInput(brief, { brief = it }, Modifier.fillMaxWidth(), placeholder = "Find the three lists that beat Labrynth most at regionals this month")
            }
            Column {
                FieldLabel("Start from")
                Segmented(preset, CrewForm.OFFERED, ::presetName, { preset = it }, small = true)
                Help(presetWords(preset), Modifier.padding(top = 4.dp))
            }
            Column {
                FieldLabel("Budget")
                Segmented(kind, listOf(RunBudget.CLOCK, RunBudget.DOLLARS, RunBudget.PLAN), { budgetName(it) }, { kind = it }, small = true)
                when (kind) {
                    RunBudget.CLOCK -> MuInput(minutes, { minutes = it.filter(Char::isDigit).take(4) }, Modifier.padding(top = 6.dp), placeholder = "minutes", mono = true)
                    RunBudget.DOLLARS -> MuInput(dollars, { dollars = it.filter { ch -> ch.isDigit() || ch == '.' }.take(7) }, Modifier.padding(top = 6.dp), placeholder = "dollars", mono = true)
                    else -> Unit
                }
                // Why Start is closed, said under the budget it is about.
                read.refusal?.takeIf { brief.isNotBlank() }?.let { Small(it, Modifier.padding(top = 6.dp), color = c.ink) }
                Help(
                    "At four fifths of it you are asked once whether to go on; at the end every agent writes its report and stops. " +
                        "What a run used is never refunded: Undo takes back what it wrote, not what it spent.",
                    Modifier.padding(top = 6.dp),
                )
            }
            Column {
                // Who orchestrates (the provider mix, 2026-12): the panel's connection, which the crew's root conversation runs
                // on and decides on. Changed here as the quick settings change it.
                FieldLabel("Orchestrator")
                MuSelect(connection?.id.orEmpty(), ai.prefs.connections.map { it.id }, { id ->
                    ai.prefs.connections.firstOrNull { it.id == id }?.let { cn -> cn.label.ifBlank { Providers.byId(cn.provider)?.label ?: cn.provider } + " · " + ModelNames.shortLabel(cn.model, cn.provider) } ?: "None set up"
                }, { id -> if (id != connection?.id) ai.use(id) }, small = true)
                Help("It decides and gives the agents their work; it is the panel's connection, so this changes the panel's too.", Modifier.padding(top = 4.dp))
                // Its model (2026-12, kai: "I can't choose fable 5.2 as my orchestrator"): the quick settings' picker, the
                // connection's own model changed as there.
                connection?.let { cn -> Column(Modifier.padding(top = 6.dp)) { ModelPicker(ai, cn, small = true, label = "Orchestrator's model") } }
            }
            Column {
                FieldLabel("Agents' models")
                Help(Routes.words(ai.prefs.routes.preset) + " · Settings › Ai › Agents' models")
                // Each kind of agent's route, editable here (the provider mix): the same settings as Settings' editor, by the
                // person's click, never a field of the profile Ai may propose.
                MuSelect(ai.prefs.routes.preset, Routes.PRESETS, { Routes.words(it).substringBefore(':') }, { pr ->
                    ai.h.neue.update { it.copy(ai = it.ai.copy(routes = if (pr == Routes.CUSTOM) it.ai.routes.custom() else it.ai.routes.copy(preset = pr))) }
                }, Modifier.padding(top = 4.dp), small = true)
                if (ai.prefs.routes.preset == Routes.CUSTOM) {
                    Routes.ROLES.forEach { role ->
                        val shown = Routes.onDevice(ai.prefs.routes.roles[role] ?: Route(), role, ai.prefs.routeConnections)
                        Column(Modifier.padding(top = 6.dp)) {
                            RouteEditor(ai, role, shown) { r ->
                                ai.h.neue.update {
                                    it.copy(ai = it.ai.copy(
                                        routes = it.ai.routes.withRole(role, r.copy(connection = "")),
                                        routeConnections = it.ai.routeConnections + (role to r.connection),
                                    ))
                                }
                            }
                        }
                    }
                }
                val r = routes
                if (r == null) {
                    Small("Reading what each resolves to…", Modifier.padding(top = 4.dp))
                } else {
                    r.forEach { (role, v) ->
                        val words = when (v) {
                            is Routes.Resolved.To -> v.words
                            is Routes.Resolved.Not -> v.why
                        }
                        Small("${role.replaceFirstChar { it.uppercase() }}s: $words", Modifier.padding(top = 4.dp))
                    }
                    changed.forEach { (role, was) ->
                        Small("Changed since you last started this: ${role}s now run on ${was.second}, not ${was.first}.", Modifier.padding(top = 4.dp), color = c.ink)
                    }
                }
            }
            // Nothing from outside the app (IMPROVEMENTS #74): held in code for the root and every agent, whatever the brief says.
            Column {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    MuSwitch(insideOnly, { insideOnly = it }, label = "Nothing from outside the app")
                    Small("Nothing from outside the app", color = c.ink)
                }
                Help(
                    if (insideOnly) {
                        "No web, no rulings or community lists, no course pages, no provider's own search, for the crew and every " +
                            "agent. What it writes from your own words and the app's stays an inside write: kept by the review, never " +
                            "waiting on your Keep for an outside source."
                    } else {
                        "Off: it may read outside as its preset and Settings › Ai allow, and a write made after that waits for your Keep."
                    },
                    Modifier.padding(top = 4.dp),
                )
            }
            // Card effects under this crew (O.4e): the person's choice in every preset, Ask by default.
            Segmented(effects, TierPrefs.POLICIES, { w -> when (w) { TierPrefs.ALLOW -> "Write effects"; TierPrefs.OFF -> "No effects"; else -> "Ask me" } }, { effects = it }, small = true)
            if (effects == TierPrefs.ALLOW) MuInput(effectCards, { effectCards = it.filter(Char::isDigit).take(3) }, Modifier.padding(top = 6.dp), placeholder = "cards", mono = true)
            Help(
                when (effects) {
                    TierPrefs.ALLOW -> "It may ask for up to that many cards' effects without asking you first" +
                        (effectCards.toIntOrNull()?.takeIf { it > 0 }?.let { n -> " — " + effectsCost(ai, n) } ?: "") +
                        ". The crew asks; the writing starts when you open Effects, and is spent there, not from the crew's budget. " +
                        "What is written for its ask is Ai's script until you play it: a line checked through one says so, never \"checked\"."
                    TierPrefs.OFF -> "It writes no card effects: it says in its report which would help."
                    else -> "It asks in the Questions tray before any card's effects are written, with what it would cost."
                },
            )
        }
    }
}

private fun presetName(id: String): String = when (id) {
    RunProfile.STUDY -> "Study this deck"
    RunProfile.FREE_HAND -> "Free hand"
    RunProfile.OVERNIGHT -> "Overnight"
    else -> "Look only"
}

private fun presetWords(id: String): String = when (id) {
    RunProfile.STUDY -> "Writes about the open deck and reaches the web; a change to another deck or web is refused. Deletes nothing."
    RunProfile.FREE_HAND -> "Writes and reaches the web anywhere; asks before deleting."
    RunProfile.OVERNIGHT -> "Runs unattended for hours. Where it would need you it makes its own assumption and says it in its " +
        "report. It resumes after a restart, never deletes, and every write it makes waits in the review for your Keep or Undo. Minutes only."
    else -> "Reads the app and nothing else."
} + " Never more than Settings › Ai allows."

private fun budgetName(kind: String): String = when (kind) {
    RunBudget.CLOCK -> "Minutes"
    RunBudget.DOLLARS -> "Dollars"
    else -> "Plan's week"
}

/** O.4e (the review of slice g): what [cards] cards' effects would cost on the connection in use, as the Effects app says it. */
private fun effectsCost(ai: AiState, cards: Int): String {
    val c = ai.prefs.connection
    val per = FxCost.perCard(ai.h.effects.asked, c?.model)
    val price = c?.let { Prices.of(it) }
    return "up to $cards cards, " + FxCost.words(FxCost.estimate(cards, per, price))
}

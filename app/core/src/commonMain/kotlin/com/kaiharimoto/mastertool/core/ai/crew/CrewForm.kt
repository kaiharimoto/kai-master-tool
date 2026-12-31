package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.usage.Dollars
import com.kaiharimoto.mastertool.core.prefs.TierPrefs

/**
 * The crew start dialog's form, read (Phase O, O.2a's review): a profile the engine can hold, or why not. The dialog only
 * renders this; nothing it shows may be a promise the engine does not keep.
 *
 * A budget must be one the engine can measure: minutes or dollars as typed (never a blank or a zero quietly made 1), and
 * dollars only on a connection whose calls the app can price — a plan's app reports an API-price figure, not the plan's
 * bill, and a model with no price could not be counted. A plan's share waits for a reading of the plan (`PlanUsage`).
 */
object CrewForm {
    data class Fields(
        val brief: String,
        val preset: String,
        /** [RunBudget.CLOCK], [RunBudget.DOLLARS] or [RunBudget.PLAN]. */
        val kind: String,
        val minutes: String,
        val dollars: String,
        /** The deck open in the builder, for the Study preset's scope. */
        val deck: String?,
        /** The web the open deck belongs to, if any: its notes are kept in that web's file. */
        val deckWeb: String? = null,
        /** O.4e: card effects under this crew — Off, Ask or Allow — the person's in every preset. */
        val writeEffects: String = TierPrefs.ASK,
        /** O.4e: with Allow, how many cards' effects the crew may have written, as typed. */
        val effectsCards: String = "",
        /** IMPROVEMENTS #74: nothing from outside the app, for the root and every agent ([RunProfile.insideOnly]). */
        val insideOnly: Boolean = false,
    )

    /** What the form reads as: a [profile] to start, or a [refusal] in words. */
    data class Read(val profile: RunProfile? = null, val refusal: String? = null)

    /** The presets the dialog offers: Overnight since kai's word of 2026-12-01 (asks ASSUME, resumes, deletes nothing). */
    val OFFERED = listOf(RunProfile.LOOK_ONLY, RunProfile.STUDY, RunProfile.FREE_HAND, RunProfile.OVERNIGHT)

    /**
     * The minutes the dialog and the phone begin [preset] on: the ones [kept] from its last start; else a night's for Overnight
     * (B1399), half an hour for the others. A half hour kept for Overnight is what the dialog itself had left there before, not
     * the person's.
     */
    fun minutesFor(preset: String, kept: Int? = null): Int {
        val night = preset == RunProfile.OVERNIGHT
        return kept?.takeIf { it > 0 && !(night && it == MINUTES) } ?: if (night) RunProfile.preset(preset).budget.minutes else MINUTES
    }

    /** The minutes in the form once [to] is chosen where [from] was: that preset's own, unless the person typed others. [night]: the ones kept for Overnight. */
    fun chosen(minutes: String, from: String, to: String, night: Int? = null): String {
        fun own(preset: String) = minutesFor(preset, night.takeIf { preset == RunProfile.OVERNIGHT }).toString()
        return if (minutes.isBlank() || minutes.trim() == own(from)) own(to) else minutes
    }

    /**
     * [priced]: the connection's calls can be priced at list prices. [plan]: the connection is a plan's command-line app.
     */
    fun read(f: Fields, priced: Boolean, plan: Boolean): Read {
        if (f.brief.isBlank()) return Read(refusal = "Say what the swarm should do.")
        if (f.preset !in OFFERED) return Read(refusal = "Choose where to start from.")
        if (f.preset == RunProfile.STUDY && f.deck.isNullOrBlank()) return Read(refusal = "Study this deck needs a saved deck open in the builder.")
        // Overnight runs unattended for hours: it is held to a clock the person set, never money or an open end.
        if (f.preset == RunProfile.OVERNIGHT && f.kind != RunBudget.CLOCK) return Read(refusal = "Overnight runs to a time you set: choose minutes.")
        val budget = when (f.kind) {
            RunBudget.CLOCK -> {
                val m = f.minutes.trim().toIntOrNull()
                if (m == null || m <= 0) return Read(refusal = "Say how many minutes it may take.")
                if (m > MAX_MINUTES) return Read(refusal = "At most ${MAX_MINUTES / 60} hours.")
                RunBudget(RunBudget.CLOCK, minutes = m)
            }
            RunBudget.DOLLARS -> {
                if (plan) return Read(refusal = "A plan is not billed by the call: its app's figure is at API prices, not your plan's bill. Choose minutes.")
                if (!priced) return Read(refusal = "This connection's model has no price the app knows, so dollars could not be counted. Choose minutes.")
                val sum = Dollars.read(f.dollars)
                if (sum == Dollars.Read.Unclear) return Read(refusal = Dollars.UNCLEAR)
                val d = ((sum as? Dollars.Read.Sum)?.cents ?: 0L) / 100.0
                if (d <= 0.0) return Read(refusal = "Say how many dollars it may spend.")
                if (d > MAX_DOLLARS) return Read(refusal = "At most $${MAX_DOLLARS.toInt()}.")
                RunBudget(RunBudget.DOLLARS, dollars = d)
            }
            RunBudget.PLAN -> return Read(refusal = "A share of a plan's week needs the plan's own reading, which the app cannot make yet. Choose minutes.")
            else -> return Read(refusal = "Choose a budget.")
        }
        // Card effects (O.4e): Allow needs a number of cards, never an open end; Ask and Off take none.
        val effects = f.writeEffects.takeIf { it in TierPrefs.POLICIES } ?: TierPrefs.ASK
        val cards = if (effects == TierPrefs.ALLOW) {
            val n = f.effectsCards.trim().toIntOrNull()
            if (n == null || n <= 0) return Read(refusal = "Say how many cards' effects it may write.")
            if (n > MAX_EFFECT_CARDS) return Read(refusal = "At most $MAX_EFFECT_CARDS cards' effects per swarm.")
            n
        } else 0
        return Read(
            profile = RunProfile.preset(f.preset, writeEffects = effects, deck = f.deck, deckWeb = f.deckWeb)
                .copy(budget = budget, effectsBudget = cards, insideOnly = f.insideOnly).sanitised(),
        )
    }

    private const val MINUTES = 30
    const val MAX_MINUTES = 24 * 60
    const val MAX_EFFECT_CARDS = 60
    const val MAX_DOLLARS = 500.0
}

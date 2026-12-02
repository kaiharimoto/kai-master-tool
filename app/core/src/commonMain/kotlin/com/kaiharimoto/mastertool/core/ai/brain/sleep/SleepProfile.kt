package com.kaiharimoto.mastertool.core.ai.brain.sleep

import kotlinx.serialization.Serializable

/**
 * Sleep with Ai's own profile (`W.md` §12.6–12.7's "a profile of its own beyond the minutes", 2026-12): how long it may run,
 * what it may spend, on which connection and how hard it thinks, and which of its parts run — the merges of near-duplicates
 * and the distils of a label. A safeguard: the person's alone (`AiSettings.GUARDS`), since it chooses what a sleep spends.
 * Every op still waits for the person's Keep (`W.md` §13.7), whatever the profile.
 */
@Serializable
data class SleepProfile(
    /** The minutes a sleep with Ai may run; what it did not reach is said, never half-done. */
    val minutes: Int = 10,
    /** A cap at list prices, in dollars; 0 is none. A cap needs a priced model: one the price list does not know refuses. */
    val dollars: Double = 0.0,
    /** The connection the sweep runs on, by id; "" is the panel's. */
    val connection: String = "",
    /** How hard the sweep thinks: one of `EFFORTS`; "medium" as before the profile. */
    val effort: String = "medium",
    /** Whether the sweep proposes merges of near-duplicate entries. */
    val merges: Boolean = true,
    /** Whether the sweep proposes distils of a label's entries. */
    val distils: Boolean = true,
) {
    fun sanitised(): SleepProfile = copy(
        minutes = minutes.coerceIn(1, MAX_MINUTES),
        dollars = dollars.takeIf { it.isFinite() && it > 0.0 }?.coerceIn(0.01, 1_000.0) ?: 0.0,
        connection = connection.trim().take(80),
        effort = effort.takeIf { it in EFFORTS } ?: "medium",
    ).let { if (!it.merges && !it.distils) it.copy(merges = true) else it }

    /** True once [spent] dollars reach the cap. */
    fun capReached(spent: Double): Boolean = dollars > 0.0 && spent >= dollars

    /** In words, for the brain's dialog and Settings. */
    fun words(connectionName: String = ""): String {
        val parts = listOfNotNull("merges".takeIf { merges }, "distils".takeIf { distils }).joinToString(" and ")
        val cap = if (dollars > 0.0) ", at most $" + dollarsText(dollars) else ""
        val on = if (connection.isBlank()) "the panel's connection" else connectionName.ifBlank { "connection '$connection'" }
        return "$minutes min$cap · $parts · on $on, thinking $effort"
    }

    companion object {
        const val MAX_MINUTES = 240
        val EFFORTS = listOf("low", "medium", "high", "xhigh", "max")

        /** Why a sleep on [profile] cannot start when its model is [priced] or not: a cap needs a price. Null when it may. */
        fun refusal(profile: SleepProfile, priced: Boolean): String? =
            if (profile.dollars > 0.0 && !priced) "Sleep's spending cap needs a model the price list knows: lift the cap or choose a priced connection in Settings › Ai › Sleep." else null

        private fun dollarsText(d: Double): String {
            val cents = kotlin.math.round(d * 100).toLong()
            return "${cents / 100}." + (cents % 100).toString().padStart(2, '0')
        }
    }
}

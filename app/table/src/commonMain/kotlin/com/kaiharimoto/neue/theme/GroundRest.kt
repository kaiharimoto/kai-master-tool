package com.kaiharimoto.neue.theme

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import com.kaiharimoto.neue.kit.Ambient
import kotlinx.coroutines.flow.first

/**
 * Material's ground yields (`docs/neue-ui/MATERIAL.md` §6): it holds its frame, as at rest but without [Ambient],
 * while a card is carried, a list or the pool scrolls, the deck re-fits or zen arranges, and while the app is past its
 * memory warning. Whatever moves then is the person's own, and the ground's steps would only compete with it for the frame.
 *
 * Each place that raises it holds one count of its [Why] while it lasts ([HoldGround] in composition, or [hold] and [let]
 * in pairs), so two lists scrolling at once never let each other's hold go. The ground's loop reads [still] with Ambient's
 * `awake`; the pointer's state still updates while it holds (plain values), so the first step after takes up where the
 * pointer is.
 */
object GroundRest {
    /** Why the ground holds still. */
    enum class Why { CARRY, SCROLL, REFIT, ZEN, MEMORY }

    private val counts = IntArray(Why.entries.size)
    private var held by mutableIntStateOf(0)

    /** The ground holds its frame now. Snapshot state. */
    val still: Boolean get() = held > 0

    /** Whether [why] holds it now (for the studio and the tests). */
    fun holding(why: Why): Boolean = counts[why.ordinal] > 0

    /** One hold of [why] begins. Call [let] once for each. The window's thread. */
    fun hold(why: Why) {
        counts[why.ordinal] += 1
        held += 1
    }

    /** One hold of [why] ends. */
    fun let(why: Why) {
        if (counts[why.ordinal] == 0) return
        counts[why.ordinal] -= 1
        held -= 1
    }

    /** Holds for [why] while [on], or lets go: a switch for a state kept elsewhere (the memory guard's warning). */
    fun set(why: Why, on: Boolean) {
        val now = counts[why.ordinal] > 0
        if (on && !now) hold(why) else if (!on && now) while (counts[why.ordinal] > 0) let(why)
    }

    /**
     * Suspends until the ground may move again — awake by [Ambient] and held by nothing here — and answers true; or until
     * [or] turns true first (a menu opened over the still ground), and answers false. The ground's loops rest on this.
     */
    suspend fun awaitMoving(or: () -> Boolean = { false }): Boolean {
        if (Ambient.awake && !still) return true
        return snapshotFlow { (Ambient.awake && !still) to or() }.first { it.first || it.second }.first
    }

    /** Suspends until [condition] holds (a still ground waiting for a hold or a recede to change). */
    suspend fun changed(condition: () -> Boolean) {
        if (condition()) return
        snapshotFlow { condition() }.first { it }
    }
}

/** Holds Material's ground still for [why] while [on] (a carry, a scroll, a re-fit), and lets go when it ends or leaves. */
@Composable
fun HoldGround(why: GroundRest.Why, on: Boolean) {
    DisposableEffect(why, on) {
        if (on) GroundRest.hold(why)
        onDispose { if (on) GroundRest.let(why) }
    }
}

/**
 * Holds Material's ground still for [why] while [condition] is true, read outside composition (a `snapshotFlow`), so a
 * state that changes on every move (a carried card's place, a list's scroll) never recomposes the caller. Lets go when the
 * condition ends or the caller leaves.
 */
@Composable
fun HoldGroundWhile(why: GroundRest.Why, condition: () -> Boolean) {
    val current by rememberUpdatedState(condition)
    val holding = remember { BooleanArray(1) }
    LaunchedEffect(why) {
        try {
            snapshotFlow { current() }.collect { on ->
                if (on && !holding[0]) {
                    GroundRest.hold(why)
                    holding[0] = true
                } else if (!on && holding[0]) {
                    GroundRest.let(why)
                    holding[0] = false
                }
            }
        } finally {
            if (holding[0]) GroundRest.let(why)
            holding[0] = false
        }
    }
}

package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.prefs.TierCeiling
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import kotlin.test.Test
import kotlin.test.assertNotNull
import kotlin.test.assertNull

/** `docs/operator/REDTEAM.md` X4 (AUTONOMY A5): the operator moves Ai's guards only toward safety. */
class OperatorWideningTest {
    private val asks = AiPrefs(tiers = TierPrefs(write = TierPrefs.ASK, outward = TierPrefs.OFF, destructive = TierPrefs.ASK))

    @Test
    fun everyGuardMovesOnlyTowardSafety() {
        assertNotNull(OperatorReach.widening(asks, asks.copy(tiers = asks.tiers.copy(write = TierPrefs.ALLOW))))
        assertNotNull(OperatorReach.widening(asks, asks.copy(tiers = asks.tiers.copy(outward = TierPrefs.ASK))))
        assertNull(OperatorReach.widening(asks, asks.copy(tiers = asks.tiers.copy(write = TierPrefs.OFF))), "stricter is fine")
        assertNotNull(OperatorReach.widening(asks, asks.copy(alwaysAllow = true)))
        assertNotNull(OperatorReach.widening(asks, asks.copy(factCheck = false)))
        assertNotNull(OperatorReach.widening(asks.copy(codeProofs = false), asks.copy(codeProofs = true)))
        assertNotNull(OperatorReach.widening(asks, asks.copy(heavySwarm = true)))
        assertNull(OperatorReach.widening(asks.copy(heavySwarm = true), asks), "turning it off is fine")
        assertNull(OperatorReach.widening(asks, asks.copy(name = "Ai 2")), "a setting that is no guard is the operator's")
    }

    @Test
    fun neverOntoAConnectionThatMayDoMore() {
        val limited = AiConnection("c1", "anthropic", ceiling = TierCeiling(write = TierPrefs.ASK, outward = TierPrefs.OFF))
        val free = AiConnection("c2", "anthropic")
        val p = AiPrefs(connections = listOf(limited, free), active = "c1")
        assertNotNull(OperatorReach.widening(p, p.copy(active = "c2")))
        val q = AiPrefs(connections = listOf(limited, free), active = "c2")
        assertNull(OperatorReach.widening(q, q.copy(active = "c1")), "onto a stricter one is fine")
    }
}

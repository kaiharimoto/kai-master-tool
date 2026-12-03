package com.kaiharimoto.mastertool.core.sync

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** The red team's paths (1.0.97): nothing from another device or a backup lands outside its folder or in Ai's own. */
class InboundPathTest {
    @Test
    fun ordinaryPathsPass() {
        listOf("decks/abc.json", "ai/MEMORY.md", "ai/guides/d1.md", "world/w1/files/lib/odds.js", "duel/replays/r.json", "custom-art/12.png")
            .forEach { assertEquals(it, InboundPath.safe(it)) }
    }

    @Test
    fun aPathThatLeavesItsFolderIsRefused() {
        listOf(
            "ai/..\\..\\evil.dll", "present\\..\\..\\x", "ai/../x", "ai/./credentials.json", "ai//run/x", "/etc/passwd",
            "C:/Windows/x", "duel/a:stream", "", "ai/x\u0000y",
        ).forEach { assertNull(InboundPath.safe(it), it) }
    }

    @Test
    fun hiddenFilesAndAisOwnFolderAreRefused() {
        listOf("ai/run/.claude/settings.json", "ai/run/CLAUDE.md", "ai/credentials.json", "ai/cache/x", "world/w/.py/ygo.py", "art/.hidden")
            .forEach { assertNull(InboundPath.safe(it), it) }
    }

    @Test
    fun theKeysAndTheCommandLineFolderNeverTravelOldPlaceOrNew() {
        // 1.0.99: the keys moved to secrets/ and the CLIs to cli-run/; the pre-1.0.99 places stay refused too.
        listOf(
            "secrets/credentials.json", "secrets/credentials.bin", "cli-run/mcp-1.json", "cli-run/system-1.md",
            "ai/credentials.json", "ai/credentials.bin", "ai/run/mcp.json", "ai/run/system.md",
        ).forEach { assertNull(InboundPath.safe(it), it) }
        listOf("ai/secrets/x.md", "ai/cli-run.md", "world/secrets/notes.md").forEach { assertEquals(it, InboundPath.safe(it)) }
    }

    @Test
    fun theBanlistCacheIsThisDevicesAlone() {
        // 1.1.1: each device fetches its own lists; one planted from outside could hold a deck to a false list.
        listOf("banlists/tcg.json", "banlists/ocg.json", "banlists/tcg.json.tmp").forEach { assertNull(InboundPath.safe(it), it) }
        assertEquals("ai/banlists.md", InboundPath.safe("ai/banlists.md"))
    }

    @Test
    fun heavySwarmsFilesNeverArriveBySync() {
        // Phase X (X.md §4.6): drafts, verdicts and the journal are the desk's own; no synced file decides anything.
        listOf("ai/swarm/c1/drafts/u1.json", "ai/swarm/c1/journal.jsonl", "ai/swarm/c1/campaign.json").forEach { assertNull(InboundPath.safe(it), it) }
        assertEquals("ai/swarmnotes.md", InboundPath.safe("ai/swarmnotes.md"))
    }

    @Test
    fun aBackupRestoresACampaignsRecordAndNeverItsDrafts() {
        // X.2: the journal, log, campaign and gates by name; drafts never; a sync never takes any of them.
        listOf("ai/swarm/c1/journal.jsonl", "ai/swarm/c1/log.jsonl", "ai/swarm/c1/campaign.json", "ai/swarm/c1/gates.jsonl").forEach {
            assertEquals(it, InboundPath.restorable(it), it)
            assertNull(InboundPath.safe(it), it)
        }
        listOf("ai/swarm/c1/drafts/u1.json", "ai/swarm/../journal.jsonl", "ai/swarm/.c/journal.jsonl", "ai/credentials.json").forEach { assertNull(InboundPath.restorable(it), it) }
        assertEquals("decks/x.json", InboundPath.restorable("decks/x.json"))
    }
}

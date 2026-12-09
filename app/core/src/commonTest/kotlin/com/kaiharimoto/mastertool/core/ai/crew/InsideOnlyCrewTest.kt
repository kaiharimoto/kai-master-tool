package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ToolTier
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * IMPROVEMENTS #74 (crew 1054d497, 2026-12-08): a worker told to use no web wrote kai's dictated notes into the playbook,
 * and the write waited for kai's Keep as outside-sourced — the provider's own search had been offered on its connection, and
 * the root looked rulings up against the brief. "Nothing from outside the app" is the person's switch, held in code.
 */
class InsideOnlyCrewTest {
    private val claude = AiConnection("claude", "anthropic")
    /** A person who lets the outside in without asking, on a connection that may: the loosest the profile sits under. */
    private val open = AiPrefs(connections = listOf(claude))

    private fun form(preset: String, inside: Boolean) = CrewForm.read(
        CrewForm.Fields("Write my notes into the playbook", preset, RunBudget.CLOCK, "30", "", "deck-1", insideOnly = inside),
        priced = true, plan = false,
    ).profile!!

    @Test
    fun theSwitchClosesEveryToolThatBringsOutsideWordsInAndTheProvidersSearch() {
        val inside = form(RunProfile.STUDY, inside = true)
        assertTrue(inside.insideOnly)
        // The app's web, the rulings sites, the community's lists, a course's kept pages and its replays.
        listOf("web_search", "mcp__neue__web_fetch", "rulings", "archetype_guide", "ygopro_tournament_decks", "watch_video", "course_open", "course_read", "replay_library")
            .forEach { assertTrue(inside.barsOutside(it), it) }
        // The app's own reads and writes stay: the deck, the cards, the playbook, the guide.
        listOf("card_info", "playbook_write", "reader_guide", "memory_read").forEach { assertFalse(inside.barsOutside(it), it) }
        assertEquals(TierPrefs.OFF, inside.policy(ToolTier.OUTWARD, open, claude))
        assertFalse(inside.serverWeb(open, claude))
        assertFalse(inside.offersOutward(AiTools.named("rulings")!!, open, claude))
        assertTrue(inside.offersOutward(AiTools.named("card_info")!!, open, claude))
        // Its writes are its preset's: Study still writes the open deck.
        assertEquals(TierPrefs.ALLOW, inside.policy(ToolTier.WRITE, open, claude))
        assertEquals(listOf("deck:deck-1"), inside.scope)

        // Off, Study reaches the outside as it always did.
        val study = form(RunProfile.STUDY, inside = false)
        assertFalse(study.insideOnly)
        assertFalse(study.barsOutside("web_search") || study.barsOutside("course_open"))
        assertTrue(study.serverWeb(open, claude))
        assertTrue(study.offersOutward(AiTools.named("rulings")!!, open, claude))
    }

    @Test
    fun aProfileWhoseOutwardTierIsOffHasNoProviderSearchEither() {
        // Look only says "Reads the app and nothing else", yet its agents were handed the provider's own search whenever the
        // person's settings allowed it: the profile's outward tier holds that search too.
        val look = form(RunProfile.LOOK_ONLY, inside = false)
        assertEquals(TierPrefs.OFF, look.policy(ToolTier.OUTWARD, open, claude))
        assertFalse(look.serverWeb(open, claude))
        assertFalse(look.offersOutward(AiTools.named("web_search")!!, open, claude))
        // And never more than the person: Free hand under a person who asks first has no provider search.
        val asks = AiPrefs(tiers = TierPrefs(outward = TierPrefs.ASK), connections = listOf(claude))
        assertFalse(form(RunProfile.FREE_HAND, inside = false).serverWeb(asks, claude))
        assertTrue(form(RunProfile.FREE_HAND, inside = false).serverWeb(open, claude))
    }

    @Test
    fun itOnlyNarrowsAndOutlivesAnOlderBuild() {
        val plain = form(RunProfile.OVERNIGHT, inside = false)
        val inside = form(RunProfile.OVERNIGHT, inside = true)
        // A proposal may add it, never take it away.
        assertTrue(inside.narrows(plain))
        assertFalse(plain.narrows(inside))
        // Never written off, so every profile written before it prints as it did.
        assertFalse("insideOnly" in RunProfile.encode(plain))
        assertTrue("\"insideOnly\":true" in RunProfile.encode(inside))
        assertEquals(inside, RunProfile.decode(RunProfile.encode(inside)))
        // A build that drops the field still reads the outward tier Off.
        val older = RunProfile.decode(RunProfile.encode(inside).replace(",\"insideOnly\":true", ""))
        assertFalse(older.insideOnly)
        assertEquals(TierPrefs.OFF, older.tiers.outward)
        // Set by hand with the outward tier Allow, it is Off all the same.
        assertEquals(TierPrefs.OFF, RunProfile(tiers = plain.tiers, insideOnly = true).sanitised().tiers.outward)
    }
}

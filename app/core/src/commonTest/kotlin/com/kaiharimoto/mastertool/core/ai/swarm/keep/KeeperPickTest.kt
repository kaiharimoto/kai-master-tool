package com.kaiharimoto.mastertool.core.ai.swarm.keep

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertTrue

class KeeperPickTest {
    private val sonnet = KeeperPick.Candidate("a", "anthropic", "claude-sonnet-5-5")
    private val opus = KeeperPick.Candidate("b", "claude-code", "claude-opus-5-5")
    private val gpt = KeeperPick.Candidate("c", "openai", "gpt-5.2")
    private val codex = KeeperPick.Candidate("d", "codex", "gpt-5.2-codex")

    private fun picked(d: Draft, vararg c: KeeperPick.Candidate) = (KeeperPick.choose(d, c.toList()) as KeeperPick.Result.Chosen).pick

    @Test
    fun anotherProviderIsPreferred() {
        val d = Fx.draft(DraftCodec.add(Fx.line()))
        assertEquals(listOf(gpt), picked(d, sonnet, opus, gpt).keepers)
    }

    @Test
    fun anotherFamilyOfTheSameMakerIsNext() {
        val d = Fx.draft(DraftCodec.add(Fx.line()))
        assertEquals(listOf(opus), picked(d, sonnet, opus).keepers)
    }

    @Test
    fun noWriterOfACarriedDraftJudgesIt() {
        // Begun on one maker, carried over to another: the advisor is a third, never either writer.
        val d = Fx.draft(DraftCodec.add(Fx.line())).copy(writer = gpt.who, writers = listOf(sonnet.who))
        val p = picked(d, sonnet, gpt, opus)
        assertTrue(p.keepers.none { it == sonnet || it == gpt })
    }

    @Test
    fun theSameModelIsSaidSo() {
        val p = picked(Fx.draft(DraftCodec.add(Fx.line())), sonnet)
        assertTrue(p.sameModel)
    }

    @Test
    fun aBlindDraftIsNeverJudgedOnCodex() {
        val d = Fx.draft(DraftCodec.add(Fx.line())).copy(blind = true)
        assertEquals(listOf(sonnet), picked(d, codex, sonnet).keepers)
        assertIs<KeeperPick.Result.None>(KeeperPick.choose(d, listOf(codex)))
    }

    @Test
    fun outsideSourcedDraftsGetTwoKeepersOfTwoMakers() {
        val d = Fx.draft(DraftCodec.add(Fx.line()), outside = listOf("web_fetch x"))
        val gem = KeeperPick.Candidate("e", "gemini", "gemini-3-pro")
        assertEquals(listOf(gpt, gem), picked(d, sonnet, gpt, gem).keepers)
    }

    @Test
    fun aSecondKeeperOfTheWritersOwnModelIsMarkedSo() {
        // The writer is Anthropic; the only other make is OpenAI: the second keeper is the writer's own, and said so.
        val d = Fx.draft(DraftCodec.add(Fx.line()), outside = listOf("web_fetch x"))
        val p = picked(d, gpt, sonnet)
        assertEquals(listOf(gpt, sonnet), p.keepers)
        assertEquals(true, p.sameModel)
        assertEquals(false, picked(d, sonnet, gpt, KeeperPick.Candidate("e", "gemini", "gemini-3-pro")).sameModel)
    }

    @Test
    fun otherMakersOnACompatibleConnectionAreTheirOwn() {
        assertEquals("xai", KeeperPick.maker("compatible", "grok-4.7"))
        assertEquals("moonshot", KeeperPick.maker("compatible", "kimi-k3"))
        assertEquals("moonshot", KeeperPick.maker("compatible", "moonshot-v1-128k"))
        assertEquals("xiaomi", KeeperPick.maker("compatible", "mimo-v2"))
        assertEquals("deepseek", KeeperPick.maker("compatible", "deepseek-flash"))
        // So two advisors of different makers are found on two compatible connections (D2).
        val d = Fx.draft(DraftCodec.add(Fx.line()), outside = listOf("web_fetch x"))
        val grok = KeeperPick.Candidate("g", "compatible", "grok-4.7")
        val ds = KeeperPick.Candidate("ds", "compatible", "deepseek-v4-pro")
        assertEquals(listOf(grok, ds), picked(d, grok, ds).keepers)
    }
}

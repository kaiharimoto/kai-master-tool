package com.kaiharimoto.mastertool.core.ai.playbook

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertTrue

/**
 * Wave 1 (2026-11, the red team on how Ai learns a deck): names written as the cards they mean, "verified" only from a run,
 * and the matchup at hand reaching the table without pushing a startable line down.
 */
class PlaybookWaveOneTest {
    private val deck = listOf(
        "Ash Blossom & Joyous Spring", "Snake-Eye Ash", "Infinite Impermanence", "Called by the Grave", "Maxx \"C\"",
        "Effect Veiler", "Nibiru, the Primal Being", "Aluber the Jester of Despia", "Branded Fusion",
    )
    private val printed = deck.associateBy { it.lowercase() }
    private fun exact(name: String): String? = printed[name.trim().lowercase()]
    private fun read(name: String) = PlaybookNames.read(name, ::exact, deck)

    @Test
    fun nicknamesAreWrittenAsTheCardTheyMean() {
        assertEquals(PlaybookNames.Exact("branded fusion", "Branded Fusion"), read("branded fusion"))
        // "Ash" begins Ash Blossom, and only appears inside Snake-Eye Ash: it is Ash Blossom.
        assertEquals(PlaybookNames.Resolved("Ash", "Ash Blossom & Joyous Spring"), read("Ash"))
        assertEquals(PlaybookNames.Resolved("Imperm", "Infinite Impermanence"), read("Imperm"))
        assertEquals(PlaybookNames.Resolved("CBTG", "Called by the Grave"), read("CBTG"))
        assertEquals(PlaybookNames.Resolved("Maxx C", "Maxx \"C\""), read("Maxx C"))
        assertEquals(PlaybookNames.Resolved("Veiler", "Effect Veiler"), read("Veiler"))
        assertEquals(PlaybookNames.Resolved("Nibiru", "Nibiru, the Primal Being"), read("Nibiru"))
        assertEquals(PlaybookNames.Resolved("Aluber the Jester of Despla", "Aluber the Jester of Despia"), read("Aluber the Jester of Despla"))
    }

    @Test
    fun whatIsNoCardIsKeptAndSaidNeverRefused() {
        val generic = read("any Level 4 monster")
        assertIs<PlaybookNames.Unknown>(generic)
        val draft = PlaybookEdits.Draft(
            kind = Play.Kind.LINE, title = "Aluber line", needs = listOf("Aluber", "any Level 4 monster"),
            steps = listOf(Step("aluber", "Normal Summon"), Step("Branded", "activate", "Mirrorjade")), endBoard = "Mirrorjade",
            sources = listOf(Source("first principles, 2026-11-30")),
        )
        val (out, reads) = PlaybookNames.apply(draft, ::read)
        assertEquals(listOf("Aluber the Jester of Despia", "any Level 4 monster"), out.needs)
        assertEquals(listOf("Aluber the Jester of Despia", "Branded Fusion"), out.steps!!.map { it.card })
        val words = PlaybookNames.words(reads)
        assertTrue("“Aluber” → Aluber the Jester of Despia" in words, words)
        assertTrue("“any Level 4 monster”" in words, words)
        // It is still kept: a name that is no card is said, never a reason to lose the entry.
        val kept = PlaybookEdits.add(Playbook("d"), listOf(out), now = 1)
        assertEquals(listOf("line-1"), kept.changed)
        assertEquals(listOf("any Level 4 monster"), PlaybookNames.unknown(kept.book.entries.single()) { exact(it) != null })
    }

    @Test
    fun verifiedIsTheAppsToGive() {
        val (d, said) = PlaybookEdits.fromModel(PlaybookEdits.Draft(kind = Play.Kind.PRINCIPLE, title = "t", body = "b", confidence = Play.Confidence.VERIFIED))
        assertEquals(Play.Confidence.INFERRED, d.confidence)
        assertTrue(said!!.contains("inferred"))
        // An entry an older build let the model mark verified reads as inferred until a run checks it.
        val old = Play("line-1", Play.Kind.LINE, "x", confidence = Play.Confidence.VERIFIED)
        assertEquals(Play.Confidence.INFERRED, old.trust)
        assertTrue(old.unchecked)
        assertTrue("nothing has checked it" in PlaybookSearch.render(old))
        val ran = old.copy(check = Check("goldfish", at = 5, seed = 7, note = "reached in 1,000 of 1,000"))
        assertEquals(Play.Confidence.VERIFIED, ran.trust)
        assertFalse(ran.unchecked)
        assertTrue("goldfish, seed 7" in PlaybookSearch.render(ran))
        // Stored as written, and read back: an older build ignores the new fields.
        val book = Playbook("d", listOf(ran.copy(againstId = "deck-9")), next = 2)
        assertEquals(book, PlaybookCodec.read(PlaybookCodec.write(book), "d"))
    }

    @Test
    fun theMatchupAtHandComesFirstButNeverAboveAStartableLine() {
        val line = Play("line-1", Play.Kind.LINE, "Aluber into Mirrorjade", needs = listOf("Aluber the Jester of Despia"),
            steps = listOf(Step("Aluber the Jester of Despia", "Normal Summon"), Step("Branded Fusion", "fuse")), endBoard = "Mirrorjade")
        val ours = Play("decision-2", Play.Kind.DECISION, "Bait Imperm before Branded", cards = listOf("Branded Fusion", "Infinite Impermanence"),
            situation = "They go second with a set card", choice = "Summon Aluber first", why = "Imperm is likeliest on Aluber", against = "Snake-Eye", againstId = "se")
        val other = Play("decision-3", Play.Kind.DECISION, "Against Tenpai, end on interruptions", cards = listOf("Branded Fusion", "Infinite Impermanence"),
            situation = "Going first", choice = "Set Imperm", why = "Tenpai wins on its turn", against = "Tenpai", againstId = "tp")
        val summary = Play("matchup-4", Play.Kind.MATCHUP, "Snake-Eye: grind them out", body = "Their plan is …", against = "Snake-Eye", againstId = "se")
        val book = Playbook("d", listOf(other, summary, ours, line), next = 5)
        val at = PlaybookSearch.Position(hand = listOf("Aluber the Jester of Despia", "Branded Fusion", "Infinite Impermanence"), against = "se")
        val (text, _) = PlaybookSearch.relevant(book, at, budget = 6_000)
        // The line the hand starts first; then this matchup's summary and decision; another deck's decision not at all.
        assertEquals(0, text.indexOf("[line-1]"), text)
        assertTrue(text.indexOf("[matchup-4]") > 0 && text.indexOf("[decision-2]") > 0, text)
        assertFalse("[decision-3]" in text, text)
        // Not knowing their deck, both decks' decisions are offered as before, and no matchup summary is guessed at.
        val blind = PlaybookSearch.relevant(book, at.copy(against = null), budget = 6_000).first
        assertEquals(0, blind.indexOf("[line-1]"), blind)
        assertTrue("[decision-2]" in blind && "[decision-3]" in blind, blind)
        assertFalse("[matchup-4]" in blind, blind)
    }
}

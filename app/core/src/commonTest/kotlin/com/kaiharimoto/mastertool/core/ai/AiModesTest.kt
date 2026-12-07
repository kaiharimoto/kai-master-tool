package com.kaiharimoto.mastertool.core.ai

import kotlin.test.Test
import kotlin.test.assertEquals

/** Phase I, I.5: the modes' table closes what the `when` it replaced closed, mode by mode. */
class AiModesTest {

    @Test
    fun everyModeClosesWhatItClosedBefore() {
        val deckWork = AiTools.DECK_CHANGING + AiTools.SWITCHING_DECKS
        // The `when` of 1.1.93, written out: what each mode closed (a course's own tools aside, closed outside a course).
        val before = mapOf(
            AiSession.MODE_PRINCIPLES to AiTools.FIRST_PRINCIPLES_BARRED + deckWork,
            // Learn from a seminar (2026-12): a deck learned, its seminars read.
            AiSession.MODE_SEMINAR to deckWork,
            AiSession.MODE_TUNE to deckWork, AiSession.MODE_STUDY to deckWork, AiSession.MODE_REFACTOR to deckWork, AiSession.MODE_WRITE to deckWork,
            AiSession.MODE_PROFILE to AiTools.DECK_CHANGING,
            AiSession.MODE_RUBRIC to deckWork, AiSession.MODE_SHOOTOUT to deckWork + SeminarTools.names,
            AiSession.MODE_EFFECTS to deckWork,
            AiSession.MODE_COURSE to deckWork,
            // A crew's agent (Phase O, O.1): its role's tools alone, and none that changes or switches a deck.
            AiSession.MODE_AGENT to deckWork,
            // Sleep's Ai part (W.3c): no deck, no other deck, no advisor.
            AiSession.MODE_SLEEP to deckWork + "consult" + SeminarTools.names,
            // Heavy Swarm (Phase X): a unit and the advisor — no deck, no other deck, no advisor of their own.
            AiSession.MODE_SWARM to deckWork + "consult", AiSession.MODE_KEEPER to deckWork + "consult",
            AiSession.MODE_PLANNER to deckWork + "consult",
            AiSession.MODE_CHAT to emptySet(), AiSession.MODE_PRESENT to emptySet(), AiSession.MODE_RESTYLE to emptySet(),
            // O.3a: no advisor at a seat — the duel's or an Ai vs Ai match's.
            AiSession.MODE_DUEL to setOf("consult"), AiSession.MODE_WORLD to emptySet(), AiSession.MODE_MATCH to setOf("consult"),
            "a newer build's mode" to emptySet(),
        )
        // S5 (2026-12, `docs/operator/REDTEAM.md`): Ai's word to Claude is closed where only the panel and a crew's root may
        // not speak — an agent, a study, a seat, Heavy Swarm's machinery and blind work ([AiModes.Mode.tellsClaude]).
        val quiet = setOf(
            AiSession.MODE_SHOOTOUT, AiSession.MODE_COURSE, AiSession.MODE_MATCH, AiSession.MODE_AGENT, AiSession.MODE_SLEEP,
            AiSession.MODE_SWARM, AiSession.MODE_KEEPER, AiSession.MODE_PLANNER,
        )
        before.forEach { (mode, closed) ->
            val course = if (mode == AiSession.MODE_COURSE) emptySet() else CourseTools.names
            val claude = if (mode in quiet) ClaudeTools.names else emptySet()
            assertEquals(closed + course + claude, AiTools.barredIn(mode), mode)
        }
        assertEquals(AiModes.ALL.map { it.id }.toSet(), before.keys - "a newer build's mode", "every mode in the table, once")
        assertEquals(AiModes.ALL.size, AiModes.ALL.map { it.id }.toSet().size)
    }
}

package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.duel.Evening
import com.kaiharimoto.mastertool.core.duel.HandsEvening
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/**
 * Whole seeded duels, a line each (`Evening`): two wanderers, one against the search, one against the greedy player and at each
 * setting of the other seat's windows. In 17 and 31 a monster leaves the field with materials under it.
 */
internal object ParityDuelEvening {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane(
            "duel-evening", "AiMatch.run between the app's own players, and its log at a RoomTable: intent, askTakeBack, answerTakeBack, update",
            listOf(3, 6, 14, 17, 22, 31).map { n -> ParityCase("duel $n", buildJsonObject { put("duel", n) }, JsonPrimitive(Evening.line(n))) },
        ),
        ParityLane(
            "duel-hands", "DuelVerbs offered, zoneKind, actions, nearestFree, resolve, resolveAll, negate; DuelGame act, undo, redo; Replays; DuelResults of; LoungeMatch",
            (1..30).map { n -> ParityCase("table $n", buildJsonObject { put("duel", n) }, JsonPrimitive(HandsEvening.line(n))) },
        ),
    )
}

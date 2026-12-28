package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.duel.Evening
import com.kaiharimoto.mastertool.core.duel.HandsEvening
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/**
 * Two whole seeded duels, a line each (`Evening`): a wanderer against the greedy player, and the greedy player against the
 * search. In the second a monster leaves the field with materials under it. The rest are `duel-gate`'s: a lane is asked in a debug build.
 */
internal object ParityDuelEvening {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane(
            "duel-evening", "AiMatch.run between the app's own players, and its log at a RoomTable: intent, askTakeBack, answerTakeBack, update",
            listOf(14, 17).map { n -> ParityCase("duel $n", buildJsonObject { put("duel", n) }, JsonPrimitive(Evening.line(n))) },
        ),
        ParityLane(
            "duel-hands", "DuelVerbs offered, zoneKind, actions, nearestFree, resolve, resolveAll, negate; DuelGame act, undo, redo; Replays; DuelResults of; LoungeMatch",
            (1..8).map { n -> ParityCase("table $n", buildJsonObject { put("duel", n) }, JsonPrimitive(HandsEvening.line(n))) },
        ),
    )
}

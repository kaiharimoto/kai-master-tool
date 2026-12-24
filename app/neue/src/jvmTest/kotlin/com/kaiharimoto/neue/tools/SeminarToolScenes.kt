package com.kaiharimoto.neue.tools

import com.kaiharimoto.mastertool.core.ai.seminar.Seminar
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarCodec
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarEvent
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarPaths
import com.kaiharimoto.mastertool.core.ai.seminar.SpeechSegment
import com.kaiharimoto.mastertool.core.ai.seminar.Transcription
import com.kaiharimoto.neue.tools.DeckToolScenes.badly
import com.kaiharimoto.neue.tools.DeckToolScenes.call

/** The seminars Ai reads: made-up ones, begun at noon so that no zone moves their day, asked for by the deck in view, by another and by none. */
object SeminarToolScenes {
    private const val HOUR = 3_600_000L
    private const val NOON = 1_700_049_600_000L

    private val taught = Seminar(
        id = "sem-old", deck = "deck-lanterns", deckName = "Lanterns", startedAt = NOON, durationMs = 95_000,
        events = listOf(SeminarEvent(3_000, "deck-edit", "Added a Lantern Warden"), SeminarEvent(3_000, "later-kind", "Something\nnew")),
        speech = listOf(SpeechSegment(2_000, 6_000, "The Lantern opens the turn"), SpeechSegment(9_000, 9_100, " ")),
        transcription = Transcription(state = "done"),
    )
    private val long = Seminar(
        id = "sem-long", deck = "deck-tide", startedAt = NOON + 2 * DeckToolScenes.DAY, durationMs = HOUR + 9_000,
        speech = listOf(0L, 61_000L, 122_000L).map { SpeechSegment(it, it + 4_000, "word ".repeat(1_500)) } + SpeechSegment(HOUR + 5_000, HOUR + 7_000, "Lanterns last"),
        transcription = Transcription(state = "partial", upToMs = 61_000),
    )
    private val quiet = Seminar(id = "sem-new", deck = "deck-lanterns", startedAt = NOON + 4 * DeckToolScenes.DAY)

    private val files = listOf(taught, long, quiet).associate { "ai/${SeminarPaths.path(it.deck, it.id)}" to SeminarCodec.write(it) } +
        mapOf("ai/${SeminarPaths.path("deck-tide", "sem-broken")}" to "{", "ai/${SeminarPaths.dir("deck-tide")}/.hidden.json" to SeminarCodec.write(quiet))

    val scenes: List<Scene> = listOf(
        Scene(
            "seminars", DeckToolScenes.decks, "deck-lanterns", session = DeckToolScenes.chat(), files = files,
            calls = badly("seminar_search", "limit" to "all") + badly("seminar_read", "id" to 7) + listOf(
                call("seminar_search", "deck_id" to "all"),
                call("seminar_search", "deck_id" to "deck-tide", "query" to "  "),
                call("seminar_search", "deck_id" to "deck-gone"),
                call("seminar_search", "deck_id" to " ", "query" to "lantern"),
                call("seminar_search", "deck_id" to "all", "query" to "lantern opens"),
                call("seminar_search", "deck_id" to "all", "query" to "lantern", "limit" to 1),
                call("seminar_search", "deck_id" to "all", "query" to "lantern", "limit" to 0),
                call("seminar_search", "query" to "harbour"),
                call("seminar_search", "query" to "lantern", by = By.Study("deck-tide")),
                call("seminar_read", "id" to "sem-old"),
                call("seminar_read", "id" to "sem-old", "from" to " 00:03 "),
                call("seminar_read", "id" to "sem-old", "to" to "0:03"),
                call("seminar_read", "id" to "sem-old", "from" to "1:00:00", "to" to "2:00:00"),
                call("seminar_read", "id" to "sem-old", "from" to "soon"),
                call("seminar_read", "id" to "sem-old", "to" to "9"),
                call("seminar_read", "id" to "sem-gone"),
                call("seminar_read", "id" to "sem-new"),
                call("seminar_read", "id" to "sem-long"),
                call("seminar_read", "id" to "sem-long", "part" to 2),
                call("seminar_read", "id" to "sem-long", "part" to 99),
                call("seminar_read", "id" to "sem-long", "to" to "1:00:00"),
            ),
        ),
        Scene(
            "seminars with none kept", DeckToolScenes.decks, "deck-field", session = DeckToolScenes.chat(),
            calls = listOf(call("seminar_search"), call("seminar_search", "query" to "lantern"), call("seminar_read", "id" to "sem-old")),
        ),
    )
}

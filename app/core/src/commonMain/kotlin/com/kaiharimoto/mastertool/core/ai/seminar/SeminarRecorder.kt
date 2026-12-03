package com.kaiharimoto.mastertool.core.ai.seminar

import com.kaiharimoto.mastertool.core.deck.DeckHistory
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.present.record.TakeClock

/**
 * A seminar being recorded (kai, 2026-12): its own clock (Present's [TakeClock], which a pause stops, so the sound and the
 * events keep step), its log, and its pauses; every hook of the app calls one of these, and [finish] gives the seminar to keep.
 * Nothing is stamped while it is paused. Pure: the desk's holder feeds it and keeps the file; the tests drive it by hand.
 */
class SeminarRecorder(
    val id: String,
    private val deck: String,
    private val deckName: String,
    private val deckPrint: String,
    private val now: () -> Long,
) {
    private val clock = TakeClock(now)
    private val log = SeminarLog()
    private val pauses = ArrayList<Pause>()
    private var pausedAtWall = -1L
    private var startedAt = 0L

    /** Where on the clock the sound began; set as the microphone starts writing. */
    var soundFrom = 0L

    val running: Boolean get() = clock.running
    val paused: Boolean get() = clock.paused
    val elapsed: Long get() = clock.elapsed

    fun start() {
        if (clock.started) return
        startedAt = now()
        clock.start()
    }

    fun pause() {
        if (!clock.running) return
        log.add(SeminarEvent(clock.elapsed, SeminarEvent.PAUSE, "Paused"))
        clock.pause()
        pausedAtWall = now()
    }

    fun resume() {
        if (!clock.paused) return
        val at = clock.elapsed
        pauses += Pause(at, now() - pausedAtWall)
        clock.resume()
        log.add(SeminarEvent(at, SeminarEvent.RESUME, "Went on"))
    }

    /** [e]'s kind, words and refs stamped now; nothing while paused. */
    fun add(kind: String, words: String, refs: Map<String, String> = emptyMap()) {
        if (!clock.running) return
        log.add(SeminarEvent(clock.elapsed, kind, words, refs))
    }

    fun mark(words: String = "This matters") = add(SeminarEvent.MARK, words)

    fun page(name: String) = add(SeminarEvent.PAGE, name)

    /**
     * The deck went from [before] to [after]: each card whose copies changed in a section, said as its own entry and coalesced
     * with a burst of the same; a change of many cards at once (an import, a paste) as one entry in the history's words.
     */
    fun deck(before: Deck, after: Deck, name: (CardId) -> String?) {
        if (!clock.running) return
        val changes = changes(before, after)
        if (changes.isEmpty()) {
            if (before != after) add(SeminarEvent.DECK_EDIT, DeckHistory.describe(before, after, groupsChanged = false, deckChanged = false, name = name))
            return
        }
        if (changes.size > MANY) {
            add(SeminarEvent.DECK_EDIT, DeckHistory.describe(before, after, groupsChanged = false, deckChanged = false, name = name))
            return
        }
        changes.forEach { c -> log.deckEdit(clock.elapsed, c.card.value, name(c.card) ?: c.card.value.toString(), c.section.displayName, c.before, c.after) }
    }

    /** The seminar as it stands, its [speech] beside it (empty until it is transcribed). */
    fun finish(speech: List<SpeechSegment> = emptyList()): Seminar = Seminar(
        id = id,
        deck = deck,
        deckName = deckName,
        deckPrint = deckPrint,
        startedAt = startedAt,
        durationMs = clock.elapsed,
        pauses = pauses.toList(),
        events = log.events,
        speech = speech,
        dropped = log.dropped,
        soundFrom = soundFrom,
    )

    /** One card's copies in one section, before and after. */
    data class Change(val card: CardId, val section: DeckSection, val before: Int, val after: Int)

    companion object {
        /** More cards than this changed at once is one entry, not one each. */
        const val MANY = 3

        fun changes(before: Deck, after: Deck): List<Change> = DeckSection.entries.flatMap { s ->
            val b = before[s].groupingBy { it }.eachCount()
            val a = after[s].groupingBy { it }.eachCount()
            (b.keys + a.keys).mapNotNull { id -> val x = b[id] ?: 0; val y = a[id] ?: 0; if (x != y) Change(id, s, x, y) else null }
        }
    }
}

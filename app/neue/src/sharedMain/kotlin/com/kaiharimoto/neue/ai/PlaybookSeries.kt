package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.code.PriorPackage
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.ai.playbook.LineHints
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.duel.match.series.PlayerSeries
import com.kaiharimoto.mastertool.core.duel.match.series.SeriesDeck
import com.kaiharimoto.mastertool.core.duel.search.Prior
import com.kaiharimoto.mastertool.core.duel.search.SearchPlayer
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.effects.goldfishKit
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * W.5d's gate on the person's own deck (`W.md` §9, "the only gate"): the search in use against itself reading the deck's
 * checked playbook lines as a move order, on the same deals against the web's field ([PlayerSeries]). The person starts it,
 * its plan and its time on the desk said first; it is judged once, when every deal is played; the verdict is kept on this
 * device. The seat that reads the lines never plays at the table until a run passes — and even then only on kai's word.
 */
class PlaybookSeries internal constructor(private val h: NeueHolders) {
    private val scope = Background.scope("the playbook's series", Dispatchers.Main)

    var plan by mutableStateOf<PlayerSeries.Plan?>(null)
        private set
    var played by mutableStateOf(0)
        private set
    var verdict by mutableStateOf<PlayerSeries.Verdict?>(null)
        private set
    var problem by mutableStateOf<String?>(null)
        private set
    var running by mutableStateOf(false)
        private set

    private var job: Job? = null
    private var stopping = false

    /**
     * W.4's `prior` arm: [priorPackage] names a package of the deck's code library whose answer is the other seat's chance of
     * holding each card. It is run through the library, which refuses one not admitted on this device for its exact file
     * (`CodeLibrary.ran`): a package not admitted here never feeds a search seat. Null: the playbook's lines are the arm.
     */
    var priorPackage by mutableStateOf<String?>(null)

    /** What a run would play for [deck] and its cost, or why it cannot: said before anything is started. */
    suspend fun prepare(deck: String): String? {
        val (field, lines) = inputs(deck) ?: return problem
        if (field.isEmpty()) return "The deck is in no web with other decks: the series plays against the web's field."
        val pkg = priorPackage
        val candidate = if (pkg != null) {
            priorOf(deck, pkg).getOrElse { return it.message }
            "the same search guessing their hands by Ai's admitted prior $pkg"
        } else {
            if (lines == 0) return "No line of this deck's playbook is checked yet: there is nothing to order the search by."
            "the same search reading the deck's $lines checked lines"
        }
        plan = PlayerSeries.plan(field, candidate = candidate)
        return null
    }

    /** [pkg]'s prior for [deck]: only from a package admitted here, its answer read and bounded ([PriorPackage]). */
    internal suspend fun priorOf(deck: String, pkg: String): Result<Prior> = runCatching {
        val index = h.builder.index
        val ran = AiCodeTools.libraryFor(h, h.ai, AiCodeTools.cardsAndDecks(h.world.host())).ran(deck, pkg, "{}").getOrThrow()
        require(ran.p.kind == "prior") { "$pkg is a ${ran.p.kind}, not a prior." }
        // Ran only because it is admitted on this device for this file: the library refuses any other.
        val read = PriorPackage.read(ran.answer, admitted = true) { n -> index.byName(n)?.id?.value }
        read.prior ?: error("$pkg's answer is not a prior: ${read.why}")
    }

    /** The plan's time on this desk: both arms, each deal a best of three, at the ladder's pace on Fast. */
    fun cost(p: PlayerSeries.Plan): String {
        val minutes = (p.deals.size * 2 * GAMES_A_MATCH * SECONDS_A_GAME / 60.0).let { kotlin.math.ceil(it).toInt() }
        return "About $minutes minutes on this desk (${p.deals.size} deals by both arms, about $GAMES_A_MATCH games a match at the ladder's pace on Fast). No model is called and nothing is spent."
    }

    private suspend fun inputs(deck: String): Pair<List<PlayerSeries.Opponent>, Int>? {
        val index = h.builder.index
        val stored = h.webs.stored(deck)
        val d = stored?.let { h.webs.deckOf(it, h.builder) } ?: run { problem = "Open a saved deck in a web."; return null }
        val kit = h.goldfishKit()
        val mine = SeriesDeck(deck, stored.entry.name, d)
        val field = h.series.field(deck, stored.entry.name, mine, mine, null, kit).opponents.map { PlayerSeries.Opponent(it.deck, it.share) }
        val book = h.ai.playbook(deck)
        val lines = book?.let { LineHints.of(it, { n -> index.byName(n)?.id?.value }, kit::canonical, checkedOnly = true) }.orEmpty()
        return field to lines.size
    }

    /** Starts the run of [deck] as [plan] says: the person's press only. */
    fun start(deck: String) {
        val p = plan ?: return
        if (running) return
        running = true
        stopping = false
        played = 0
        verdict = null
        problem = null
        job = scope.launch {
            try {
                val index = h.builder.index
                val stored = h.webs.stored(deck) ?: error("The deck is gone.")
                val d = h.webs.deckOf(stored, h.builder)
                val kit = h.goldfishKit()
                val mine = SeriesDeck(deck, stored.entry.name, d)
                val field = h.series.field(deck, stored.entry.name, mine, mine, null, kit).opponents.map { PlayerSeries.Opponent(it.deck, it.share) }
                val lines = h.ai.playbook(deck)?.let { LineHints.of(it, { n -> index.byName(n)?.id?.value }, kit::canonical, checkedOnly = true) }.orEmpty()
                val version = h.ladder.inUse
                val pkgPrior = priorPackage?.let { priorOf(deck, it).getOrThrow() }
                fun seat(reads: Boolean, guess: Prior? = null) = { against: com.kaiharimoto.mastertool.core.model.Deck ->
                    val prior = guess ?: Prior.Decklist(against.main.map { it.value })
                    SearchPlayer({ prior }, SearchPlayer.Strength.FAST, cancelled = { stopping }, version = version, lines = reads)
                }
                // The candidate arm: the admitted prior when one is named, else the playbook's checked lines.
                val candidate = if (pkgPrior != null) seat(false, pkgPrior) else seat(true)
                val (_, v) = withContext(Dispatchers.Default) {
                    PlayerSeries.run(
                        p, mine, field, kit, base = seat(false), candidate = candidate, field = seat(false),
                        isExtra = { c: CardId -> index.byId(c)?.isExtraDeck == true }, lines = if (pkgPrior != null) emptyList() else lines,
                        onDeal = { scope.launch { played += 1 } }, cancelled = { stopping },
                    )
                }
                verdict = v
                if (v == null) problem = "Stopped before every deal was played: no verdict, and none is ever made from part of a run."
                else withContext(Dispatchers.IO + NonCancellable) { h.ai.files.write(path(deck), "${v.words}\n${p.words}\n") }
            } catch (c: CancellationException) {
                throw c
            } catch (t: Throwable) {
                problem = "The series stopped: ${t.message ?: t::class.simpleName}"
            } finally {
                running = false
            }
        }
    }

    fun stop() {
        stopping = true
    }

    companion object {
        const val GAMES_A_MATCH = 2.5
        const val SECONDS_A_GAME = 7.0

        /** The last verdict, this device's alone (`brain/`): a run is the device's, as a check is. */
        fun path(deck: String) = "brain/$deck/playbook-series.txt"
    }
}

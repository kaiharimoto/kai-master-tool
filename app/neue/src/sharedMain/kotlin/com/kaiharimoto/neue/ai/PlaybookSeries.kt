package com.kaiharimoto.neue.ai

import com.kaiharimoto.neue.Note
import com.kaiharimoto.mastertool.core.duel.search.LineHint
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.duel.match.series.PlaybookSeriesRecord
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
    /** How many deals the run playing has: its plan is let go of as it begins. */
    var deals by mutableStateOf(0)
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
    private var runDeck = ""

    /**
     * W.4's `prior` arm: [priorPackage] names a package of the deck's code library whose answer is the other seat's chance of
     * holding each card. It is run through the library, which refuses one not admitted on this device for its exact file
     * (`CodeLibrary.ran`): a package not admitted here never feeds a search seat. Null: the playbook's lines are the arm.
     */
    var priorPackage by mutableStateOf<String?>(null)

    /** What a run would play for [deck] and its cost, or why it cannot: said before anything is started. */
    suspend fun prepare(deck: String): String? {
        problem = null
        return planned(deck).fold({ plan = it; null }, { it.message })
    }

    /** The plan a run of [deck] would have as everything stands now; its deals, its bar and its words are the same until something changes. */
    private suspend fun planned(deck: String): Result<PlayerSeries.Plan> {
        fun no(why: String?) = Result.failure<PlayerSeries.Plan>(IllegalStateException(why))
        val (field, lines) = inputs(deck) ?: return no(problem)
        if (field.isEmpty()) return no("The deck is in no web with other decks: the series plays against the web's field.")
        val pkg = priorPackage
        val candidate = if (pkg != null) {
            priorOf(deck, pkg).getOrElse { return no(it.message) }
            "the same search guessing their hands by Ai's admitted prior $pkg"
        } else {
            if (lines == 0) return no("No line of this deck's playbook is checked yet: there is nothing to order the search by.")
            "the same search reading the deck's $lines checked lines"
        }
        // The attempt this would be on the deck as it stands: alpha split honestly among every run tried on this print.
        val attempt = PlaybookSeriesRecord.next(record(deck), printNow(deck))
        return Result.success(PlayerSeries.plan(field, attempts = attempt, candidate = candidate))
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

    /**
     * A plan for [deck]'s playbook-lines arm, made for Heavy Swarm's gate (the X.5 review): its own deck, never the person's
     * prepared [plan] (which may be another deck's), and nothing on the page touched.
     */
    suspend fun planFor(deck: String): Result<PlayerSeries.Plan> {
        val (field, lines) = inputs(deck) ?: return Result.failure(IllegalStateException(problem ?: "the deck cannot be read"))
        if (field.isEmpty()) return Result.failure(IllegalStateException("the deck is in no web with other decks"))
        if (lines == 0) return Result.failure(IllegalStateException("no line of the playbook is checked yet"))
        val attempt = PlaybookSeriesRecord.next(record(deck), printNow(deck))
        return Result.success(PlayerSeries.plan(field, attempts = attempt, candidate = "the same search reading the deck's $lines checked lines"))
    }

    /**
     * Heavy Swarm's declared run of [deck] (the X.5 review): exactly [declared] — the plan made when the question was declared,
     * its seeds fixed there — and [done] told the verdict and the deck's print as it ran, or null when it stopped. Refused
     * while another run plays; why, or null.
     */
    fun startDeclared(deck: String, declared: PlayerSeries.Plan, done: suspend (PlayerSeries.Verdict?, String?) -> Unit): String? {
        if (running) return "a series is already playing on this desk"
        launchRun(deck, declared, usePrior = false, done = done)
        swarmRun = true
        return null
    }

    /** The run playing is Heavy Swarm's declared one. */
    @Volatile var swarmRun: Boolean = false
        private set

    /**
     * Heavy Swarm switched off (§17, the independent review): its declared run stops — no verdict is made from part of a run,
     * and nothing of it is written. The person's own run is left playing.
     */
    fun stopDeclared() {
        if (running && swarmRun) stopping = true
    }

    /**
     * Starts the run of [deck] as [plan] says: the person's press only. A plan is of one attempt (B733): its bar is spent as it
     * is played, so it is let go of here and the next is prepared again, and one made before something changed is not played.
     */
    fun start(deck: String) {
        val p = plan ?: return
        if (running) return
        plan = null
        launchRun(deck, p, usePrior = true, done = null)
    }

    private fun launchRun(deck: String, p: PlayerSeries.Plan, usePrior: Boolean, done: (suspend (PlayerSeries.Verdict?, String?) -> Unit)?) {
        running = true
        runDeck = deck
        swarmRun = false
        stopping = false
        played = 0
        deals = p.deals.size
        verdict = null
        problem = null
        job = scope.launch {
            try {
                // Heavy Swarm's plan was fixed when its question was declared, and is judged by that.
                if (done == null && planned(deck).getOrThrow() != p) error(CHANGED)
                val index = h.builder.index
                val stored = h.webs.stored(deck) ?: error("The deck is gone.")
                val d = h.webs.deckOf(stored, h.builder)
                val kit = h.goldfishKit()
                val mine = SeriesDeck(deck, stored.entry.name, d)
                val field = h.series.field(deck, stored.entry.name, mine, mine, null, kit).opponents.map { PlayerSeries.Opponent(it.deck, it.share) }
                val lines = h.ai.playbook(deck)?.let { LineHints.of(it, { n -> index.byName(n)?.id?.value }, kit::canonical, checkedOnly = true) }.orEmpty()
                val version = h.ladder.inUse
                val pkgPrior = if (usePrior) priorPackage?.let { priorOf(deck, it).getOrThrow() } else null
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
                done?.let { tell -> withContext(NonCancellable) { runCatching { tell(v, Ledger.fingerprint(d, index::byId)) } } }
                // A declared run stopped by the switch writes nothing of its own either (§17).
                if (done != null && stopping) return@launch
                if (v == null) problem = "Stopped before every deal was played: no verdict, and none is ever made from part of a run."
                else if (h.webs.stored(deck) != null) withContext(Dispatchers.IO + NonCancellable) {
                    // Kept with the deck's print: a pass offers "Use it at the table" for this version alone (the review of f).
                    val print = Ledger.fingerprint(d, index::byId)
                    val was = record(deck)
                    // Only the lines' arm feeds the table's seat; a prior's run is kept as words, never offered.
                    val kept = if (pkgPrior != null) PlaybookSeriesRecord.tried(was, deck, print) else PlaybookSeriesRecord.after(was, deck, print, v.pass, v.words, System.currentTimeMillis())
                    h.ai.files.write(PlaybookSeriesRecord.path(deck), PlaybookSeriesRecord.write(kept))
                    h.ai.files.write(path(deck), "${v.words}\n${p.words}\n")
                }
            } catch (c: CancellationException) {
                throw c
            } catch (t: Throwable) {
                problem = "The series stopped: ${t.message ?: t::class.simpleName}"
            } finally {
                running = false
                swarmRun = false
            }
        }
    }

    fun stop() {
        stopping = true
    }

    /** The deck [deck] was deleted (B342): a run of it stops, and nothing is kept of it. */
    internal fun deckGone(deck: String) {
        if (running && runDeck == deck) stopping = true
    }

    /**
     * The checked lines the table's search seat for [deck] reads, or null when it reads none: only with the person's switch
     * on beside a pass on the deck as it is. A switch left on past its offer is turned off, and the person told why.
     */
    suspend fun tableLines(deck: String, kit: GoldfishKit): List<LineHint>? {
        if (!atTable(deck) { why -> h.neue.note = Note(why) }) return null
        val index = h.builder.index
        return h.ai.playbook(deck)?.let { LineHints.of(it, { n -> index.byName(n)?.id?.value }, kit::canonical, checkedOnly = true) }.orEmpty()
    }

    /** The deck's last series record on this device, or null. */
    fun record(deck: String): PlaybookSeriesRecord? = PlaybookSeriesRecord.read(h.ai.files.read(PlaybookSeriesRecord.path(deck)))

    /** [deck]'s print as it stands, or null when it cannot be read. */
    suspend fun printNow(deck: String): String? {
        val index = h.builder.index
        val d = h.webs.stored(deck)?.let { h.webs.deckOf(it, h.builder) } ?: return null
        return Ledger.fingerprint(d, index::byId)
    }

    /**
     * The person's "Use it at the table" for [deck]: set only where it is offered (a pass on the deck as it is); otherwise
     * refused with why.
     */
    suspend fun setUse(deck: String, on: Boolean): String? {
        val r = record(deck) ?: return "No run has been judged for this deck."
        if (on) r.offer(printNow(deck)).let { (ok, why) -> if (!ok) return why }
        h.ai.files.write(PlaybookSeriesRecord.path(deck), PlaybookSeriesRecord.write(r.copy(use = on)))
        return null
    }

    /**
     * Whether the table's search seat for [deck] reads its checked lines now; a switch left on past its offer is turned off
     * here, and [said] hears why.
     */
    suspend fun atTable(deck: String, said: (String) -> Unit = {}): Boolean {
        val r = record(deck) ?: return false
        val now = printNow(deck)
        r.withdrawn(now)?.let { (off, why) ->
            h.ai.files.write(PlaybookSeriesRecord.path(deck), PlaybookSeriesRecord.write(off))
            said(why)
            return false
        }
        return r.inUse(now)
    }

    companion object {
        const val GAMES_A_MATCH = 2.5
        const val SECONDS_A_GAME = 7.0
        private const val CHANGED = "the deck, its web, its playbook or its last run changed since this was prepared. Prepare it again."

        /** The last verdict, this device's alone (`brain/`): a run is the device's, as a check is. */
        fun path(deck: String) = "brain/$deck/playbook-series.txt"
    }
}

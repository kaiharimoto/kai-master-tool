package com.kaiharimoto.mastertool.core.duel.net

import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.duel.CardInst
import com.kaiharimoto.mastertool.core.duel.CardKind
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelReach
import com.kaiharimoto.mastertool.core.duel.DuelRules
import com.kaiharimoto.mastertool.core.duel.DuelSight
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.DuelVerb
import com.kaiharimoto.mastertool.core.duel.DuelVerbs
import com.kaiharimoto.mastertool.core.duel.DuelView
import com.kaiharimoto.mastertool.core.duel.Outcome
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.ResponseWindow
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.SeatState
import com.kaiharimoto.mastertool.core.duel.ViewCard
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.nameOf
import com.kaiharimoto.mastertool.core.duel.record.DuelResults
import com.kaiharimoto.mastertool.core.duel.text.DuelCommand
import com.kaiharimoto.mastertool.core.duel.text.DuelWords
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelFolds
import com.kaiharimoto.mastertool.core.duel.effects.FxTag
import com.kaiharimoto.mastertool.core.model.Deck

/**
 * The host's side of a networked duel, pure: what a guest's intent comes to on the real table, and what
 * the guest is sent after. A guest names cards by the refs its view gave it — a uid for a card it can
 * see, a veil for one it cannot (an opponent's set card it destroys), a [DuelMirror.deckRef] for a card of
 * a deck by its place — and the host turns them back into uids, refusing anything that names a card the
 * guest was never shown.
 */
object DuelHost {
    /** What the log says when the host lays their own Deck open: only their screen shows it (a guest is sent its backs). */
    const val LOOKS = "looks through their Deck"


    /**
     * Shortcut at a networked table (Phase D §5½ 5): refused in words. The guest's own engine would need cards its view does
     * not hold, and the host's would play moves the guest never saw chosen; the moves are made by hand there.
     */
    const val NO_SHORTCUTS = "Shortcuts are not played at a networked table: make the moves by hand"

    /** Another seat setting this seat's life points outright (the red team, 2026-10): refused in words. */
    const val NOT_YOUR_LP = "Only your own life points are set outright: change theirs by an amount"

    /**
     * The most moves one intent from another seat carries (the red team, 2026-10): a gesture is a handful and a combo played
     * out a few dozen, and every one is kept in the log for good.
     */
    const val MAX_ACTIONS = 400

    /**
     * The longest words a move from another seat carries — a chat line, a note, a lock, a link's note, a token's or a
     * counter's name (the red team, 2026-10): longer is cut here, since the log keeps it in the replay, synced and backed up.
     */
    const val MAX_TEXT = 500

    /** The largest deck a table deals (a Hello's, a Lounge seat's): far past any legal deck, short of a flood. */
    const val MAX_MAIN = 200
    const val MAX_EXTRA = 100
    const val MAX_SIDE = 100

    /** Why a deck of these sizes is too large for a table, or null when it is not. */
    fun tooLarge(main: Int, extra: Int, side: Int = 0): String? =
        if (main > MAX_MAIN || extra > MAX_EXTRA || side > MAX_SIDE) {
            "That deck is too large for the table: at most $MAX_MAIN Main Deck, $MAX_EXTRA Extra Deck and $MAX_SIDE Side Deck cards."
        } else {
            null
        }

    /** [text] cut to [max] characters, never through the middle of a character outside the BMP. */
    fun clip(text: String, max: Int = MAX_TEXT): String {
        if (text.length <= max) return text
        val end = if (text[max - 1].isHighSurrogate()) max - 1 else max
        return text.substring(0, end)
    }

    private const val NOT_THERE = "That card is no longer in the deck"

    /** Why a card is not used where it lies in an open Deck: shown there, its place would be told. */
    const val TAKE_IT_OUT = "Take that card out of your Deck first"

    /**
     * Why a message that names a card in an open Deck does nothing else inside that Deck: the two together would tell where the
     * card lay.
     */
    const val ONE_AT_A_TIME = "Take that card out of your Deck first, and do the rest after it"

    /** Whether a Deck tells nothing now, and answers nothing. */
    private fun silent(s: DuelState): Boolean = s.beforeTurnOne || DuelResults.ending(s) != null

    /**
     * What is in [seat]'s own Deck, for them alone while it lies open on their screen ([Wire.Look]): its cards by name, and of
     * one name by passcode, so nothing of its order is in it. Empty before anybody has chosen who goes first, when what is
     * missing would tell their hand, and once the duel is over.
     */
    fun deck(s: DuelState, seat: Int, catalog: DuelCatalog): List<Int> {
        if (silent(s)) return emptyList()
        val cards = s.seats.getOrNull(seat)?.deck.orEmpty().map(s.cards::getValue)
        return cards.map { catalog.nameOf(it) to it.code }.sortedWith(compareBy({ it.first }, { it.second })).map { it.second }
    }

    /**
     * Whether taking a card out of [seat]'s Deck would show whether it lay over or under one whose place somebody knows: one
     * with unknown cards on both sides.
     */
    private fun tellsPlaces(s: DuelState, seat: Int): Boolean {
        val known = s.seats[seat].deck.map { !s.seen[it].isNullOrEmpty() }
        val first = known.indexOf(false)
        return first >= 0 && known.subList(first, known.lastIndexOf(false)).any { it }
    }

    /**
     * [actions] with every ref turned into a uid, or the reason one could not be. [deck]: what the guest was told is in its Deck
     * ([Wire.Intent.deck]), when it lies open there. A card named out of it is any copy of it, the host's to choose: one nobody
     * knows the place of first, then the lowest uid, so which it was says nothing of where it lay.
     */
    fun resolve(s: DuelState, seat: Int, secret: Long, actions: List<DuelAction>, deck: List<Int>? = null): Pair<List<DuelAction>?, String?> {
        if (actions.size > MAX_ACTIONS) return null to "That is too many moves at once: at most $MAX_ACTIONS"
        val byVeil: Map<Int, Int> by lazy {
            s.cards.keys.associateBy { uid -> DuelView.veil(secret, uid, s.epoch[uid] ?: 0) }
        }
        var problem: String? = null
        val named = LinkedHashMap<Int, Int>()
        val names = deck != null && actions.any { it is DuelAction.Move && DuelMirror.nameOf(it.uid) != null }
        // A Deck that tells nothing answers nothing, whatever else is asked beside it: before the roll is decided, what is missing
        // from it would be the hand.
        if (names && silent(s)) return null to NOT_THERE
        // Whether a card lies in the Deck a message names one out of. Said only of a card its player is shown: they know every
        // card's number, which goes by the decklist, so it would tell which of them were drawn.
        fun inOwn(uid: Int): Boolean = names && s.seats.getOrNull(seat)?.deck?.contains(uid) == true
        /** The copy a [DuelMirror.nameRef] stands for, taken out of the Deck by the first Move of it. */
        fun take(ref: Int) {
            val (of, i) = DuelMirror.nameOf(ref) ?: return
            if (deck == null || problem != null || ref in named) return
            val code = deck.getOrNull(i)?.takeIf { of == seat }
            val held = s.seats.getOrNull(seat)?.deck.orEmpty().filter { it !in named.values && s.cards.getValue(it).code == code }
            val copy = held.minWithOrNull(compareBy({ !s.seen[it].isNullOrEmpty() }, { it }))
            if (copy == null) problem = NOT_THERE else named[ref] = copy
        }
        fun uid(ref: Int): Int {
            if (problem != null) return ref
            if (deck != null && DuelMirror.nameOf(ref) != null) return named[ref] ?: ref.also { problem = TAKE_IT_OUT }
            if (names && DuelMirror.deckOf(ref)?.first == seat) { problem = ONE_AT_A_TIME; return ref }
            DuelMirror.deckOf(ref)?.let { (deckSeat, i) ->
                return s.seats.getOrNull(deckSeat)?.deck?.getOrNull(i) ?: ref.also { problem = NOT_THERE }
            }
            if (ref > 0) {
                if (ref !in s.cards) { problem = "No such card"; return ref }
                if (!DuelSight.sees(s, ref, seat)) { problem = "That card is not one you can see"; return ref }
                if (inOwn(ref)) problem = ONE_AT_A_TIME
                return ref
            }
            // Of a card in their Deck they are not shown, a veil says no more than one that stands for nothing.
            val held = byVeil[ref]?.takeIf { !inOwn(it) || DuelSight.sees(s, it, seat) } ?: return ref.also { problem = "That card has moved out of reach" }
            if (inOwn(held)) problem = ONE_AT_A_TIME
            return held
        }
        fun place(p: Place): Place {
            if (p is Place.Under) return p.copy(host = uid(p.host))
            // On its top or at its bottom a card stays there whatever is taken from between.
            val inside = p is Place.Pile && p.seat == seat && p.kind == PileKind.DECK && p.at != null && p.at != 0 && p.at != -1
            if (names && inside && problem == null) problem = ONE_AT_A_TIME
            return p
        }
        // A list of cards names each card once at most: one longer than the table's cards only repeats itself into the log.
        fun refs(list: List<Int>): List<Int> {
            if (list.size > s.cards.size) {
                if (problem == null) problem = "That names more cards than the table holds"
                return list
            }
            return list.map(::uid)
        }
        // A host card the guest cannot see stays out of its sight (1.0.85, the red team's second pass): it may go to
        // its owner's own piles or side of the field — destroyed, banished, milled — but never to the guest's side,
        // into the guest's hand, or face-up by a flip the guest makes. One list with Ai's ([DuelReach], Phase C).
        fun refuse(why: String) { if (problem == null) problem = why }
        // The turn player through the batch: two End Turns in one intent must not end the host's turn too.
        var active = s.active
        val out = actions.map { a ->
            when (a) {
                is DuelAction.Move -> a.also { take(it.uid) }.copy(uid = uid(a.uid), to = place(a.to), how = a.how?.let(::clip)).also { m -> DuelReach.refusal(s, seat, m)?.let(::refuse) }
                is DuelAction.Position -> a.copy(uid = uid(a.uid)).also { p -> DuelReach.refusal(s, seat, p)?.let(::refuse) }
                is DuelAction.Counter -> a.copy(uid = uid(a.uid), kind = clip(a.kind))
                is DuelAction.ChainAdd -> a.copy(seat = seat, uid = a.uid?.let(::uid), note = clip(a.note), targets = refs(a.targets)).also { c -> DuelReach.refusal(s, seat, c)?.let(::refuse) }
                is DuelAction.Target -> a.copy(seat = seat, from = a.from?.let(::uid), to = refs(a.to)).also { t -> DuelReach.refusal(s, seat, t)?.let(::refuse) }
                // A guest reveals its own cards only: never the host's deck, hand or set cards (1.0.85).
                is DuelAction.Reveal -> a.copy(seat = seat, uids = refs(a.uids)).also { r -> DuelReach.refusal(s, seat, r)?.let(::refuse) }
                is DuelAction.Attack -> a.copy(seat = seat, attacker = uid(a.attacker), target = a.target?.let(::uid))
                is DuelAction.Keep -> a.copy(uid = uid(a.uid))
                is DuelAction.Negate -> a.copy(seat = seat)
                // Its number is the host's to give, and a lock's.
                is DuelAction.Token -> a.copy(seat = seat, name = clip(a.name), uid = null)
                // Life points (the red team, 2026-10): a manual table deals the other player damage by an amount, so a
                // change to theirs stands; set outright, theirs would be a duel won by typing 0. A seat sets only its own.
                is DuelAction.Lp -> a.also { if (it.set != null && it.seat != seat) refuse(NOT_YOUR_LP) }
                is DuelAction.Propose -> a.copy(seat = seat)
                is DuelAction.Decline -> a.copy(seat = seat)
                is DuelAction.Lock -> a.copy(seat = seat, text = clip(a.text), until = clip(a.until), id = null)
                // The turn player moves the phase; the other player asks (Propose).
                is DuelAction.Phase, DuelAction.EndTurn -> a.also {
                    if (active != seat) refuse("It is not your turn: ask them to move on")
                    if (a is DuelAction.EndTurn && !s.solo) active = 1 - active
                }
                is DuelAction.Ping -> a.copy(seat = seat, kind = clip(a.kind), uid = a.uid?.let(::uid))
                // What a guest says or does as itself is always its own seat's.
                is DuelAction.Draw -> a.copy(seat = seat)
                is DuelAction.Shuffle -> a.copy(seat = seat)
                // A card at random (1.0.87): the guest names its pool by refs; chance is the host's, as every roll is.
                is DuelAction.Pick -> a.copy(seat = seat, among = refs(a.among), salt = 0L, how = a.how?.let(::clip))
                is DuelAction.Chat -> a.copy(seat = seat, text = clip(a.text))
                is DuelAction.Thinking -> a.copy(seat = seat)
                is DuelAction.Answer -> a.copy(seat = seat).also {
                    // Only the player a window waits on answers it.
                    if (problem == null && s.window != null && s.window.responder != seat) problem = "That window waits on the other player"
                }
                is DuelAction.Concede -> a.copy(seat = seat)
                is DuelAction.Coin -> a.copy(seat = seat)
                is DuelAction.Dice -> a.copy(seat = seat)
                // The guest puts back its own die and coin only (1.1.9).
                is DuelAction.Stow -> a.copy(seat = seat)
                // The guest throws its own dice and only those; what they read is the host's to stamp (1.0.87).
                is DuelAction.OpeningRoll -> a.copy(seat = seat, values = emptyList(), toss = a.toss?.takeIf { it.valid })
                is DuelAction.GoFirst -> a.copy(seat = seat)
                is DuelAction.Note -> a.copy(seat = seat, text = clip(a.text))
                // The guest's app is this one's version (a Hello's proto; the Lounge's page is served from here): a move
                // it does not know is no player's move, only bytes for the log to keep.
                is DuelAction.Unknown -> a.also { refuse("That move is from another version of the duel") }
                else -> a
            }
        }
        if (problem != null) return null to problem
        return (if (named.isNotEmpty() && tellsPlaces(s, seat)) listOf(DuelAction.Shuffle(seat, PileKind.DECK)) + out else out) to null
    }

    /** What a move is refused with that was made for a table which has moved on since. */
    const val MOVED_ON = "The table moved on while that was on its way. Look again, and answer what stands now."

    /**
     * Why [actions], made by [seat] at the table as it stood at entry [seen], are not made now, or null. Over a slow line the
     * table a guest acts on is one that was: a Pass would answer a window they never saw, and a link resolved by both players at
     * once would take the one under it too. Nor is a window answered that has closed: whoever opened it has gone on. Every other move
     * names its cards, and is held to those.
     */
    fun late(game: DuelGame, seat: Int, actions: List<DuelAction>, seen: Int?): String? {
        if (seen == null || seen == game.cursor) return null
        val w = game.state.window
        if ((w == null || w.responder != seat || w.entry >= seen) && actions.any { it is DuelAction.Answer }) return MOVED_ON
        if (actions.none { it is DuelAction.ChainResolve || it is DuelAction.ChainClear || it is DuelAction.Negate }) return null
        val then = if (seen in 0..game.cursor) game.stateAt(seen).chain else return MOVED_ON
        return if (then == game.state.chain) null else MOVED_ON
    }

    /**
     * [actions] of [seat], its own top card unseen among them, as they are made with the card known. A guest does not know a card
     * of its own Deck, so it Sets one as if it were a monster, and activates one where it lies. The host puts it where such a card
     * goes, as its player would across a table; with no room there it is as they asked, which says nothing of it. What the table
     * would refuse as they asked it stays as they asked it.
     */
    fun settle(s: DuelState, seat: Int, actions: List<DuelAction>, catalog: DuelCatalog): List<DuelAction> {
        val a = actions.singleOrNull() ?: return actions
        val sets = a is DuelAction.Move && a.how == "set" && (a.to as? Place.Zone)?.kind == ZoneKind.MONSTER
        val uid = when {
            sets -> (a as DuelAction.Move).uid
            a is DuelAction.ChainAdd -> a.uid ?: return actions
            else -> return actions
        }
        val card = s.cards[uid] ?: return actions
        val at = s.placeOf(uid) as? Place.Pile
        if (at?.kind != PileKind.DECK || at.seat != seat || DuelSight.sees(s, uid, seat)) return actions
        if (DuelRules.apply(s, a, seat) is Outcome.Refused) return actions
        if (DuelVerbs.kindOf(card, catalog) !in setOf(CardKind.SPELL, CardKind.TRAP, CardKind.FIELD_SPELL)) return actions
        val set = DuelVerbs.actions(s, seat, uid, DuelVerb.SET, catalog).actions.singleOrNull() as? DuelAction.Move ?: return actions
        return if (sets) listOf(set) else listOf(set.copy(pos = CardPosition.FACE_UP_ATK, how = "activate"), a)
    }

    /**
     * An intent from [seat], made on the game if it can be: refused while a response window waits on the
     * other player (unless [force]), and opening one for the other player when their [windows] setting
     * asks for it.
     */
    fun act(
        game: DuelGame,
        seat: Int,
        actions: List<DuelAction>,
        windows: Map<Int, String>,
        force: Boolean = false,
        at: Long = 0L,
        by: Provenance? = null,
        /** The engine's tags, when the moves are a Shortcut's: refused here ([NO_SHORTCUTS]) unless [engine]. */
        fx: List<FxTag?> = emptyList(),
        /**
         * The engine's moves are let in, tags and all (Phase E, E.3): only at a match on this computer, for a seat the app's own
         * search plays. A networked table never passes it.
         */
        engine: Boolean = false,
    ): DuelGame.Result {
        if (!engine && fx.any { it != null }) return DuelGame.Result(game, NO_SHORTCUTS)
        val w = game.state.window
        val tableMoves = actions.any { !it.social && it !is DuelAction.Answer }
        if (w != null && w.opener == seat && tableMoves && !force) {
            return DuelGame.Result(game, "Waiting for ${DuelWords.seatName(game.state, w.responder)} to respond or pass")
        }
        val r = game.act(actions, seat, at, by = by, fx = if (engine) fx else emptyList())
        if (!r.ok) return r
        var s = r.game.state
        // The responder acting closes the window as surely as a Pass does.
        if (w != null && w.responder == seat && tableMoves) s = s.copy(window = null)
        val other = 1 - seat
        if (!s.solo && Windows.opens(actions, windows[other] ?: Windows.OFF)) {
            s = s.copy(window = ResponseWindow(seat, other, r.game.cursor - 1, actions.firstOrNull { !it.social }?.let { it::class.simpleName.orEmpty() } ?: ""))
        }
        return DuelGame.Result(r.game.copy(state = s), null)
    }

    /**
     * The log entries from [from] to the game's cursor, as [seat] reads them; the table at [from] from
     * [folds] when the page keeps one (1.0.86), not from folding the whole duel again.
     */
    fun lines(game: DuelGame, from: Int, seat: Int?, catalog: DuelCatalog, folds: DuelFolds<*>? = null): List<Line> {
        if (from >= game.cursor) return emptyList()
        var s = folds?.takeIf { it.header == game.header }?.sync(game.entries)?.stateAt(from) ?: game.stateAt(from)
        return game.entries.subList(from, game.cursor).map { e ->
            val after = (DuelRules.apply(s, e.action, e.seat) as? Outcome.Ok)?.state ?: s
            val line = Line(e.i, DuelWords.say(s, after, e, seat, catalog), e.seat, chat = e.action is DuelAction.Chat, turn = after.turn, at = e.at)
            s = after
            line
        }
    }

    /** Everything a guest at [seat] is sent after a change: its view, the new lines, whose answer is awaited; its own Deck by name while it lies [open]. */
    fun update(game: DuelGame, seat: Int, from: Int, secret: Long, catalog: DuelCatalog, takeBackFrom: Int? = null, folds: DuelFolds<*>? = null, open: Boolean = false): Wire.Update =
        Wire.Update(
            cursor = game.cursor,
            view = DuelView.of(game.state, seat, secret),
            lines = lines(game, from, seat, catalog, folds),
            waitingFor = game.state.window?.responder,
            takeBackFrom = takeBackFrom,
            deck = if (open) deck(game.state, seat, catalog) else null,
        )

    /** The longest name a guest's Hello gives itself or its deck: both are kept in the duel's header, and its replay. */
    const val MAX_NAME = 60

    /** The seat a guest's [hello] sits at: its deck, and its own and its deck's names cut to [MAX_NAME] (the red team, 2026-10). */
    fun guestSeat(hello: Wire.Hello): SeatSetup =
        SeatSetup(clip(hello.name.trim(), MAX_NAME).ifBlank { "Guest" }, hello.main, hello.extra, null, clip(hello.deckName.trim(), MAX_NAME))

    /** The seat's setting for windows, after a Hello. */
    fun knows(hello: Wire.Hello, secret: Int): String? = when {
        hello.proto != Wire.PROTO -> "That app speaks another version of the duel (${hello.proto}, this one ${Wire.PROTO}). Update both."
        hello.secret != secret -> "The code is not this table's."
        hello.main.isEmpty() -> "Bring a deck with a Main Deck."
        else -> tooLarge(hello.main.size, hello.extra.size)
    }
}

/**
 * The guest's table, built from what the host sent it: a [DuelState] whose cards are the view's refs —
 * a uid for a card it sees, a veil for one it does not — so the guest's page draws, hit-tests and
 * builds intents exactly as a local duel does, and can never hold more than its view.
 */
object DuelMirror {
    private const val DECK_BASE = 2_000_000
    private const val DECK_SPAN = 100_000

    /** The most of everything on one table: two of the largest decks that are opened, and room for tokens, counters and chains. */
    private const val MOST = 2L * Deck.MOST + 200

    /** A deck's card by its place: the guest cannot see which card it is, only where. */
    fun deckRef(seat: Int, index: Int): Int = -(DECK_BASE + seat * DECK_SPAN + index)

    fun deckOf(ref: Int): Pair<Int, Int>? {
        val n = -ref - DECK_BASE
        if (ref >= 0 || n < 0 || n >= DECK_SPAN * 2) return null
        return n / DECK_SPAN to n % DECK_SPAN
    }

    /** Where in a deck's refs those that name a card by [Wire.Update.deck] begin: past the places of any deck. */
    private const val NAMED = 50_000

    /** A card of [seat]'s open Deck, the [index]-th of those it was told are in it: which card it is, and not where. */
    fun nameRef(seat: Int, index: Int): Int = deckRef(seat, NAMED + index)

    fun nameOf(ref: Int): Pair<Int, Int>? = deckOf(ref)?.takeIf { it.second >= NAMED }?.let { (seat, n) -> seat to n - NAMED }

    /** What is said of the top of a Deck that lies open: its cards are in the order of their names there. */
    const val OPEN = "Shut your Deck first: it lies open by name, and what is on top is not shown"

    /**
     * Whether a line read at the mirror ([p]) asks what is in [seat]'s own Deck: it names a card that is not to be found, or
     * takes one by name to the hand, which a Deck is searched for before the rest of the table.
     */
    fun asksOfDeck(p: DuelCommand.Parsed, seat: Int): Boolean = when (p) {
        is DuelCommand.Parsed.Problem -> p.text.startsWith(DuelCommand.NO_CARD)
        is DuelCommand.Parsed.Actions -> p.actions.any { it is DuelAction.Move && it.uid in p.named && it.to.let { to -> to is Place.Pile && to.seat == seat && to.kind == PileKind.HAND } }
        is DuelCommand.Parsed.Many -> p.parts.any { asksOfDeck(it, seat) }
        else -> false
    }

    /** Why [v] is no table to draw, or null for one that is: it has two seats, and no more on it than a duel has. */
    fun refusal(v: DuelView): String? {
        val whole = v.seats.size == 2 && v.seats.all { it.deck >= 0 && it.deckKnown.size <= it.deck } && things(v) <= MOST
        return if (whole) null else "The host sent a table that cannot be drawn."
    }

    /** How much there is on [v] to draw: every card and place, what lies under it and on it, and every link, arrow and lock. */
    private fun things(v: DuelView): Long {
        fun card(c: ViewCard): Long = 1L + c.counters.size + c.under.sumOf(::card)
        fun places(all: List<ViewCard?>): Long = all.sumOf { it?.let(::card) ?: 1L }
        return places(v.emz) + v.seats.sumOf { s ->
            s.deck + s.deckKnown.values.sumOf { card(it) - 1 } + places(s.monsters) + places(s.spells) + places(listOfNotNull(s.field)) +
                listOf(s.hand, s.extra, s.gy, s.banished).sumOf(::places)
        } + v.chain.sumOf { 1L + it.targets.size } + v.arrows.sumOf { 1L + it.to.size } + v.locks.size + v.resolved.size + v.attacks.size +
            v.chance.size + v.thinking.size
    }

    /** [deck]: what is in the viewer's own Deck ([Wire.Update.deck]), which then lies in that order, each by its [nameRef]. */
    fun state(v: DuelView, names: List<String> = emptyList(), deck: List<Int>? = null): DuelState {
        val cards = HashMap<Int, CardInst>()
        val seen = HashMap<Int, Set<Int>>()
        val viewer = v.viewer
        fun add(c: ViewCard, inHidden: Boolean = false): Int {
            cards[c.ref] = CardInst(c.ref, c.code ?: 0, c.owner, c.controller, c.pos, c.counters, c.token, c.name, c.under.map { add(it) }, c.atk, c.def, c.extraDeck)
            // A card the viewer knows in a place it could not otherwise see (revealed, seen go back).
            if (inHidden && c.code != null && viewer != null) seen[c.ref] = setOf(viewer)
            return c.ref
        }
        val seats = v.seats.mapIndexed { i, sv ->
            val hiddenHand = viewer != null && viewer != i
            val open = deck?.takeIf { viewer == i && it.size == sv.deck }
            val cardsOfDeck = open?.mapIndexed { k, code ->
                nameRef(i, k).also { cards[it] = CardInst(it, code, i, i, CardPosition.FACE_DOWN_DEF) }
            } ?: List(sv.deck) { k ->
                val known = sv.deckKnown[k]
                if (known != null) add(known, inHidden = true)
                else deckRef(i, k).also { cards[it] = CardInst(it, 0, i, i, CardPosition.FACE_DOWN_DEF) }
            }
            SeatState(
                name = sv.name.ifBlank { names.getOrElse(i) { "" } },
                lp = sv.lp,
                hand = sv.hand.map { add(it, inHidden = hiddenHand) },
                deck = cardsOfDeck,
                extra = sv.extra.map { add(it, inHidden = viewer != null && viewer != i) },
                gy = sv.gy.map { add(it) },
                banished = sv.banished.map { add(it, inHidden = !it.pos.faceUp && viewer != i) },
                monsters = sv.monsters.map { it?.let { c -> add(c, inHidden = !c.pos.faceUp && viewer != c.controller) } },
                spells = sv.spells.map { it?.let { c -> add(c, inHidden = !c.pos.faceUp && viewer != c.controller) } },
                field = sv.field?.let { c -> add(c, inHidden = !c.pos.faceUp && viewer != c.controller) },
            )
        }
        val emz = v.emz.map { it?.let { c -> add(c, inHidden = !c.pos.faceUp && viewer != c.controller) } }
        return DuelState(
            cards = cards,
            seats = seats,
            emz = emz,
            turn = v.turn,
            active = v.active,
            phase = v.phase,
            chain = v.chain,
            arrows = v.arrows,
            seen = seen,
            thinking = v.thinking,
            solo = v.solo,
            proposal = v.proposal,
            locks = v.locks,
            resolved = v.resolved,
            attacks = v.attacks,
            opening = v.opening,
            chance = v.chance,
            conceded = v.conceded,
        )
    }

    /** A guest's game to draw: the mirror, with no log of its own (the host keeps the log). */
    fun game(v: DuelView, header: DuelHeader, deck: List<Int>? = null): DuelGame =
        DuelGame(header, emptyList(), 0, state(v, deck = deck), 0)
}

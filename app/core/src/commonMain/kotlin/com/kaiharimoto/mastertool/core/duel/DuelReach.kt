package com.kaiharimoto.mastertool.core.duel

/**
 * What a seat may do to a card it cannot see (one list, Phase C): the network's guest is held to it (`DuelHost.resolve`,
 * 1.0.85) and so is Ai at the table, whose knowledge setting covers what it reads but not what it does (the red team's
 * lead: "Ai's own-seat moves may reveal, flip or take the opponent's hidden cards").
 *
 * Another seat's card that [seat] neither owns, controls nor sees may go to its owner's own piles or side of the field —
 * destroyed, banished, milled — but never to [seat]'s side, into [seat]'s hand or under its cards, one laid on top of it
 * included, nor face-up by a flip
 * [seat] makes or onto a field it lands face-up on; it is never put on the chain by [seat]; [seat] reveals only its own
 * cards; and a card in another seat's hand or Deck is never a target.
 */
object DuelReach {
    /** [uid] is another seat's, out of [seat]'s sight and control. */
    fun hidden(s: DuelState, uid: Int, seat: Int): Boolean =
        s.cards[uid]?.let { it.owner != seat && it.controller != seat && !DuelSight.sees(s, uid, seat) } == true

    /** Why [seat] may not make [a] on the table [s] — it takes, turns up, shows or targets a card hidden from it — or null. */
    fun refusal(s: DuelState, seat: Int, a: DuelAction): String? = when (a) {
        is DuelAction.Move -> {
            val to = a.to
            val takes = hidden(s, a.uid, seat) && when (to) {
                is Place.Zone -> to.seat == seat
                // A graveyard or banishment is its owner's whoever's pile it was dropped on.
                is Place.Pile -> to.seat == seat && to.kind != PileKind.GY && to.kind != PileKind.BANISHED
                is Place.Under -> true
                Place.Void -> false
            }
            // Laid on top (`Move.over`): the card there becomes a material of this one, as surely as if it were put beneath it.
            val covers = a.over && to is Place.Zone && to.seat in 0..1 && s.at(to)?.let { it != a.uid && hidden(s, it, seat) } == true
            // Onto the field it is turned up as it lands (a card from a hand or Deck lands face-up unless set): that
            // shows a hidden card as surely as a flip does (the red team on Ai vs Ai, 2026-10).
            val shows = hidden(s, a.uid, seat) && to is Place.Zone && a.pos?.faceUp != false
            when {
                takes || covers -> TAKE
                shows -> FLIP
                else -> null
            }
        }
        is DuelAction.Position -> if (hidden(s, a.uid, seat) && a.pos.faceUp) FLIP else null
        // A hidden card put on the chain is shown to both seats while the chain stands (`DuelSight.onChain`): a peek.
        is DuelAction.ChainAdd -> when {
            a.uid != null && hidden(s, a.uid, seat) -> ACTIVATE
            a.targets.any { inHandOrDeck(s, it, seat) } -> TARGET
            else -> null
        }
        is DuelAction.Target -> if (a.to.any { inHandOrDeck(s, it, seat) }) TARGET else null
        is DuelAction.Reveal -> if (a.uids.any { u -> s.cards[u]?.let { it.owner != seat && it.controller != seat } != false }) REVEAL else null
        else -> null
    }

    /** The first of [actions] [seat] may not make, folded on [s] one at a time, as its reason; null when all may be made. */
    fun check(s: DuelState, seat: Int, actions: List<DuelAction>): String? {
        var state = s
        for (a in actions) {
            refusal(state, seat, a)?.let { return it }
            state = (DuelRules.apply(state, a, seat) as? Outcome.Ok)?.state ?: return null
        }
        return null
    }

    /** Whether [uid] is another seat's, in its hand or Deck: never a target. */
    fun inHandOrDeck(s: DuelState, uid: Int, seat: Int): Boolean {
        val c = s.cards[uid] ?: return false
        if (c.owner == seat) return false
        val p = s.placeOf(uid)
        return p is Place.Pile && (p.kind == PileKind.HAND || p.kind == PileKind.DECK)
    }

    const val TAKE = "That card is not yours to take"
    const val FLIP = "Only its controller turns that card face-up"
    const val TARGET = "A card in their hand or Deck cannot be targeted"
    const val REVEAL = "You can reveal only your own cards"
    const val ACTIVATE = "You can activate only your own cards"
}

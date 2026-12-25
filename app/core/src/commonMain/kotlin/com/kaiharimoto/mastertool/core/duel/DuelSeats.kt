package com.kaiharimoto.mastertool.core.duel

/**
 * Whose cards the person at the table plays (1.0.86). An open pile laid over the field used to answer a
 * right-click with its owner's obvious verb whoever owned it, so the other player's GY offered
 * "Activate" — and activated it as them. Their pile is for pointing at and reading, unless the person
 * plays both seats.
 */
object DuelSeats {
    /**
     * The person plays both seats: a hot-seat (not a networked table, no Ai at the other seat) with both
     * hands face-up — the tester's table.
     */
    fun playsBoth(prefs: DuelPrefs, networked: Boolean, aiSeated: Boolean): Boolean =
        !networked && !aiSeated && prefs.knowledge == DuelPrefs.KNOW_ALL

    /** A card in [pileSeat]'s open pile answers with its verbs, not only Target. */
    fun stripPlays(s: DuelState, pileSeat: Int, bottom: Int, playsBoth: Boolean): Boolean =
        s.solo || pileSeat == bottom || playsBoth

    /**
     * Whether the table shows the person [uid]'s face: [viewers], the eyes it is drawn through (none: all of it), see it;
     * or it lies in the pile they have open ([strip]) and is their own, as `DuelFrames` draws it — a Deck looked through is
     * read card by card, though nobody "sees" a Deck.
     */
    fun shown(s: DuelState, uid: Int, viewers: Set<Int>, strip: Pair<Int, PileKind>? = null): Boolean {
        if (viewers.isEmpty() || viewers.any { DuelSight.sees(s, uid, it) }) return true
        val at = s.placeOf(uid) as? Place.Pile ?: return false
        return strip == at.seat to at.kind && at.kind != PileKind.HAND && s.cards[uid]?.owner in viewers
    }

    /**
     * Whether [uid] lies in the Deck of one of [viewers]: nobody sees it, and it is theirs to play all the same. Revealing the
     * top card, attaching it and summoning it are things effects do, so its keys act on it; what they refuse says nothing of it.
     */
    fun ownDeck(s: DuelState, uid: Int, viewers: Set<Int>): Boolean =
        (s.placeOf(uid) as? Place.Pile)?.let { it.kind == PileKind.DECK && it.seat in viewers } == true
}

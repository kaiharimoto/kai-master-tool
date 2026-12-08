package com.kaiharimoto.mastertool.core.ai

/**
 * Every mode a conversation with Ai can be in, and what it is (Phase I, I.5; F2, "one list per fact"): what it may not touch
 * and what the panel's head calls it. These were a `when` in [AiTools] and another in the panel, each with an `else` a new
 * mode fell into unseen; a new mode is a row here now, and `ArchitectureLawTest` fails on a mode constant without one.
 */
object AiModes {
    class Mode(
        val id: String,
        /** What the panel's head says while a conversation is in it, before the connection's name; null, the connection alone. */
        val heading: String? = null,
        /** It may change a deck ([AiTools.DECK_CHANGING]): never while Ai learns a deck, writes its guide or interviews. */
        val changesDecks: Boolean = true,
        /** It may open another deck ([AiTools.SWITCHING_DECKS]). */
        val opensOtherDecks: Boolean = true,
        /** From the card text and the rules alone: the web and the field closed ([AiTools.FIRST_PRINCIPLES_BARRED]). */
        val textAlone: Boolean = false,
        /**
         * It may ask an advisor (`consult`, O.3a): never where another model's word must not enter — a run from the card text
         * alone, a seat at a table (which must never learn more than the seat sees), an Ai vs Ai seat.
         */
        val takesAdvice: Boolean = true,
        /**
         * Blind work (`BlindWork`): a judgment the person's own answers are held out from — Shootout's hands judged, Sleep's ops
         * tested. The person's seminars are closed there ([SeminarTools]): what they said about a hand is their answer.
         */
        val blind: Boolean = false,
        /**
         * It may send Claude a message (`tell_claude`, S5): opted into, never by default (the review of S5, finding 4) — a
         * chat, which is what a conversation Claude opens is (the panel's, a crew's root). Never an agent, a study's step, a
         * seat at a table, Heavy Swarm's machinery, blind work, or a mode added later until it says so: a word out is a word
         * that could come back.
         */
        val tellsClaude: Boolean = false,
    )

    val ALL: List<Mode> = listOf(
        Mode(AiSession.MODE_CHAT, tellsClaude = true),
        // Fine Tuning, its own study, from first principles, rewriting the guide and writing the book: the deck stays as it is.
        Mode(AiSession.MODE_TUNE, changesDecks = false, opensOtherDecks = false),
        Mode(AiSession.MODE_STUDY, changesDecks = false, opensOtherDecks = false),
        Mode(AiSession.MODE_PRINCIPLES, changesDecks = false, opensOtherDecks = false, textAlone = true, takesAdvice = false),
        Mode(AiSession.MODE_REFACTOR, changesDecks = false, opensOtherDecks = false),
        Mode(AiSession.MODE_WRITE, changesDecks = false, opensOtherDecks = false),
        // Learn from a seminar (2026-12): the person's own play, read and written into the deck's guide and playbook.
        Mode(AiSession.MODE_SEMINAR, heading = "Learning from a seminar", changesDecks = false, opensOtherDecks = false),
        // Learn About You: no deck changed, any deck read.
        Mode(AiSession.MODE_PROFILE, changesDecks = false),
        Mode(AiSession.MODE_PRESENT),
        Mode(AiSession.MODE_RESTYLE),
        Mode(AiSession.MODE_DUEL, heading = "At the duel table", takesAdvice = false),
        Mode(AiSession.MODE_WORLD, heading = "In Ai World"),
        // Shootout (Phase S stage 3): a hand judged and the rubric's interview change no deck and stay on the matchup.
        Mode(AiSession.MODE_SHOOTOUT, changesDecks = false, opensOtherDecks = false, blind = true),
        Mode(AiSession.MODE_RUBRIC, heading = "Shootout interview", changesDecks = false, opensOtherDecks = false),
        // Writing effects (Phase D step 2): the asked cards' scripts and nothing else.
        Mode(AiSession.MODE_EFFECTS, heading = "Writing effects", changesDecks = false, opensOtherDecks = false),
        // A course study reads a guide and writes the deck's: it changes no deck and opens no other.
        Mode(AiSession.MODE_COURSE, changesDecks = false, opensOtherDecks = false),
        Mode(AiSession.MODE_MATCH, takesAdvice = false),
        // An agent of a crew (Phase O): its role's tools alone; a scout changes no deck and opens none on the screen.
        Mode(AiSession.MODE_AGENT, heading = "An agent", changesDecks = false, opensOtherDecks = false),
        // Sleep's Ai part (W.3c): proposes changes to one deck's brain for the person's Keep; no deck, no other deck, no advisor.
        Mode(AiSession.MODE_SLEEP, heading = "Sleep", changesDecks = false, opensOtherDecks = false, takesAdvice = false, blind = true),
        // Heavy Swarm (Phase X): a unit drafts for the advisor's Keep and the advisor judges one draft — no deck, no other deck,
        // and no advisor of their own (a draft is judged by the app's keeper alone). A unit reads the person's seminars (§16).
        Mode(AiSession.MODE_SWARM, heading = "Heavy Swarm", changesDecks = false, opensOtherDecks = false, takesAdvice = false),
        Mode(AiSession.MODE_KEEPER, heading = "The advisor", changesDecks = false, opensOtherDecks = false, takesAdvice = false),
        Mode(AiSession.MODE_PLANNER, heading = "The planner", changesDecks = false, opensOtherDecks = false, takesAdvice = false),
    )

    private val byId: Map<String, Mode> = ALL.associateBy { it.id }

    /** [id]'s mode; a mode this build does not know (a newer one's session) is read as a chat, as it always was. */
    fun of(id: String): Mode = byId[id] ?: byId.getValue(AiSession.MODE_CHAT)

    /** Whether a conversation in [id] may send Claude a word: only a mode that says so; a mode this build does not know never. */
    fun tellsClaude(id: String): Boolean = byId[id]?.tellsClaude == true
}

package com.kaiharimoto.mastertool.core.prefs

import com.kaiharimoto.mastertool.core.look.material.MaterialSettings
import com.kaiharimoto.mastertool.core.ai.lab.LabPrefs
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepProfile
import com.kaiharimoto.mastertool.core.ai.crew.RoutePrefs
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarPrefs
import com.kaiharimoto.mastertool.core.ai.chessy.gifts.GiftCollection
import com.kaiharimoto.mastertool.core.deck.Legality
import com.kaiharimoto.mastertool.core.deck.GenesysRules
import com.kaiharimoto.mastertool.core.ai.voice.VoiceModel
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.mapper.train.MapperTrainPrefs
import com.kaiharimoto.mastertool.core.layout.GroupArrangement
import com.kaiharimoto.mastertool.core.present.PresentPrefs
import com.kaiharimoto.mastertool.core.start.StartPrefs
import com.kaiharimoto.mastertool.core.sync.SyncPrefs
import com.kaiharimoto.mastertool.core.operator.OperatorPrefs
import com.kaiharimoto.mastertool.core.world.WorldPrefs
import kotlinx.serialization.Serializable

/**
 * Master UI names its two themes for the two fills: Paper (light, the default)
 * and Ink (the exact inversion). There is no "system": the family's rule is
 * that the person chooses.
 */
@Serializable
enum class NeueTheme { PAPER, INK }

/**
 * A list of cards kept for consideration (kai, 1.0.19: "a custom list of cards in
 * the database for consideration"): a name and passcodes, in the order they were
 * put on it. Not a deck — no copies, no sections, no limits.
 */
@Serializable
data class CardList(val id: String, val name: String, val ids: List<Int> = emptyList())

/** The arithmetic of [CardList]s, kept here so the menus, the keys and the pop-out agree. */
object CardLists {
    /** [list] with [id] on it, at the end, or taken off if it was there. */
    fun toggle(list: CardList, id: Int): CardList =
        if (id in list.ids) list.copy(ids = list.ids - id) else list.copy(ids = list.ids + id)

    fun add(list: CardList, id: Int): CardList = if (id in list.ids) list else list.copy(ids = list.ids + id)

    /** A new list's id, unused by [lists]. */
    fun newId(lists: List<CardList>): String {
        var n = lists.size + 1
        while (lists.any { it.id == "list-$n" }) n++
        return "list-$n"
    }

    /** A new list's name: "Considering", then "List 2", "List 3"… — never one already taken. */
    fun newName(lists: List<CardList>): String {
        if (lists.none { it.name == "Considering" }) return "Considering"
        var n = 2
        while (lists.any { it.name == "List $n" }) n++
        return "List $n"
    }

    /** [lists] with [changed] in the place of the list with its id. */
    fun replace(lists: List<CardList>, changed: CardList): List<CardList> = lists.map { if (it.id == changed.id) changed else it }
}

/**
 * One saved way of reaching a model (Settings → Ai): which provider, the model chosen,
 * and — for a local server or a CLI — where it is. Never the key: keys live in the
 * app's secret store, outside the database and outside every export.
 */
@Serializable
data class AiConnection(
    val id: String,
    /** A `Providers` id: "anthropic", "claude-code", "ollama"… */
    val provider: String,
    val label: String = "",
    /** The model's id; empty is the provider's own default. */
    val model: String = "",
    /** A local or custom server's base URL, when it is not the provider's. */
    val baseUrl: String? = null,
    /** A CLI's full path, when it is not found on the PATH. */
    val program: String? = null,
    /** How many tokens its model reads at once, when the person says (1.0.56); null is read off the name (`ContextWindows`). */
    val window: Int? = null,
    /**
     * The most this connection's model may do (Phase H, H.4): a ceiling that only ever lowers [AiPrefs.tiers], for a model
     * the person trusts less — one on their own machine, say. No limit by default. The person's alone: Ai never edits a
     * connection (`AiSettings.INTERNAL`), and never switches to one with a higher ceiling (`TierCeiling.within`).
     */
    val ceiling: TierCeiling = TierCeiling(),
    /**
     * O.3b: the advisor model Anthropic's advisor tool consults for this connection ("" for none, the default) — offered
     * only on a valid pair with both models priced (`Advisor.offer`), and then the same for the rest of a conversation.
     */
    val advisor: String = "",
)

/**
 * A connection's ceiling (H.4): per tier, the loosest it may be — [TierPrefs.ALLOW] is no limit, [TierPrefs.ASK] asks the
 * person whatever the tier says, [TierPrefs.OFF] turns it off. Settings offers it as [PRESETS].
 */
@Serializable
data class TierCeiling(
    val write: String = TierPrefs.ALLOW,
    val outward: String = TierPrefs.ALLOW,
    val destructive: String = TierPrefs.ALLOW,
) {
    fun sanitised(): TierCeiling = TierCeiling(fit(write), fit(outward), fit(destructive))

    /** No tier is limited. */
    val none: Boolean get() = sanitised() == TierCeiling()

    /** Every tier of this ceiling is at least as strict as [other]'s: moving from [other] to this one gives nothing. */
    fun within(other: TierCeiling): Boolean {
        val a = sanitised()
        val b = other.sanitised()
        return strict(a.write) >= strict(b.write) && strict(a.outward) >= strict(b.outward) && strict(a.destructive) >= strict(b.destructive)
    }

    /**
     * Tier by tier the stricter of this ceiling and [other] (O.3c's review): an agent on a route's connection is held to both
     * its own connection's ceiling and the one its run began on — neither loosens the other.
     */
    fun with(other: TierCeiling): TierCeiling = TierCeiling(stricter(write, other.write), stricter(outward, other.outward), stricter(destructive, other.destructive))

    /** Its preset's id in [PRESETS], or null for a mix no preset names. */
    val preset: String? get() = PRESETS.entries.firstOrNull { it.value == sanitised() }?.key

    companion object {
        const val NO_LIMIT = "none"
        const val ASK_FIRST = "ask"
        const val NO_WEB = "no-web"
        const val READ_ONLY = "read"

        /** What Settings offers, loosest first. */
        val PRESETS: Map<String, TierCeiling> = linkedMapOf(
            NO_LIMIT to TierCeiling(),
            ASK_FIRST to TierCeiling(TierPrefs.ASK, TierPrefs.ASK, TierPrefs.ASK),
            NO_WEB to TierCeiling(outward = TierPrefs.OFF),
            READ_ONLY to TierCeiling(TierPrefs.OFF, TierPrefs.OFF, TierPrefs.OFF),
        )

        /** How strict a policy is: allow 0, ask 1, off 2; an unknown word is the strictest. */
        fun strict(policy: String): Int = when (policy) {
            TierPrefs.ALLOW -> 0
            TierPrefs.ASK -> 1
            else -> 2
        }

        /** The stricter of two policies. */
        fun stricter(a: String, b: String): String = if (strict(a) >= strict(b)) fit(a) else fit(b)

        private fun fit(p: String): String = p.takeIf { it in TierPrefs.POLICIES } ?: TierPrefs.OFF
    }
}

/**
 * The assistant's settings (Ai, 1.0.43): a field of [NeuePreferences] with a default,
 * so no migration. [enabled] off hides every trace of Ai in the app.
 */
@Serializable
data class AiPrefs(
    val enabled: Boolean = true,
    /** What the assistant is called (kai: "renamable", Ai by default). */
    val name: String = DEFAULT_NAME,
    val connections: List<AiConnection> = emptyList(),
    /** The connection in use, by id; null is the first. */
    val active: String? = null,
    /** How hard the model thinks, where it can be told: "low" … "max"; empty is the provider's default. */
    val effort: String = "",
    /** Destructive steps (deleting a deck or a web) run without asking. Off: Ai asks first. */
    val alwaysAllow: Boolean = false,
    /** The panel beside the page is out. */
    val panelOpen: Boolean = false,
    /** Its width in dp at a scale of one. */
    val panelWidth: Float = DEFAULT_PANEL_WIDTH,
    /** The panel has greeted the person once. */
    val introSeen: Boolean = false,
    /** How the model's thinking shows in the chat: folded to its first lines, open, or not at all (1.0.47). */
    val showReasoning: String = REASONING_FOLDED,
    /** How long and hard Fine Tuning goes: quick, standard or deep (1.0.48). */
    val tuneIntensity: String = "standard",
    /** The speech model the desk transcribes with, on the computer itself (1.0.57, `VoiceModel`). */
    val voiceModel: String = "base.en",
    /** Whether replies are spoken aloud: in talk mode only ("talk"), or never ("never"). */
    val speakReplies: String = SPEAK_IN_TALK,
    /** How fast replies are spoken, 0.5 to 2 (1 is the voice's own pace). */
    val speechRate: Float = 1f,
    /** Whether answers are checked against the card text once written (1.0.58, the fact-check pass). */
    val factCheck: Boolean = true,
    /** Who the assistant is (Chessy, kai): [PERSONA_AI], or [PERSONA_CHESSY], the cat girl who hacked her way in. */
    val persona: String = PERSONA_AI,
    /** Replies Ai has finished for the person since this field arrived: the takeover comes after a few. */
    val uses: Int = 0,
    /** Whether Chessy's takeover has played: [TAKEOVER_NONE] or [TAKEOVER_SEEN]. */
    val takeover: String = TAKEOVER_NONE,
    /** Chessy's full voice in her replies, nya and all (`/catmode`); off, only her greetings and reactions have it. */
    val catMode: Boolean = false,
    /** Whether the takeover plays its sound (kai: "the option to turn off sound in case its too much"). */
    val takeoverSound: Boolean = true,
    /** Whether her petting mode plays its sounds: her meows and purrs, the toys, the chimes (1.1.29). */
    val petSound: Boolean = true,
    /** What Chessy has given you in her room (1.1.31): each gift's id and how many times. Once received, yours for good. */
    val chessyGifts: Map<String, Int> = emptyMap(),
    /**
     * The browser a course study reads in, by its path: the person's own Chrome or Edge, found by itself when empty
     * (Study a course). This device's alone.
     */
    val courseBrowser: String = "",
    /**
     * The most one course study might spend, in tokens, until 1.1.46: kept so older documents read, and ignored — a study
     * has no cap, and goes a part at a time instead (`StudyChunks`).
     */
    val courseCap: Long = 0,
    /**
     * What Ai may do on its own, by tier (Phase H, H.4, `ToolTiers`): changes, reaching outside the app, deleting — each
     * allowed, asked first or off. Reading the app is always allowed. A safeguard: the person's alone (`AiSettings.GUARDS`).
     */
    val tiers: TierPrefs = TierPrefs(),
    /**
     * Which model each kind of agent runs on (Phase O, O.3c, `Routes`): the panel's by default, a preset or the person's own.
     * A safeguard: the person's alone (`AiSettings.GUARDS`), since it chooses what agents spend.
     */
    val routes: RoutePrefs = RoutePrefs(),
    /**
     * Whether a number Ai's own admitted code computed (W.4d, `code_run`) may stand behind a guide entry — always shown as
     * "computed by Ai's code", apart from the app's. On by default; the person's alone (`AiSettings.INTERNAL`).
     */
    val codeProofs: Boolean = true,
    /**
     * W.5a: the brain's insights — the miners' patterns and hypotheses tested on later games. Off by default (the regional
     * rule: additive or off until after Dec 7); the person's alone (`AiSettings.INTERNAL`).
     */
    val brainInsights: Boolean = false,
    /**
     * W.2b: the table's playbook read by card id and weighed by each entry's checked state, contradicted entries never shown
     * (`W.md` §7). Off by default — it changes what Ai reads at the table, so it waits for the person's word after the
     * regional; the person's alone (`AiSettings.INTERNAL`).
     */
    val brainRetrieval: Boolean = false,
    /**
     * h2b/h2c (`O.md` §14.31): a course study runs as one task of a crew of its own, and a Fine Tuning self-study under a crew
     * of its conversation, held to that crew's profile (its deck, and a course's course) as well as the study's rule. Off by
     * default; its Settings row stands since the proof re-run (`StudyCrewProofTest`) held; the person's alone
     * (`AiSettings.INTERNAL`).
     */
    val studyAsCrew: Boolean = false,
    /**
     * Cue cooling (`W.md` §8.2, after Dec 7): with [brainRetrieval] on, the table's playbook block ranks the items Sleep cooled
     * after every warm one, so a cold item is shown only in room the warm ones left. Off by default — it changes what Ai
     * reads at the table; the person's alone (`AiSettings.INTERNAL`).
     */
    val sleepCueCooling: Boolean = false,
    /**
     * Sleep with Ai's own profile (2026-12, `SleepProfile`): its minutes, a spending cap, its connection, its thinking and its
     * parts. A safeguard: the person's alone (`AiSettings.GUARDS`), since it chooses what a sleep spends.
     */
    val sleep: SleepProfile = SleepProfile(),
    /** Seminars (2026-12, `SeminarPrefs`): their language and whether their sound is kept once written out. */
    val seminar: SeminarPrefs = SeminarPrefs(),
    /**
     * Sleep's connection on this device (the review of the brain's finish): connections are each device's own, so the choice is
     * too, never synced. "" for the panel's, or for [sleep]'s own as an older build wrote it.
     */
    val sleepConnection: String = "",
    /** Each agent role's connection on this device (role to connection id), never synced; the synced routes keep the rest. */
    val routeConnections: Map<String, String> = emptyMap(),
    /**
     * Heavy Swarm (Phase X, `docs/phases/X.md` §17): a standing study of a deck and its field, the advisor keeping or undoing
     * what it drafts after the app's gates. Off by default; this desk's alone (`SyncedPrefs.AI_DEVICE`) and the person's alone
     * (`AiSettings.INTERNAL`): Ai never turns it on. Off, nothing of it is built or written.
     */
    val heavySwarm: Boolean = false,
    /**
     * Heavy Swarm (`X.md` §11): while a campaign runs, this desk asks its system not to sleep (the display may). Device-only
     * and the person's alone (`AiSettings.INTERNAL`).
     */
    val swarmKeepAwake: Boolean = false,
    /** Heavy Swarm (`X.md` §11): the app starts when the person logs in, so a campaign is taken up. Device-only, the person's alone. */
    val swarmLoginStart: Boolean = false,
) {
    /** The connection in use, if any is set up. */
    val connection: AiConnection? get() = connections.firstOrNull { it.id == active } ?: connections.firstOrNull()

    fun sanitised(): AiPrefs = copy(
        name = name.trim().take(MAX_NAME).ifBlank { DEFAULT_NAME },
        panelWidth = if (panelWidth.isFinite()) panelWidth.coerceIn(MIN_PANEL_WIDTH, MAX_PANEL_WIDTH) else DEFAULT_PANEL_WIDTH,
        effort = effort.takeIf { it in EFFORTS } ?: "",
        active = active?.takeIf { id -> connections.any { it.id == id } },
        connections = connections.distinctBy { it.id },
        showReasoning = showReasoning.takeIf { it in REASONINGS } ?: REASONING_FOLDED,
        tuneIntensity = tuneIntensity.takeIf { it in listOf("quick", "standard", "deep") } ?: "standard",
        voiceModel = voiceModel.takeIf { id -> VoiceModel.entries.any { it.id == id } } ?: VoiceModel.DEFAULT.id,
        speakReplies = speakReplies.takeIf { it in listOf(SPEAK_IN_TALK, SPEAK_NEVER) } ?: SPEAK_IN_TALK,
        speechRate = if (speechRate.isFinite()) speechRate.coerceIn(0.5f, 2f) else 1f,
        persona = persona.takeIf { it in PERSONAS } ?: PERSONA_AI,
        uses = uses.coerceAtLeast(0),
        takeover = takeover.takeIf { it in listOf(TAKEOVER_NONE, TAKEOVER_SEEN) } ?: TAKEOVER_NONE,
        chessyGifts = GiftCollection.sanitised(chessyGifts),
        tiers = tiers.sanitised(),
        routes = routes.sanitised(),
        sleep = sleep.sanitised(),
    )

    companion object {
        const val PERSONA_AI = "ai"
        const val PERSONA_CHESSY = "chessy"
        val PERSONAS = listOf(PERSONA_AI, PERSONA_CHESSY)
        const val TAKEOVER_NONE = "none"
        const val TAKEOVER_SEEN = "seen"
        const val SPEAK_IN_TALK = "talk"
        const val SPEAK_NEVER = "never"
        const val REASONING_FOLDED = "folded"
        const val REASONING_OPEN = "open"
        const val REASONING_HIDDEN = "hidden"
        val REASONINGS = listOf(REASONING_FOLDED, REASONING_OPEN, REASONING_HIDDEN)
        const val DEFAULT_NAME = "Ai"
        const val MAX_NAME = 24
        const val DEFAULT_PANEL_WIDTH = 400f
        const val MIN_PANEL_WIDTH = 320f
        const val MAX_PANEL_WIDTH = 720f
        val EFFORTS = setOf("", "low", "medium", "high", "xhigh", "max")
    }
}

/**
 * Each tier's policy ([ALLOW], [ASK] or [OFF]), kept as words so a policy a later build adds reads as the default here.
 * Deleting's allow-or-ask stays [AiPrefs.alwaysAllow], which every build reads; [destructive] adds only Off.
 */
@Serializable
data class TierPrefs(
    val write: String = ALLOW,
    val outward: String = ALLOW,
    val destructive: String = ASK,
) {
    fun sanitised(): TierPrefs = TierPrefs(
        write.takeIf { it in POLICIES } ?: ALLOW,
        outward.takeIf { it in POLICIES } ?: ALLOW,
        destructive.takeIf { it == OFF } ?: ASK,
    )

    companion object {
        const val ALLOW = "allow"
        const val ASK = "ask"
        const val OFF = "off"
        val POLICIES = listOf(ALLOW, ASK, OFF)
    }
}

/** Where the window was, so it opens there again. */
@Serializable
data class WindowBounds(
    val x: Float,
    val y: Float,
    val width: Float,
    val height: Float,
    val maximised: Boolean = false,
)

/**
 * The settings of Neue Master Tool, the desktop builder.
 *
 * A second document beside [UiPreferences] rather than more fields in it: that
 * one is the tablet's, and its "Reset layout" and layout migrations are written
 * against the tablet's panes. The desktop shares the parts that are about the
 * *deck* (format, effect search) through [UiPreferences] and keeps everything
 * about the *window* here. Same rules: a field with a default, never a schema
 * migration, and [sanitised] on the way in and out.
 */
@Serializable
data class NeuePreferences(
    val theme: NeueTheme = NeueTheme.PAPER,
    /** The whole interface, as a multiple of the operating system's own scale. */
    val scale: Float = 1f,
    val poolVisible: Boolean = true,
    val inspectorVisible: Boolean = true,
    /** Widths in dp at a scale of one. */
    val poolWidth: Float = DEFAULT_POOL_WIDTH,
    val inspectorWidth: Float = DEFAULT_INSPECTOR_WIDTH,
    /** Cards per row in the pool; zero sizes them to the pane. */
    val poolColumns: Int = 0,
    val filtersOpen: Boolean = false,
    /** The foil on card faces. A style name so that a style added later is a string, not a migration. */
    val foil: String = DEFAULT_FOIL,
    /**
     * How a card's name is drawn: stamped in the foil (the default, kai's pick),
     * foil over an ink outline, or as printed. A name, like [foil], so a style
     * added later is a string rather than a migration.
     */
    val foilNames: String = DEFAULT_FOIL_NAMES,
    val sound: Boolean = false,
    /**
     * The index rail stays out. Off by default: the rail folds away until the
     * pointer reaches the window's left edge, which is the deck's space back.
     */
    val railPinned: Boolean = false,
    /**
     * Download every card's full-size picture in the background and draw from
     * those once they are here. The small renders YGOPRODeck serves for a grid
     * are 268 pixels wide, and a card drawn larger than that is blurred text.
     */
    val hdArt: Boolean = true,
    /**
     * The lens's keys in a row over the main deck, 1.0.9 only. Read by nothing
     * since: kept so a document that carries it still reads.
     */
    val lensKeys: Boolean = true,
    /**
     * The Groups panel down the right of the deck — each group with its count
     * and opening rate. Closed by default, because the width it takes comes off
     * every card.
     */
    val groupsPanel: Boolean = false,
    /** The inspector's sections the user has folded shut, by name ("art", "details", "deck"). */
    val inspectorFolded: List<String> = emptyList(),
    /**
     * Contrast of everything that is not full ink: "standard" or "high". High
     * darkens the grey text, the field borders and the hairlines, in both themes.
     */
    val contrast: String = CONTRAST_STANDARD,
    /**
     * Neue UI's look beyond light and dark (`docs/neue-ui/NEUE-UI.md` §9, §14): null, or "material" — the in-between,
     * designed in its own round. Light and dark stay in [theme], which every build since 1.0 reads, so a build from
     * before Neue UI still reads a theme; a look this build does not know is kept as written and read as [theme]'s.
     */
    val look: String? = null,
    /**
     * The app's logo as it was chosen in Settings from 2026-12-07 to 2026-12-08 (`docs/neue-ui/NEUE-UI.md` §16): [LOGO_AI] or
     * [LOGO_BASIC]. No longer offered or read (kai, 2026-12-08: the corner shows the page's title alone, and the app's icon is
     * Ai's), but kept and written back as it was, as every stored field is. A string, never an enum.
     */
    val logo: String = LOGO_AI,
    /**
     * Material's settings (`docs/neue-ui/MATERIAL.md` §11): one object in the design page's round-five shape, kai's choice
     * of 2026-12-08 by default, so the page's settings line reads straight in. Read while [look] is "material". Synced.
     */
    val material: MaterialSettings = MaterialSettings.KAI,
    /** Material's motion on this device (§11): off, the ground shows one step and takes no more. This device's alone. */
    val materialMotion: Boolean = true,
    val window: WindowBounds? = null,
    /**
     * The deck the builder opens with, by its id (1.0.14). Null, or a deck since
     * deleted, and it opens the deck saved most recently (`StartingDeck`).
     */
    val defaultDeckId: String? = null,
    /** The cards each deck is shown by in the library, by deck id: up to three passcodes, oldest choice first (`DeckCovers`). */
    val covers: Map<String, List<Int>> = emptyMap(),
    /** The artwork chosen for a card, by the card's own passcode: another of its passcodes (`CardArt`). */
    val arts: Map<Int, Int> = emptyMap(),
    /**
     * The pool's Side switch: right-click, double-click and Enter add to the side
     * deck, and Shift adds to the main (`DeskMouse.forPool`).
     */
    val poolToSide: Boolean = false,
    /** 1.0.15's one switch for both; read by nothing since 1.0.17, kept so a document that carries it still reads. */
    val extraSideVisible: Boolean = true,
    /** The extra deck, and the side deck, under the main deck: a switch each (1.0.17). */
    val extraVisible: Boolean = true,
    val sideVisible: Boolean = true,
    /** The palette the groups are coloured from, by name (1.0.17, `GroupMarkers`). */
    val groupPalette: String = DEFAULT_PALETTE,
    /** How large the deck is drawn, as a share of the size that fills its column (the wheel, 1.0.17). */
    val deckZoom: Float = 1f,
    /** How wide the gaps between groups are, as a multiple of the standard gap (Shift and the wheel). */
    val groupGap: Float = 1f,
    /**
     * How the main deck is laid out while its groups are on (kai, 1.0.37): "AS_IS", the deck's
     * own order in pieces; "FITTED", the groups as blocks in bands, touching; "SEPARATE", the
     * same blocks apart (`GroupArrangement`, `GroupBands`).
     */
    val groupArrangement: String = "FITTED",
    /** The Groups column's slides turn by themselves (1.0.18). */
    val slidesAutoplay: Boolean = true,
    /** Save the deck by itself a moment after every change (1.0.18, beside Save). */
    @kotlinx.serialization.SerialName("autoSaveOn")
    val autoSave: Boolean = true,
    /**
     * The shape of the deck's picture (`Ctrl Shift S`, 1.0.23): [SHOT_PICTURE], the
     * cards as the builder draws them, or [SHOT_LIST], a decklist of art, counts and names.
     */
    val shotStyle: String = SHOT_PICTURE,
    /**
     * How Siding shows the cards a plan moves (1.0.49, kai): [SIDING_ART], one picture per
     * copy and no counts, or [SIDING_LIST], a row a card with its count. The siding guide's
     * PDF follows it.
     */
    val sidingView: String = SIDING_ART,
    /**
     * Siding shows the Extra Deck to side out from (1.0.51, kai: "it's rare to need to side
     * extra deck cards"): off by default, and offered only when the Side Deck holds Extra Deck cards.
     */
    val sidingExtra: Boolean = false,
    /**
     * Siding's deck to side from shows the deck's groups (2026-10, kai: "much like how the deck
     * builder allows fitted, as is and groups enabled"): the Main Deck broken into pieces, each
     * outlined in its group's colour. Off, it is the plain ten across it always was.
     */
    val sidingGroups: Boolean = false,
    /** How Siding's Main Deck stands while its groups are on: a [GroupArrangement] by name, as the builder's [groupArrangement]. */
    val sidingArrangement: String = "FITTED",
    /**
     * Siding shows "How they side against you" (2026-10, kai: "have it be a toggled feature so we
     * have more space"): off by default, so the deck to side from has the room.
     */
    val sidingTheirs: Boolean = false,
    /** The tablet's first-run note has been shown (touch swarm, rec 20): a field with a default, no migration. */
    val touchIntroSeen: Boolean = false,
    /** Lists of cards kept for consideration (1.0.19), in the order they were made. */
    val cardLists: List<CardList> = emptyList(),
    /** The list the pool is showing instead of the whole database, by id; null is the database. */
    val poolList: String? = null,
    /** The list a card goes onto with `L` and the menus: the last one shown or edited. */
    val activeList: String? = null,
    /**
     * Zen comes by itself after idle seconds in immersive mode (1.0.16: a switch on
     * the bar). Off, it comes only when asked for with Z. In Settings and off by default since
     * 1.0.88 (kai: "move auto zen to the settings menu and default off"); a document written
     * before then holds it only if it was turned off, so the new default reaches everyone else.
     */
    val autoZen: Boolean = false,
    /**
     * Each group's name on its piece in zen (kai, 1.0.24: "let the user toggle the
     * labels for the groups"), the corner's Labels switch. On unless turned off.
     */
    val zenLabels: Boolean = true,
    /**
     * Text size apart from Interface scale (touch swarm, rec 26): one of
     * [TEXT_SCALES], multiplying the type alone — pane widths, card fits and targets
     * are untouched. Null is the platform's own choice ([textScaleOn]), so a tablet
     * reads a size up without a stored seed; a field with a default, no migration.
     */
    val textScale: Float? = null,
    /**
     * Which way the screen may turn (the phone, v1.3.5): a `ScreenOrientation` key —
     * `portrait`, `landscape` or `auto`. Null is the device's own default, upright on
     * a phone and lying down on a tablet. A field with a default, no migration.
     */
    val orientation: String? = null,
    /**
     * Where the phone's pool dock rests (v1.3.5): a `PoolStop` name. Its own field
     * rather than a pane width, because the tall builder keeps its own settings
     * (`docs/classic/DEVICES.md` §6).
     */
    val phoneDockStop: String = DEFAULT_DOCK_STOP,
    /** Device-local phone grid. Desktop zoom never sets the finger target size. */
    val phoneCardSize: String = "STANDARD",
    /** The previous app saved STANDARD even on untouched phones. Retain explicit Compact or Large choices. */
    val phoneOverview: Boolean = phoneCardSize == "STANDARD",
    /**
     * The foil follows the phone's tilt (kai, v1.3.6): the light on every card moves as
     * the phone is turned, read off gravity (`TiltFilter`). On unless turned off; only
     * where there is a sensor. A field with a default, no migration.
     */
    val foilTilt: Boolean = true,
    /** The assistant (1.0.43): on or off, its name, its connections, its panel. */
    val ai: AiPrefs = AiPrefs(),
    /** Where this device syncs to (1.0.68): this device's own, never synced. */
    val sync: SyncPrefs = SyncPrefs(),
    /** The setup offered on opening (1.0.69): the version last opened here, and the steps done. This device's own. */
    val start: StartPrefs = StartPrefs(),
    /** Present (1.0.70): how a new deck profile starts — style, theme, camera, the creator's name. */
    val present: PresentPrefs = PresentPrefs(),
    /**
     * The 1 and 2 squares on Limited and Semi-Limited cards (1.0.73). Off by default, on kai's word:
     * players know the list. A Forbidden card's 0 always shows — the deck cannot be played with it.
     */
    val limitMarks: Boolean = false,
    /** Duel (1.0.74): one table or two, what the hot-seat shows, the decks chosen last. */
    val duel: DuelPrefs = DuelPrefs(),
    /** Ai World (1.0.97): whether Python may run on this computer, how fast code types in, whether the page follows Ai. */
    val world: WorldPrefs = WorldPrefs(),
    /**
     * The day the builder checks legality on (1.1.1, Phase B): `yyyy-MM-dd`, the list in force then and the cards
     * released by then; blank is today.
     */
    val legalAsOf: String = "",
    /** The builder checks Konami's Genesys format (points, no Link or Pendulum) instead of the Forbidden & Limited list. */
    val genesys: Boolean = false,
    /** The Genesys points cap: 100 unless an event sets another. */
    val genesysCap: Int = GenesysRules.CAP,
    /**
     * Recording a take on Present (1.1.13): the camera and microphone by name, the count-in, the camera live while
     * presenting. This device's own (machines name their cameras differently), never set by Ai.
     */
    val record: com.kaiharimoto.mastertool.core.present.record.RecordPrefs = com.kaiharimoto.mastertool.core.present.record.RecordPrefs(),
    /**
     * The Lounge (`docs/LOUNGE.md`): friends duel from a browser on this computer. Its door's port and address, the
     * tunnel, kai's name there. This device's own, never set by Ai.
     */
    val lounge: com.kaiharimoto.mastertool.core.duel.lounge.LoungePrefs = com.kaiharimoto.mastertool.core.duel.lounge.LoungePrefs(),
    /**
     * Gameplay Mapper's training (Phase I, I.10; M.md §4.4): whether the helper may run the person's Python, which Python,
     * their own plan, the last probe. This device's own, and the person's alone: Ai never turns it on.
     */
    val mapperTrain: MapperTrainPrefs = MapperTrainPrefs(),
    /**
     * Claude at your desk (Phase K, `docs/phases/K.md`): the operator's server, its door through the tunnel, its port. This
     * device's own and the person's alone: set only from its Settings section, never by Ai, an action or a command.
     */
    val operator: OperatorPrefs = OperatorPrefs(),
    /**
     * What draws the desktop's windows (`docs/PERFORMANCE.md` §1): `auto` (Skiko's choice: Direct3D on Windows, Metal on
     * the Mac, OpenGL on Linux), `direct3d`, `opengl` or `software`, read before the first window opens, so a
     * change takes effect at the next start ([Renderer]). This device's own: a graphics card is not a setting to sync.
     */
    val renderer: String = Renderer.AUTO,
    /**
     * The harness lab's budget (`docs/harness/LAB.md`, AUTONOMY A6): what one trial run and one day of the lab may spend. This
     * device's own and kai's alone: changed only in Settings › Lab, never by Ai (internal), never by Claude at the desk
     * (`OperatorReach.REFUSED_PREFS`), never by a variant.
     */
    val lab: LabPrefs = LabPrefs(),
    /**
     * Whether the desktop app gives memory back to the system while it rests (`docs/PERFORMANCE.md` §2.2j, `RestGiveBack`):
     * on by default (kai, 2026-12-09); off, the JVM keeps its own settings at rest. This device's own: it is this
     * computer's memory, measured here. Android does not read it.
     */
    val restGiveBack: Boolean = true,
) {
    /**
     * The text size in force: the chosen one, else a size up on a tablet held at arm's
     * length — and not on a phone, held close, where every letter is a letter off a card.
     */
    fun textScaleOn(touch: Boolean, phone: Boolean = false): Float = textScale ?: if (touch && !phone) TABLET_TEXT_SCALE else 1f

    /** The look in force, as a word: "light" or "dark" from [theme], or [look] where this build has it ([lookBuilt]). */
    fun lookInForce(lookBuilt: (String) -> Boolean = { false }): String =
        look?.takeIf(lookBuilt) ?: if (theme == NeueTheme.INK) LOOK_DARK else LOOK_LIGHT

    /**
     * The app's icon in force, on the window, the taskbar and the Dock: Ai's mark (kai, 2026-12-08: "the app icon itself though
     * should be Ai"), the basic one only while Ai is disabled (it hides every trace of Ai). [logo] is no longer read here: the
     * setting that chose it left Settings that day, and a stored "basic" is kept as written.
     */
    fun logoInForce(): String = if (!ai.enabled) LOGO_BASIC else LOGO_AI

    fun sanitised(): NeuePreferences = copy(
        legalAsOf = legalAsOf.trim().takeIf { Legality.isDate(it) }.orEmpty(),
        genesysCap = genesysCap.coerceIn(MIN_GENESYS_CAP, MAX_GENESYS_CAP),
        scale = if (scale.isFinite()) scale.coerceIn(SCALES.first(), SCALES.last()) else 1f,
        poolWidth = if (poolWidth.isFinite()) poolWidth.coerceIn(MIN_POOL_WIDTH, MAX_POOL_WIDTH) else DEFAULT_POOL_WIDTH,
        inspectorWidth = if (inspectorWidth.isFinite()) {
            inspectorWidth.coerceIn(MIN_INSPECTOR_WIDTH, MAX_INSPECTOR_WIDTH)
        } else {
            DEFAULT_INSPECTOR_WIDTH
        },
        poolColumns = if (poolColumns <= 0) 0 else poolColumns.coerceIn(MIN_POOL_COLUMNS, MAX_POOL_COLUMNS),
        foil = foil.ifBlank { DEFAULT_FOIL },
        foilNames = foilNames.ifBlank { DEFAULT_FOIL_NAMES },
        contrast = if (contrast == CONTRAST_HIGH) CONTRAST_HIGH else CONTRAST_STANDARD,
        look = look?.trim()?.ifBlank { null },
        groupPalette = groupPalette.ifBlank { DEFAULT_PALETTE },
        shotStyle = if (shotStyle == SHOT_LIST) SHOT_LIST else SHOT_PICTURE,
        sidingView = if (sidingView == SIDING_LIST) SIDING_LIST else SIDING_ART,
        deckZoom = if (deckZoom.isFinite()) deckZoom.coerceIn(MIN_ZOOM, 1f) else 1f,
        groupGap = if (groupGap.isFinite()) groupGap.coerceIn(MIN_GAP, MAX_GAP) else 1f,
        groupArrangement = groupArrangement.takeIf { name -> GroupArrangement.entries.any { it.name == name } } ?: "FITTED",
        sidingArrangement = sidingArrangement.takeIf { name -> GroupArrangement.entries.any { it.name == name } } ?: "FITTED",
        covers = covers
            .mapValues { (_, cards) -> cards.distinct().takeLast(COVERS) }
            .filterValues { it.isNotEmpty() },
        arts = arts.filter { (card, art) -> card != art },
        orientation = orientation?.takeIf { it in ORIENTATIONS },
        phoneDockStop = phoneDockStop.takeIf { it in DOCK_STOPS } ?: DEFAULT_DOCK_STOP,
        phoneCardSize = phoneCardSize.takeIf { it in setOf("STANDARD", "LARGE", "COMPACT") } ?: "STANDARD",
        textScale = textScale?.takeIf { it.isFinite() }?.let { t -> TEXT_SCALES.minBy { kotlin.math.abs(it - t) } },
        ai = ai.sanitised(),
        operator = operator.sanitised(),
        window = window?.takeIf {
            it.x.isFinite() && it.y.isFinite() && it.width.isFinite() && it.height.isFinite() &&
                it.width >= MIN_WINDOW_WIDTH && it.height >= MIN_WINDOW_HEIGHT
        },
    )

    /** One step larger on [SCALES], or unchanged at the top. */
    fun zoomedIn(): NeuePreferences = copy(scale = SCALES.firstOrNull { it > scale + 0.001f } ?: SCALES.last())

    /** One step smaller on [SCALES], or unchanged at the bottom. */
    fun zoomedOut(): NeuePreferences = copy(scale = SCALES.lastOrNull { it < scale - 0.001f } ?: SCALES.first())


    /** [sidingArrangement], read. */
    val sidingArranged: GroupArrangement
        get() = GroupArrangement.entries.firstOrNull { it.name == sidingArrangement }
            ?: GroupArrangement.FITTED

    /** [groupArrangement], read. */
    val arrangement: GroupArrangement
        get() = GroupArrangement.entries.firstOrNull { it.name == groupArrangement }
            ?: GroupArrangement.FITTED

    companion object {
        const val MIN_GENESYS_CAP = 10
        const val MAX_GENESYS_CAP = 1000
        const val KEY = "neue.ui"
        const val SIDING_ART = "art"
        const val SIDING_LIST = "list"

        /** The interface scales Ctrl = and Ctrl - step through. A large display wants the top of this. */
        val SCALES = listOf(0.875f, 1f, 1.125f, 1.25f, 1.5f, 1.75f, 2f)

        const val DEFAULT_POOL_WIDTH = 440f
        const val MIN_POOL_WIDTH = 280f
        const val MAX_POOL_WIDTH = 960f
        const val DEFAULT_INSPECTOR_WIDTH = 400f
        const val MIN_INSPECTOR_WIDTH = 320f
        const val MAX_INSPECTOR_WIDTH = 640f
        const val MIN_POOL_COLUMNS = 2
        const val MAX_POOL_COLUMNS = 12
        /** The least a window kept is taken for one: less than any screen has room for (`WindowPlace.least` is a screen's own). */
        const val MIN_WINDOW_WIDTH = 320f
        const val MIN_WINDOW_HEIGHT = 240f
        const val DEFAULT_FOIL = "holo"
        const val DEFAULT_FOIL_NAMES = "foil"
        const val CONTRAST_STANDARD = "standard"
        const val CONTRAST_HIGH = "high"
        const val LOOK_LIGHT = "light"
        const val LOOK_DARK = "dark"
        const val LOOK_MATERIAL = "material"
        const val LOGO_AI = "ai"
        const val LOGO_BASIC = "basic"
        const val COVERS = 3
        const val DEFAULT_PALETTE = "prism"
        const val SHOT_PICTURE = "picture"
        const val SHOT_LIST = "list"
        const val MIN_ZOOM = 0.4f
        const val MIN_GAP = 0.4f
        const val MAX_GAP = 3f

        /** Text size's steps (rec 26): 100, 115 and 130%. */
        val TEXT_SCALES = listOf(1f, 1.15f, 1.3f)
        const val TABLET_TEXT_SCALE = 1.15f
        val ORIENTATIONS = setOf("portrait", "landscape", "auto")
        val DOCK_STOPS = setOf("PEEK", "HALF", "FULL")
        const val DEFAULT_DOCK_STOP = "HALF"

        val DEFAULT = NeuePreferences()
    }
}

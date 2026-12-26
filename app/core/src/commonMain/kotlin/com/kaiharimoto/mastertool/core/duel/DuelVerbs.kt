package com.kaiharimoto.mastertool.core.duel

import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.effects.Chooser
import com.kaiharimoto.mastertool.core.duel.effects.FxTag
import com.kaiharimoto.mastertool.core.model.Attribute
import com.kaiharimoto.mastertool.core.model.Card
import kotlin.concurrent.Volatile

/** What the table needs to know about a card to choose a zone for it — never what its text does. */
enum class CardKind { MONSTER, EXTRA_MONSTER, SPELL, FIELD_SPELL, TRAP, TOKEN }

data class DuelCardInfo(
    val name: String,
    val kind: CardKind,
    val pendulum: Boolean = false,
    val link: Boolean = false,
    /** A Spell's or Trap's kind as printed — Normal, Quick-Play, Continuous, Equip, Field, Ritual, Counter (1.0.79). */
    val sub: String? = null,
    /** A monster's printed ATK and DEF, for the battle chip's suggestion (1.0.86); null when it has none. */
    val atk: Int? = null,
    val def: Int? = null,
    /**
     * Where the card goes as it is activated from the hand, when its own text pays with it — "discard this card" or
     * "send this card from your hand to the GY" to the GY, "banish this card from your hand" banished (1.0.87, kai: "only
     * some cards discard themselves when activated"); null: it is revealed and stays in the hand while the chain stands.
     * A reading of the text for the obvious thing, never a rule: the card can always be moved by hand.
     */
    val handCost: PileKind? = null,
    /** A monster's Level, or an Xyz Monster's Rank ([xyz]), as printed (Phase C stage 2: what Ai reads at the table). */
    val level: Int? = null,
    /** The Level above is a Rank. */
    val xyz: Boolean = false,
    /** A Link Monster's Link rating. */
    val linkRating: Int? = null,
    /** A monster's Attribute as printed (DARK, LIGHT…); null for a Spell, a Trap or when unknown. */
    val attribute: String? = null,
    /** A monster's Type as printed (Pyro, Spellcaster…); null for a Spell or a Trap. */
    val race: String? = null,
    /** The card's kind line as printed, "Effect Monster", "Synchro Tuner Monster"; null when unknown. */
    val typeLine: String? = null,
    /** A Pendulum Monster's Scale. */
    val scale: Int? = null,
) {
    /** A card that goes to the GY once it resolves: a Normal, Quick-Play or Ritual Spell, a Normal or Counter Trap. */
    val leavesOnResolve: Boolean
        get() = (kind == CardKind.SPELL || kind == CardKind.TRAP) && !pendulum &&
            (sub?.lowercase() ?: "") in setOf("normal", "quick-play", "ritual", "counter")

    companion object {
        fun of(card: Card): DuelCardInfo {
            val frame = card.frameType.lowercase()
            val kind = when {
                frame.contains("token") -> CardKind.TOKEN
                card.isExtraDeck -> CardKind.EXTRA_MONSTER
                frame == "spell" && card.race.equals("Field", ignoreCase = true) -> CardKind.FIELD_SPELL
                frame == "spell" -> CardKind.SPELL
                frame == "trap" -> CardKind.TRAP
                else -> CardKind.MONSTER
            }
            val monster = kind == CardKind.MONSTER || kind == CardKind.EXTRA_MONSTER || kind == CardKind.TOKEN
            val sub = if (kind == CardKind.SPELL || kind == CardKind.TRAP || kind == CardKind.FIELD_SPELL) card.race?.takeIf { it.isNotBlank() } else null
            return DuelCardInfo(
                card.name, kind, pendulum = frame.contains("pendulum"), link = frame.contains("link"), sub = sub, atk = card.atk, def = card.def,
                handCost = if (kind == CardKind.MONSTER || kind == CardKind.EXTRA_MONSTER) handCost(card.description) else null,
                level = card.level?.takeIf { monster && card.linkValue == null && !frame.contains("link") },
                xyz = frame.contains("xyz"),
                linkRating = card.linkValue?.takeIf { monster },
                attribute = card.attribute.takeIf { monster && it != Attribute.UNKNOWN }?.name,
                race = card.race?.takeIf { monster && it.isNotBlank() },
                typeLine = card.type.takeIf { it.isNotBlank() },
                scale = card.pendulumScale?.takeIf { frame.contains("pendulum") },
            )
        }

        private val DISCARDS = Regex("\\bdiscard this card\\b|\\bsend this card from your hand to the (gy|graveyard)\\b")
        private val BANISHES = Regex("\\bbanish this card from your hand\\b")

        /** Where a monster's text sends it from the hand to pay for its own effect, if it does (see [DuelCardInfo.handCost]). */
        fun handCost(text: String): PileKind? {
            val t = text.lowercase().replace('\n', ' ')
            return when {
                DISCARDS.containsMatchIn(t) -> PileKind.GY
                BANISHES.containsMatchIn(t) -> PileKind.BANISHED
                else -> null
            }
        }
    }
}

/** The pool's cards, as the duel asks about them. */
fun interface DuelCatalog {
    fun info(code: Int): DuelCardInfo?

    companion object {
        val NONE = DuelCatalog { null }

        /**
         * [source] asked once a passcode and remembered, a miss too (1.0.92): the table asks after the same few dozen
         * cards on every frame, every caption and every line of the log, and reading a card's kind and its hand cost
         * off its text each time was the duel's hottest path. One per pool: a new pool is a new catalog.
         */
        fun cached(source: (Int) -> DuelCardInfo?): DuelCatalog = CachedCatalog(source)
    }
}

/**
 * [DuelCatalog.cached]: a map replaced whole on every miss, never changed in place, so a reader on another thread (Ai's
 * tools, the network) only ever sees a whole map — at worst two threads both ask [source] once, with the same answer.
 * A duel names a hundred or so passcodes, so copying on a miss costs nothing that shows.
 */
internal class CachedCatalog(private val source: (Int) -> DuelCardInfo?) : DuelCatalog {
    @Volatile
    private var known: Map<Int, DuelCardInfo?> = emptyMap()

    /** How many times [source] was asked: what the tests count. */
    internal var asked: Int = 0
        private set

    override fun info(code: Int): DuelCardInfo? {
        val now = known
        if (code in now) return now[code]
        val info = source(code)
        asked++
        known = HashMap<Int, DuelCardInfo?>(now.size * 2 + 4).apply { putAll(known); put(code, info) }
        return info
    }
}

/**
 * A card's name for the log, the command line and Ai: a token's own name, a known card's, or "a card". A card with no face
 * — one a converted replay never showed ([com.kaiharimoto.mastertool.core.duel.replay.DbConvert], code 0) — is "a card never shown".
 */
fun DuelCatalog.nameOf(card: CardInst): String = card.name?.takeIf { card.token }
    ?: info(card.code)?.name ?: when {
        card.token -> "Token"
        card.code == 0 -> NEVER_SHOWN
        else -> "#${card.code}"
    }

/** The name of a card a converted replay never showed. */
const val NEVER_SHOWN = "a card never shown"

/**
 * The verbs a player uses on a card — one list, read by a right-click, a key, a button in the
 * inspector, the command line and Ai, so that "S" on a card and `summon ash` and Ai's `summon` all do
 * the same thing. Each verb turns into ordinary [DuelAction]s; nothing a verb does is beyond a drag.
 */
enum class DuelVerb(val label: String) {
    DEFAULT("Default"),
    ACTIVATE("Activate"),
    SUMMON("Summon"),
    SPECIAL("Special Summon"),
    SET("Set"),
    POSITION("Change position"),
    FLIP("Flip"),
    GRAVE("Send to GY"),
    BANISH("Banish"),
    BANISH_DOWN("Banish face-down"),
    HAND("To hand"),
    DECK_TOP("To top of Deck"),
    DECK_BOTTOM("To bottom of Deck"),
    DECK_SHUFFLE("Shuffle into Deck"),
    EXTRA("To Extra Deck"),
    ATTACH("Attach as material"),
    DETACH("Detach"),
    REVEAL("Reveal"),
    COUNTER_UP("Add a counter"),
    COUNTER_DOWN("Remove a counter"),
    TARGET("Target"),
    /** Into a zone as it is, no chain link: a card placed face-up as a Continuous Spell, a Field Spell put down (1.0.79). */
    PLACE("Place"),
    /** From one zone on the field to another. */
    MOVE("Move"),
    /** In the Battle Phase a face-up Attack Position monster attacks: then a click on their monster, or their life points (1.0.86). */
    ATTACK("Attack"),
    /**
     * The card's written effect does its moves for you (Phase D §5½, kai: "a dedicated choice when interacting with a card
     * if it has one set"): offered only on a card with a script ([Shortcuts]); never a card's default, and never run by a
     * drag or by Activate, which stays the manual verb that puts an effect on the chain by hand.
     */
    SHORTCUT("Shortcut"),
}

object DuelVerbs {

    /** What a verb that has to know a card says of one whose face the person is not shown. */
    const val UNSEEN = "You cannot see that card: point at it, or send it somewhere"

    /**
     * Why [card] does not go in the Field Zone, or null when it does; [card] null for one whoever moves it cannot see, whose
     * words must not say what it is. One the library does not know may be a Field Spell too new for it: it goes. kai (2026-12-24): "Monster can never be in the field zone (for now)" — the
     * one place that says so. It is asked where a move is asked for, never as one is folded: a duel played before the rule
     * opens as it was ([DuelRules]).
     */
    fun fieldZone(card: CardInst?, catalog: DuelCatalog): String? {
        if (card == null) return "A card you cannot see can't go in the Field Zone"
        val monster = kindOf(card, catalog) in setOf(CardKind.MONSTER, CardKind.EXTRA_MONSTER, CardKind.TOKEN)
        return if (monster && known(card, catalog)) "A monster can't go in the Field Zone" else null
    }

    /** Whether [card]'s kind is known, and not taken for a monster's because the library has no such card. */
    fun known(card: CardInst, catalog: DuelCatalog): Boolean = card.token || catalog.info(card.code) != null

    /**
     * [default] for whoever is shown the card's face, or has it in their own Deck, whose default is by its place alone ([shown]);
     * else what needs not know it: it is pointed at.
     */
    fun defaultTo(s: DuelState, seat: Int, uid: Int, catalog: DuelCatalog, shown: Boolean): DuelVerb =
        if (shown) default(s, seat, uid, catalog) else DuelVerb.TARGET

    /**
     * [offered] for whoever is shown the card's face ([shown]); else the verbs that need not know what it is, by where it lies
     * alone ([DuelSelection.blindVerbs]): the same list for a monster, a Spell and a Trap. One of their own Deck ([ownDeck],
     * [DuelSeats.ownDeck]) is revealed and attached too, by effects that never look at it first.
     */
    fun offeredTo(s: DuelState, seat: Int, uid: Int, catalog: DuelCatalog, shortcuts: Shortcuts?, shown: Boolean, ownDeck: Boolean = false): List<DuelVerb> {
        if (shown) return offered(s, seat, uid, catalog, shortcuts)
        val blind = DuelSelection.blindVerbs(s, uid) + if (ownDeck) setOf(DuelVerb.REVEAL, DuelVerb.ATTACH) else emptySet()
        return (listOf(DuelVerb.TARGET) + DuelVerb.entries).distinct().filter { it in blind }
    }

    /** The verb a right-click, a double-tap or Space runs on [uid], for the seat acting. */
    fun default(s: DuelState, seat: Int, uid: Int, catalog: DuelCatalog): DuelVerb {
        val card = s.cards[uid] ?: return DuelVerb.TARGET
        val kind = kindOf(card, catalog)
        return when (val p = s.placeOf(uid)) {
            is Place.Zone -> when {
                card.controller != seat -> DuelVerb.TARGET
                // The Battle Phase's obvious thing for the turn player's attacker is to attack (1.0.86).
                (s.solo || s.active == seat) && canAttack(s, seat, uid) -> DuelVerb.ATTACK
                !card.faceUp && (p.kind == ZoneKind.MONSTER || p.kind == ZoneKind.EMZ) -> DuelVerb.SUMMON
                // A Normal Trap face-up in its zone and on no chain has done its work: set it again (kai, 1.0.95).
                card.faceUp && p.kind == ZoneKind.SPELL && kind == CardKind.TRAP &&
                    catalog.info(card.code)?.sub.equals("Normal", ignoreCase = true) && s.chain.none { it.uid == uid } -> DuelVerb.SET
                else -> DuelVerb.ACTIVATE
            }
            is Place.Pile -> when (p.kind) {
                PileKind.HAND -> when (kind) {
                    CardKind.SPELL, CardKind.FIELD_SPELL -> DuelVerb.ACTIVATE
                    CardKind.TRAP -> DuelVerb.SET
                    else -> DuelVerb.SUMMON
                }
                PileKind.DECK -> DuelVerb.HAND
                PileKind.EXTRA -> DuelVerb.SUMMON
                PileKind.GY, PileKind.BANISHED -> if (p.seat == seat) DuelVerb.ACTIVATE else DuelVerb.TARGET
            }
            is Place.Under -> DuelVerb.DETACH
            else -> DuelVerb.TARGET
        }
    }

    /**
     * The verb a default gesture runs on [uid] at a table where cards may play themselves (D.md §5½ 4): [DuelVerb.SHORTCUT]
     * when [plays] is given (the switch on) and [Shortcuts.playsItself] says so, else [default] exactly. With [plays] null —
     * the switch off — it is [default], whatever [shortcuts] holds.
     */
    fun defaultWith(s: DuelState, seat: Int, uid: Int, catalog: DuelCatalog, shortcuts: Shortcuts?, plays: ((code: Int) -> Boolean)?): DuelVerb =
        if (plays != null && shortcuts?.playsItself(s, seat, uid, catalog, plays) == true) DuelVerb.SHORTCUT
        else default(s, seat, uid, catalog)

    /**
     * The verbs that make sense for [uid] where it is, for the inspector's column — the default first, then Shortcut when
     * [shortcuts] holds a written effect for the card (none at a table without them: every table before the library).
     */
    fun offered(s: DuelState, seat: Int, uid: Int, catalog: DuelCatalog, shortcuts: Shortcuts? = null): List<DuelVerb> {
        val card = s.cards[uid] ?: return emptyList()
        val kind = kindOf(card, catalog)
        val monster = kind == CardKind.MONSTER || kind == CardKind.EXTRA_MONSTER || kind == CardKind.TOKEN
        val list = when (val p = s.placeOf(uid)) {
            is Place.Zone -> buildList {
                add(DuelVerb.ACTIVATE)
                if (p.kind == ZoneKind.MONSTER || p.kind == ZoneKind.EMZ) {
                    if (canAttack(s, seat, uid)) add(DuelVerb.ATTACK)
                    // Face-down, it is flipped first: a row that would only say so is none.
                    add(if (card.faceUp) DuelVerb.POSITION else DuelVerb.SUMMON)
                }
                add(DuelVerb.FLIP)
                add(DuelVerb.TARGET)
                addAll(listOf(DuelVerb.GRAVE, DuelVerb.BANISH, DuelVerb.BANISH_DOWN, DuelVerb.HAND, DuelVerb.DECK_TOP, DuelVerb.DECK_BOTTOM, DuelVerb.DECK_SHUFFLE))
                if (kind == CardKind.EXTRA_MONSTER || card.pendulum(catalog)) add(DuelVerb.EXTRA)
                add(DuelVerb.ATTACH)
                add(DuelVerb.COUNTER_UP)
                if (card.counters.isNotEmpty()) add(DuelVerb.COUNTER_DOWN)
            }
            is Place.Pile -> buildList {
                if (p.kind == PileKind.HAND) {
                    if (monster) { add(DuelVerb.SUMMON); add(DuelVerb.SPECIAL) }
                    add(DuelVerb.SET)
                    add(DuelVerb.ACTIVATE)
                } else {
                    add(DuelVerb.ACTIVATE)
                    if (monster) add(DuelVerb.SPECIAL)
                    if (!monster && p.kind != PileKind.EXTRA) add(DuelVerb.SET)
                }
                if (p.kind != PileKind.EXTRA || card.pendulum(catalog)) add(DuelVerb.PLACE)
                if (p.kind != PileKind.HAND) add(DuelVerb.HAND)
                if (p.kind != PileKind.GY) add(DuelVerb.GRAVE)
                if (p.kind != PileKind.BANISHED) { add(DuelVerb.BANISH); add(DuelVerb.BANISH_DOWN) }
                if (p.kind != PileKind.DECK) { add(DuelVerb.DECK_TOP); add(DuelVerb.DECK_BOTTOM); add(DuelVerb.DECK_SHUFFLE) }
                if (p.kind != PileKind.EXTRA && (kind == CardKind.EXTRA_MONSTER || card.pendulum(catalog))) add(DuelVerb.EXTRA)
                add(DuelVerb.ATTACH)
                add(DuelVerb.REVEAL)
                add(DuelVerb.TARGET)
            }
            is Place.Under -> listOfNotNull(DuelVerb.DETACH, DuelVerb.EXTRA.takeIf { card.extraDeck }, DuelVerb.HAND, DuelVerb.BANISH, DuelVerb.DECK_TOP)
            else -> emptyList()
        }.filterNot { card.extraDeck && it in toHandOrDeck }
        val d = default(s, seat, uid, catalog)
        val written = if (shortcuts?.has(s, seat, uid) == true) listOf(DuelVerb.SHORTCUT) else emptyList()
        return (listOf(d) + written + list).distinct()
    }

    /** Where no Extra Deck monster goes: their keys send it back to the Extra Deck, and one row says that. */
    private val toHandOrDeck = setOf(DuelVerb.HAND, DuelVerb.DECK_TOP, DuelVerb.DECK_BOTTOM, DuelVerb.DECK_SHUFFLE)

    /** Whether [verb] on [uid] puts it in a zone, so a key can ask which one (numbers on the free zones). */
    fun zoneKind(s: DuelState, seat: Int, uid: Int, verb: DuelVerb, catalog: DuelCatalog): ZoneKind? {
        val card = s.cards[uid] ?: return null
        val kind = kindOf(card, catalog)
        val from = s.placeOf(uid)
        if (from is Place.Zone) return null
        val v = if (verb == DuelVerb.DEFAULT) default(s, seat, uid, catalog) else verb
        return when (v) {
            DuelVerb.SUMMON, DuelVerb.SPECIAL -> when (kind) {
                CardKind.SPELL, CardKind.TRAP -> ZoneKind.SPELL
                CardKind.FIELD_SPELL -> ZoneKind.FIELD
                else -> ZoneKind.MONSTER
            }
            DuelVerb.PLACE -> if (kind == CardKind.FIELD_SPELL) ZoneKind.FIELD else ZoneKind.SPELL
            DuelVerb.SET, DuelVerb.ACTIVATE -> when (kind) {
                CardKind.SPELL, CardKind.TRAP -> ZoneKind.SPELL
                CardKind.FIELD_SPELL -> ZoneKind.FIELD
                CardKind.MONSTER -> if (v == DuelVerb.SET) ZoneKind.MONSTER else if (card.pendulum(catalog) && from is Place.Pile && from.kind == PileKind.HAND) ZoneKind.SPELL else null
                else -> if (v == DuelVerb.SET) ZoneKind.MONSTER else null
            }
            else -> null
        }
    }

    /** The card in a seat's own Field Zone, sent to its owner's GY as another takes its place; null for any other zone, and where none is there. */
    fun replaced(s: DuelState, seat: Int, z: Place.Zone): DuelAction? {
        val there = (if (z.kind == ZoneKind.FIELD && z.seat == seat) s.at(z) else null) ?: return null
        return DuelAction.Move(there, Place.Pile(s.cards.getValue(there).owner, PileKind.GY), how = "send")
    }

    /**
     * The actions [verb] on [uid] comes to. [zone], when given, is where it goes (a key's number, the
     * zone under the pointer); otherwise the free zone nearest the middle. [host] is the card an
     * [DuelVerb.ATTACH] goes under. A problem is said in words, never thrown.
     */
    fun actions(
        s: DuelState,
        seat: Int,
        uid: Int,
        verb: DuelVerb,
        catalog: DuelCatalog,
        zone: Place.Zone? = null,
        host: Int? = null,
        /** For [DuelVerb.ATTACK]: a direct attack. Otherwise [host] is the monster attacked. */
        direct: Boolean = false,
        /** For [DuelVerb.SHORTCUT]: the table's written effects; without them no card has one. */
        shortcuts: Shortcuts? = null,
        /** For [DuelVerb.SHORTCUT]: which effect (its id or short name); null asks [chooser] when there are several. */
        effect: String? = null,
        /** For [DuelVerb.SHORTCUT]: who answers the engine's choices; by default the first one cancels. */
        chooser: Chooser = Chooser { Chooser.CANCEL },
        /**
         * A Field Spell goes over the seat's own, which goes to its owner's GY, as the rules have it (B1192). Asked for by a
         * person's own hand and by Ai's typed moves; the app's players and a match are refused as ever.
         */
        over: Boolean = false,
    ): VerbResult {
        val card = s.cards[uid] ?: return VerbResult.no("No such card")
        val from = s.placeOf(uid) ?: return VerbResult.no("That card has left the duel")
        val kind = kindOf(card, catalog)
        val v = if (verb == DuelVerb.DEFAULT) default(s, seat, uid, catalog) else verb
        if (over && kind == CardKind.FIELD_SPELL && from !is Place.Zone && v in setOf(DuelVerb.SUMMON, DuelVerb.SPECIAL, DuelVerb.SET, DuelVerb.ACTIVATE, DuelVerb.PLACE, DuelVerb.MOVE)) {
            val first = replaced(s, seat, zone ?: Place.Zone(seat, ZoneKind.FIELD))
            val next = first?.let { (DuelRules.apply(s, it, seat) as? Outcome.Ok)?.state }
            if (first != null && next != null) {
                // The one there gone first, the verb is made on the table that leaves.
                val r = actions(next, seat, uid, v, catalog, zone, host, direct, shortcuts, effect, chooser)
                if (r.actions.any { it is DuelAction.Move && it.uid == uid && (it.to as? Place.Zone)?.kind == ZoneKind.FIELD }) return r.copy(actions = listOf(first) + r.actions)
            }
        }
        val owner = card.owner
        fun move(to: Place, pos: CardPosition? = null, how: String? = null) = DuelAction.Move(uid, to, pos, how)
        fun into(k: ZoneKind, preferEmz: Boolean = false): Place.Zone? = zone?.takeIf { it.kind == k || (k == ZoneKind.MONSTER && it.kind == ZoneKind.EMZ) }
            ?: nearestFree(s, seat, k, preferEmz)
        // A zone named outright is where the card goes (1.0.79, Ai: "set #1045 to s2" set it in M3): a verb
        // whose kind of zone differs from the one named puts the card there as it is, never somewhere else.
        val named = zone
        if (named != null && v in setOf(DuelVerb.SUMMON, DuelVerb.SPECIAL, DuelVerb.SET, DuelVerb.ACTIVATE, DuelVerb.PLACE, DuelVerb.MOVE)) {
            val fits = when (v) {
                DuelVerb.SUMMON, DuelVerb.SPECIAL -> named.kind == ZoneKind.MONSTER || named.kind == ZoneKind.EMZ ||
                    (kind == CardKind.SPELL || kind == CardKind.TRAP || kind == CardKind.FIELD_SPELL)
                DuelVerb.ACTIVATE -> from is Place.Pile && from.kind == PileKind.HAND && when (kind) {
                    CardKind.SPELL, CardKind.TRAP -> named.kind == ZoneKind.SPELL
                    CardKind.FIELD_SPELL -> named.kind == ZoneKind.FIELD
                    // In a Pendulum Zone named, as in the one it finds by itself: put there, and no chain link.
                    else -> card.pendulum(catalog) && named.kind == ZoneKind.SPELL && (named.index == 0 || named.index == 4)
                }
                else -> false
            }
            if (!fits) {
                if (from is Place.Zone && from == named) return VerbResult.no("It is already there")
                if (named.kind == ZoneKind.FIELD) fieldZone(card, catalog)?.let { return VerbResult.no(it) }
                val face = when (v) {
                    DuelVerb.SET -> if (named.kind == ZoneKind.MONSTER || named.kind == ZoneKind.EMZ) CardPosition.FACE_DOWN_DEF else CardPosition.FACE_DOWN_ATK
                    DuelVerb.MOVE -> null
                    else -> CardPosition.FACE_UP_ATK
                }
                val how = when {
                    from is Place.Zone -> "move"
                    v == DuelVerb.SET -> "set"
                    v == DuelVerb.ACTIVATE -> "activate"
                    else -> "place"
                }
                val list = mutableListOf<DuelAction>(move(named, face, how))
                if (v == DuelVerb.ACTIVATE) list += DuelAction.ChainAdd(seat, uid)
                return VerbResult(list)
            }
        }

        return when (v) {
            DuelVerb.DEFAULT -> VerbResult.no("Nothing to do")
            DuelVerb.SUMMON, DuelVerb.SPECIAL -> when {
                from is Place.Zone -> if (!card.faceUp && (from.kind == ZoneKind.MONSTER || from.kind == ZoneKind.EMZ)) {
                    VerbResult(listOf(DuelAction.Position(uid, CardPosition.FACE_UP_ATK)))
                } else VerbResult.no("It is already on the field")
                kind == CardKind.SPELL || kind == CardKind.TRAP || kind == CardKind.FIELD_SPELL -> actions(s, seat, uid, DuelVerb.ACTIVATE, catalog, zone)
                else -> {
                    val z = into(ZoneKind.MONSTER, preferEmz = kind == CardKind.EXTRA_MONSTER && card.link(catalog))
                        ?: return VerbResult.no("No free Monster Zone")
                    val how = if (v == DuelVerb.SPECIAL || from !is Place.Pile || from.kind != PileKind.HAND) "special" else "normal"
                    VerbResult(listOf(move(z, CardPosition.FACE_UP_ATK, how)))
                }
            }
            DuelVerb.SET -> when {
                from is Place.Zone -> {
                    if (!card.faceUp) return VerbResult.no("It is already set")
                    VerbResult(listOf(DuelAction.Position(uid, if (from.kind == ZoneKind.MONSTER || from.kind == ZoneKind.EMZ) CardPosition.FACE_DOWN_DEF else CardPosition.FACE_DOWN_ATK)))
                }
                kind == CardKind.SPELL || kind == CardKind.TRAP -> {
                    val z = into(ZoneKind.SPELL) ?: return VerbResult.no("No free Spell & Trap Zone")
                    VerbResult(listOf(move(z, CardPosition.FACE_DOWN_ATK, "set")))
                }
                kind == CardKind.FIELD_SPELL -> {
                    val z = into(ZoneKind.FIELD) ?: return VerbResult.no("The Field Zone is taken")
                    VerbResult(listOf(move(z, CardPosition.FACE_DOWN_ATK, "set")))
                }
                else -> {
                    val z = into(ZoneKind.MONSTER) ?: return VerbResult.no("No free Monster Zone")
                    VerbResult(listOf(move(z, CardPosition.FACE_DOWN_DEF, "set")))
                }
            }
            DuelVerb.ACTIVATE -> when {
                from is Place.Zone && !card.faceUp && from.kind != ZoneKind.MONSTER && from.kind != ZoneKind.EMZ ->
                    VerbResult(listOf(DuelAction.Position(uid, CardPosition.FACE_UP_ATK), DuelAction.ChainAdd(seat, uid)))
                from is Place.Zone -> VerbResult(listOf(DuelAction.ChainAdd(seat, uid)))
                from is Place.Pile && from.kind == PileKind.HAND && (kind == CardKind.SPELL || kind == CardKind.TRAP) -> {
                    val z = into(ZoneKind.SPELL) ?: return VerbResult.no("No free Spell & Trap Zone")
                    VerbResult(listOf(move(z, CardPosition.FACE_UP_ATK, "activate"), DuelAction.ChainAdd(seat, uid)))
                }
                from is Place.Pile && from.kind == PileKind.HAND && kind == CardKind.FIELD_SPELL -> {
                    val z = into(ZoneKind.FIELD) ?: return VerbResult.no("The Field Zone is taken")
                    VerbResult(listOf(move(z, CardPosition.FACE_UP_ATK, "activate"), DuelAction.ChainAdd(seat, uid)))
                }
                from is Place.Pile && from.kind == PileKind.HAND && card.pendulum(catalog) -> {
                    val z = zone?.takeIf { it.kind == ZoneKind.SPELL } ?: listOf(0, 4).map { Place.Zone(seat, ZoneKind.SPELL, it) }.firstOrNull { s.at(it) == null }
                        ?: return VerbResult.no("Both Pendulum Zones are taken")
                    VerbResult(listOf(move(z, CardPosition.FACE_UP_ATK, "pendulum")))
                }
                // A monster's effect from the hand: revealed there while the chain stands (DuelSight.onChain), unless its
                // own text pays with it — then to the GY (or banished) as it goes on the chain (1.0.87).
                from is Place.Pile && from.kind == PileKind.HAND -> when (val cost = catalog.info(card.code)?.handCost) {
                    null -> VerbResult(listOf(DuelAction.ChainAdd(seat, uid)))
                    else -> VerbResult(listOf(move(Place.Pile(owner, cost), if (cost == PileKind.BANISHED) CardPosition.FACE_UP_ATK else null, "activate"), DuelAction.ChainAdd(seat, uid)))
                }
                else -> VerbResult(listOf(DuelAction.ChainAdd(seat, uid)))
            }
            DuelVerb.POSITION -> {
                if (from !is Place.Zone || (from.kind != ZoneKind.MONSTER && from.kind != ZoneKind.EMZ)) return VerbResult.no("Only a monster on the field changes position")
                if (!card.faceUp) return VerbResult.no("Flip it face-up first")
                VerbResult(listOf(DuelAction.Position(uid, if (card.defense) CardPosition.FACE_UP_ATK else CardPosition.FACE_UP_DEF)))
            }
            DuelVerb.FLIP -> when {
                from is Place.Zone && (from.kind == ZoneKind.MONSTER || from.kind == ZoneKind.EMZ) ->
                    VerbResult(listOf(DuelAction.Position(uid, if (card.faceUp) CardPosition.FACE_DOWN_DEF else CardPosition.FACE_UP_DEF)))
                from is Place.Zone -> VerbResult(listOf(DuelAction.Position(uid, if (card.faceUp) CardPosition.FACE_DOWN_ATK else CardPosition.FACE_UP_ATK)))
                from is Place.Pile && (from.kind == PileKind.BANISHED || from.kind == PileKind.EXTRA) ->
                    VerbResult(listOf(move(from, if (card.faceUp) CardPosition.FACE_DOWN_DEF else CardPosition.FACE_UP_ATK, "flip")))
                else -> VerbResult.no("It cannot be turned over there")
            }
            DuelVerb.GRAVE -> pileMove(card, from, PileKind.GY, null, if (from is Place.Under) "detach" else "send")
            DuelVerb.BANISH -> pileMove(card, from, PileKind.BANISHED, CardPosition.FACE_UP_ATK, "banish")
            DuelVerb.BANISH_DOWN -> pileMove(card, from, PileKind.BANISHED, CardPosition.FACE_DOWN_DEF, "banish")
            DuelVerb.HAND -> {
                // A card added from the Deck is shown to the other player, as at a table (1.0.79): it is known.
                val search = from is Place.Pile && from.kind == PileKind.DECK && !card.extraDeck
                val r = pileMove(card, from, PileKind.HAND, null, if (search) "search" else "return")
                if (search && r.problem == null) r.copy(actions = r.actions + DuelAction.Reveal(owner, listOf(uid))) else r
            }
            DuelVerb.DECK_TOP -> pileMove(card, from, PileKind.DECK, null, "return", Place.TOP)
            DuelVerb.DECK_BOTTOM -> pileMove(card, from, PileKind.DECK, null, "return", Place.BOTTOM)
            // Shuffled in (kai, 1.0.87): onto the Deck, then the Deck shuffled — one gesture, so its place is never seen.
            DuelVerb.DECK_SHUFFLE -> pileMove(card, from, PileKind.DECK, null, "shuffle", Place.TOP).let { r ->
                if (r.problem == null && !card.extraDeck) r.copy(actions = r.actions + DuelAction.Shuffle(owner, PileKind.DECK)) else r
            }
            // A Pendulum Monster goes to the Extra Deck face-up.
            DuelVerb.EXTRA -> pileMove(card, from, PileKind.EXTRA, if (card.pendulum(catalog)) CardPosition.FACE_UP_ATK else null, "return")
            DuelVerb.ATTACH -> {
                val h = host ?: return VerbResult(emptyList(), needsHost = true)
                VerbResult(listOf(move(Place.Under(h), how = "attach")))
            }
            DuelVerb.DETACH -> if (from is Place.Under) VerbResult(listOf(move(Place.Pile(owner, PileKind.GY), how = "detach")))
                else VerbResult.no("It is not a material")
            DuelVerb.REVEAL -> VerbResult(listOf(DuelAction.Reveal(seat, listOf(uid))))
            DuelVerb.COUNTER_UP -> VerbResult(listOf(DuelAction.Counter(uid, 1)))
            DuelVerb.COUNTER_DOWN -> {
                val k = card.counters.keys.firstOrNull() ?: return VerbResult.no("It has no counters")
                VerbResult(listOf(DuelAction.Counter(uid, -1, k)))
            }
            DuelVerb.PLACE -> {
                val k = when (kind) {
                    CardKind.FIELD_SPELL -> ZoneKind.FIELD
                    else -> ZoneKind.SPELL
                }
                val z = nearestFree(s, seat, k) ?: return VerbResult.no(if (k == ZoneKind.FIELD) "The Field Zone is taken" else "No free Spell & Trap Zone")
                VerbResult(listOf(move(z, CardPosition.FACE_UP_ATK, if (from is Place.Zone) "move" else "place")))
            }
            DuelVerb.MOVE -> VerbResult.no("Move it where? Name a zone: “move it to m4”")
            DuelVerb.ATTACK -> when {
                s.phase != DuelPhase.BATTLE -> VerbResult.no("Attacks are declared in the Battle Phase")
                !canAttack(s, seat, uid) -> VerbResult.no("A monster you control attacks in face-up Attack Position")
                host != null -> VerbResult(listOf(DuelAction.Attack(seat, uid, host)))
                direct -> VerbResult(listOf(DuelAction.Attack(seat, uid, null)))
                else -> VerbResult(emptyList(), needsTarget = true)
            }
            DuelVerb.SHORTCUT -> shortcuts?.use(s, seat, uid, effect, chooser)?.verb() ?: VerbResult.no(Shortcuts.NO_SCRIPT)
            DuelVerb.TARGET -> {
                // A second time takes the arrow away.
                val drawn = s.arrows.firstOrNull { it.seat == seat && it.from == null && uid in it.to }
                VerbResult(listOf(if (drawn == null) DuelAction.Target(seat, null, listOf(uid)) else DuelAction.Target(seat, null, drawn.to, on = false)))
            }
        }
    }

    private fun pileMove(card: CardInst, from: Place, kind: PileKind, pos: CardPosition?, how: String, at: Int? = null): VerbResult {
        // An Extra Deck monster sent to the hand or the Deck goes back to the Extra Deck, as the effects' engine puts it. Asked here
        // and not as a move is folded: a duel played before opens as it was.
        if (card.extraDeck && (kind == PileKind.HAND || kind == PileKind.DECK)) {
            if (from is Place.Pile && from.kind == PileKind.EXTRA) return VerbResult.no("An Extra Deck monster goes to no hand and no Deck")
            return VerbResult(listOf(DuelAction.Move(card.uid, Place.Pile(card.owner, PileKind.EXTRA), null, "return")))
        }
        if (from is Place.Pile && from.kind == kind && kind != PileKind.DECK) return VerbResult.no("It is already there")
        return VerbResult(listOf(DuelAction.Move(card.uid, Place.Pile(card.owner, kind, at), pos, how)))
    }

    /** The free zone of [kind] on [seat]'s side nearest the middle (the Extra Monster Zones first when [preferEmz]). */
    fun nearestFree(s: DuelState, seat: Int, kind: ZoneKind, preferEmz: Boolean = false): Place.Zone? {
        if (kind == ZoneKind.FIELD) return s.freeZones(seat, ZoneKind.FIELD).firstOrNull()
        if (kind == ZoneKind.EMZ) return s.freeZones(seat, ZoneKind.EMZ).firstOrNull()
        val order = listOf(2, 1, 3, 0, 4).map { Place.Zone(seat, kind, it) }.filter { s.at(it) == null }
        if (kind == ZoneKind.MONSTER && preferEmz) {
            val emz = s.freeZones(seat, ZoneKind.EMZ).firstOrNull()
            if (emz != null) return emz
        }
        return order.firstOrNull()
    }

    /**
     * What resolving the newest chain link comes to (1.0.79): the link leaves the chain. Its card stays on
     * the field until the whole chain has resolved (1.0.83, kai); with the last link, every Normal or
     * Quick-Play Spell, Normal or Counter Trap of the chain still face-up in its zone goes to the GY
     * together. [keep] ("resolve keep": a card whose text says it stays) keeps this link's card where it is.
     * The table stays physics; this is the verb.
     */
    fun resolve(s: DuelState, catalog: DuelCatalog, keep: Boolean = false): List<DuelAction> {
        val top = s.chain.lastOrNull() ?: return emptyList()
        val out = mutableListOf<DuelAction>(DuelAction.ChainResolve)
        if (keep && top.uid != null) out += DuelAction.Keep(top.uid)
        if (s.chain.size > 1) return out
        // The chain is over: what resolved in it goes, in the order it resolved.
        val waiting = (s.resolved + listOfNotNull(top.uid.takeUnless { keep })).distinct()
        waiting.forEach { uid ->
            val card = s.cards[uid] ?: return@forEach
            val leaves = card.faceUp && !card.token &&
                s.placeOf(uid).let { it is Place.Zone && it.kind == ZoneKind.SPELL } &&
                catalog.info(card.code)?.leavesOnResolve == true
            if (leaves) out += DuelAction.Move(uid, Place.Pile(card.owner, PileKind.GY), how = "resolve")
        }
        return out
    }

    /**
     * The whole chain resolved, newest link first (1.0.90, `Shift Q`, `resolve all`): each link through [resolve] on the
     * table the one before left, so the chain's Normal Spells and Traps go to the GY together with the last link, as
     * they do a press at a time. Empty when there is no chain.
     */
    fun resolveAll(s: DuelState, catalog: DuelCatalog): List<DuelAction> {
        var st = s
        val out = mutableListOf<DuelAction>()
        while (st.chain.isNotEmpty()) {
            val step = resolve(st, catalog)
            st = DuelRules.applyAll(st, step).first ?: break
            out += step
        }
        return out
    }

    /**
     * Chain Link [link] (1-based) negated by [seat] (1.0.90): the link stays, marked, and resolves doing nothing; an
     * activated Spell or Trap face-up in its zone goes to the GY with it (how "negate"), as a negated activation does. A
     * monster stays where it is — a negated effect leaves it there, and "negate and destroy" is a G after. A problem is
     * said in words.
     */
    fun negate(s: DuelState, seat: Int, link: Int, catalog: DuelCatalog): VerbResult {
        val l = s.chain.getOrNull(link - 1) ?: return VerbResult.no(if (s.chain.isEmpty()) "There is no chain" else "There is no Chain Link $link")
        if (l.negated) return VerbResult.no("Chain Link $link is negated already")
        val out = mutableListOf<DuelAction>(DuelAction.Negate(seat, link))
        val card = l.uid?.let { s.cards[it] }
        if (card != null && !card.token && card.faceUp) {
            val at = s.placeOf(card.uid)
            val kind = kindOf(card, catalog)
            val spellish = kind == CardKind.SPELL || kind == CardKind.TRAP || kind == CardKind.FIELD_SPELL
            if (spellish && at is Place.Zone && (at.kind == ZoneKind.SPELL || at.kind == ZoneKind.FIELD)) {
                out += DuelAction.Move(card.uid, Place.Pile(card.owner, PileKind.GY), how = "negate")
            }
        }
        return VerbResult(out)
    }

    /**
     * Whether [uid] could attack now (1.0.86): the Battle Phase, and a face-up Attack Position monster in a
     * Monster Zone or an Extra Monster Zone that [seat] controls. Only what the table holds — whether it
     * has attacked already, or may, is the players' to say.
     */
    fun canAttack(s: DuelState, seat: Int, uid: Int): Boolean {
        val c = s.cards[uid] ?: return false
        val at = s.placeOf(uid)
        // Only the turn player attacks (1.0.86, the red team: an attack armed earlier fired in the other player's Battle Phase).
        return s.phase == DuelPhase.BATTLE && (s.solo || s.active == seat) && at is Place.Zone && (at.kind == ZoneKind.MONSTER || at.kind == ZoneKind.EMZ) &&
            c.controller == seat && c.faceUp && !c.defense
    }

    fun kindOf(card: CardInst, catalog: DuelCatalog): CardKind =
        if (card.token) CardKind.TOKEN else catalog.info(card.code)?.kind ?: CardKind.MONSTER

    private fun CardInst.pendulum(catalog: DuelCatalog) = catalog.info(code)?.pendulum == true
    private fun CardInst.link(catalog: DuelCatalog) = catalog.info(code)?.link == true
}

/** What a verb comes to: the actions, or why not, or that it needs a card to go under. */
data class VerbResult(
    val actions: List<DuelAction>,
    val problem: String? = null,
    val needsHost: Boolean = false,
    /** An attack waiting for what it attacks: a monster, or the other player directly (1.0.86). */
    val needsTarget: Boolean = false,
    /** A Shortcut's: the engine's tag of each action, in step (`DuelGame.act`'s `fx`); empty for a verb made by hand. */
    val fx: List<FxTag?> = emptyList(),
    /** A Shortcut cancelled (Esc): nothing to commit, and nothing to say. */
    val cancelled: Boolean = false,
) {
    companion object {
        fun no(why: String) = VerbResult(emptyList(), why)
    }
}

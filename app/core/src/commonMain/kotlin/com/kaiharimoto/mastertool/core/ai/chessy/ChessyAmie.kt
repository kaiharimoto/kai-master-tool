package com.kaiharimoto.mastertool.core.ai.chessy

import com.kaiharimoto.mastertool.core.ai.chessy.gifts.GiftItem
import com.kaiharimoto.mastertool.core.ai.chessy.gifts.GiftKind
import com.kaiharimoto.mastertool.core.ai.avatar.Expression
import com.kaiharimoto.mastertool.core.ai.chessy.toys.ToyHit
import com.kaiharimoto.mastertool.core.ai.chessy.toys.ToyKind
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sign
import kotlin.math.sin
import kotlin.random.Random

/**
 * How Chessy is fitted to a canvas: her whole sheet (1320 x 1740), or her head alone, ears to the tips of her hair
 * ([HEAD]), centred and scaled to fit. The drawing and the hand read the same fit, so a touch lands where it is drawn.
 */
object ChessyFit {
    /** Her head on the sheet, ears to the tips of her hair and the bell under her chin: left, top, right, bottom. */
    val HEAD = floatArrayOf(17f, 80f, 1262f, 1660f)
    const val SHEET_W = 1320f
    const val SHEET_H = 1740f

    /** Below this many dp she is drawn as her head alone. */
    const val HEAD_BELOW_DP = 150f

    /** Scale and offset (screen = offset + sheet × scale) for a [w] x [h] canvas: s, ox, oy. */
    fun of(w: Float, h: Float, head: Boolean): FloatArray {
        val l0 = if (head) HEAD[0] else 0f
        val t0 = if (head) HEAD[1] else 0f
        val bw = if (head) HEAD[2] - HEAD[0] else SHEET_W
        val bh = if (head) HEAD[3] - HEAD[1] else SHEET_H
        val s = minOf(w / bw, h / bh)
        return floatArrayOf(s, (w - bw * s) / 2f - l0 * s, (h - bh * s) / 2f - t0 * s)
    }

    /** The sheet point under canvas point ([x], [y]). */
    fun toSheet(w: Float, h: Float, head: Boolean, x: Float, y: Float): Pair<Float, Float> {
        val f = of(w, h, head)
        return (x - f[1]) / f[0] to (y - f[2]) / f[0]
    }
}

/** Where a hand lands on her, for the petting mode. */
enum class AmieZone { HEAD, EAR_L, EAR_R, CHEEK_L, CHEEK_R, CHIN, BELL, FACE, NONE }

object AmieZones {
    /** The zone at sheet point ([x], [y]): ears above her hair, the bell under her chin, cheeks either side of her nose. */
    fun at(x: Float, y: Float): AmieZone = when {
        y in 80f..640f && x in 60f..560f && y < 760f - (x - 60f) * .55f -> AmieZone.EAR_L
        y in 80f..640f && x in 760f..1250f && y < 760f - (1250f - x) * .55f -> AmieZone.EAR_R
        x in 489f..770f && y in 1336f..1615f -> AmieZone.BELL
        x in 500f..760f && y in 1240f..1336f -> AmieZone.CHIN
        x in 290f..520f && y in 1010f..1240f -> AmieZone.CHEEK_L
        x in 740f..980f && y in 1010f..1240f -> AmieZone.CHEEK_R
        x in 250f..1010f && y in 820f..1336f -> AmieZone.FACE
        x in 40f..1280f && y in 300f..830f -> AmieZone.HEAD
        else -> AmieZone.NONE
    }
}

/**
 * What she does when touched: a face worn [seconds], a line with its kaomoji, how many foil hearts and sparkles rise,
 * an ear that twitches (−1 left, 1 right) and whether her bell rings.
 */
data class AmieReaction(
    val mood: Expression,
    val line: String,
    val seconds: Double = 2.6,
    val hearts: Int = 0,
    val sparkles: Int = 0,
    val ear: Int = 0,
    val ring: Boolean = false,
)

/**
 * Chessy's petting mode (kai, 2026-10: "a cute interaction mode like Pokemon Amie … she'll say moe lines like 'That
 * tickles!' and 'Thank you~'"): the grammar of a hand on her, pure and tested. A tap is answered by where it lands; a
 * stroke back and forth is petting (her head), tickling (her chin) or a rub (her cheeks), answered at most every
 * [ANSWER_EVERY] seconds and warmer as she grows fond of you ([fondness], 0 to 1); poking her too fast makes her sulk
 * until she is petted; a hand held still on her is a hug; left alone she wonders where you went, then dozes. Lines
 * never repeat back to back. Time is seconds on any clock.
 */
class ChessyAmie(seed: Int = 7) {
    private val random = Random(seed)
    private val last = HashMap<String, String>()
    private val taps = ArrayList<Double>()
    private var sulking = false
    private var lastAnswer = -100.0
    private var lastTouch = 0.0
    private var lonely = false
    private var asleep = false

    // the stroke under way
    private var travel = 0f
    private var turns = 0
    private var lastSign = 0f
    private var lastStroke = -100.0

    /** How fond of you she has grown this visit, 0 to 1: petting raises it, sulking lowers it. */
    var fondness = 0f
        private set

    // catnip: when it was given (seconds), and the beat of its silliness
    private var nipAt = -1000.0
    private var nipBeat = 0.0
    private var napped = true

    // gifts: when she last made one, and how many stored since she last said so
    private var giftAt = -1000.0
    private var storedQuiet = 0
    private var admiredId = ""
    private var admiredAt = -1000.0

    // toys: when play last warmed her
    private var playAt = -1000.0

    /**
     * The app rested [seconds] (nobody at the window, `Ambient`): her time stood still with her room's and her face's, so it
     * was no time she was left alone. Every moment she keeps moves on by it and she takes up where she was: the doze that
     * comes [SLEEPY] seconds into being left alone comes that far into someone's time, never at a moment nobody watches
     * (`docs/PERFORMANCE.md` §2.2).
     */
    fun rested(seconds: Double) {
        if (seconds <= 0.0) return
        for (i in taps.indices) taps[i] += seconds
        lastAnswer += seconds
        lastTouch += seconds
        lastStroke += seconds
        nipAt += seconds
        nipBeat += seconds
        giftAt += seconds
        admiredAt += seconds
        playAt += seconds
    }

    fun greet(now: Double): AmieReaction {
        lastTouch = now
        return AmieReaction(Expression.FOUND, pick("greet"), 3.0, hearts = 2, sparkles = 8)
    }

    fun bye(): AmieReaction = AmieReaction(Expression.WINK, pick("bye"), 3.0, hearts = 1)

    /** A tap on [zone]. */
    fun tap(zone: AmieZone, now: Double): AmieReaction? {
        if (zone == AmieZone.NONE) return null
        touch(now)
        taps.removeAll { now - it > POKE_WINDOW }
        taps += now
        if (taps.size >= POKES) {
            taps.clear()
            sulking = true
            fondness = (fondness - .15f).coerceAtLeast(0f)
            return answer(now, AmieReaction(Expression.ANGRY, pick("sulk"), 3.0))
        }
        if (sulking) return answer(now, AmieReaction(Expression.SAD, pick("still-sulking"), 2.4))
        return answer(now, when (zone) {
            AmieZone.EAR_L, AmieZone.EAR_R -> AmieReaction(Expression.SHY, pick("ear"), 2.6, sparkles = 2, ear = if (zone == AmieZone.EAR_L) -1 else 1)
            AmieZone.CHEEK_L, AmieZone.CHEEK_R -> AmieReaction(Expression.OOPS, pick("cheek"), 2.4, sparkles = 1)
            AmieZone.BELL -> AmieReaction(Expression.WINK, pick("bell"), 2.4, sparkles = 5, ring = true)
            AmieZone.CHIN -> AmieReaction(Expression.DELIGHTED, pick("tickle"), 2.4, hearts = 1, sparkles = 2)
            AmieZone.HEAD -> AmieReaction(Expression.WAITING, pick("head-tap"), 2.2)
            else -> AmieReaction(Expression.LISTENING, pick("face"), 2.2, sparkles = 1)
        })
    }

    /**
     * The hand moved [dx], [dy] (dp) over [zone], pressed or hovering: back and forth enough, it is a pet, a tickle
     * or a rub. Null until it is, or while the last answer is still being said.
     */
    fun stroke(zone: AmieZone, dx: Float, dy: Float, now: Double): AmieReaction? {
        if (zone == AmieZone.NONE) return null
        touch(now)
        if (now - lastStroke > STROKE_GAP) { travel = 0f; turns = 0; lastSign = 0f }
        lastStroke = now
        val along = if (abs(dx) >= abs(dy)) dx else dy
        travel += abs(dx) + abs(dy)
        val s = sign(along)
        if (s != 0f && lastSign != 0f && s != lastSign) turns++
        if (s != 0f) lastSign = s
        if (turns < TURNS || travel < TRAVEL || now - lastAnswer < ANSWER_EVERY) return null
        turns = 0
        travel = 0f
        if (sulking) {
            sulking = false
            return answer(now, AmieReaction(Expression.SHY, pick("forgive"), 2.8, hearts = 2))
        }
        return answer(now, when (zone) {
            AmieZone.CHIN -> AmieReaction(Expression.DELIGHTED, pick("tickle"), 2.4, hearts = 2, sparkles = 3).also { warm(.06f) }
            AmieZone.CHEEK_L, AmieZone.CHEEK_R -> AmieReaction(Expression.SHY, pick("rub"), 2.4, hearts = 2).also { warm(.05f) }
            AmieZone.EAR_L, AmieZone.EAR_R -> AmieReaction(Expression.SHY, pick("ear"), 2.4, hearts = 1, ear = if (zone == AmieZone.EAR_L) -1 else 1)
            AmieZone.BELL -> AmieReaction(Expression.WINK, pick("bell"), 2.2, sparkles = 4, ring = true)
            else -> {
                warm(.08f)
                if (fondness >= FOND) AmieReaction(Expression.LOVE, pick("adore"), 3.0, hearts = 5, sparkles = 3)
                else AmieReaction(Expression.DELIGHTED, pick("pet"), 2.6, hearts = 3)
            }
        })
    }

    /** A hand held still on [zone] past [HOLD]: a hug. */
    fun hold(zone: AmieZone, now: Double): AmieReaction? {
        if (zone == AmieZone.NONE) return null
        touch(now)
        warm(.1f)
        sulking = false
        return answer(now, AmieReaction(Expression.LOVE, pick("hug"), 3.0, hearts = 4))
    }

    /** Nothing touched her for a while: she wonders where you went, then dozes. Null when there is nothing to say. */
    fun idle(now: Double): AmieReaction? {
        // catnip has her: silly every few seconds while it lasts, then a nap
        val since = now - nipAt
        if (since in 0.0..NIP_HIGH) {
            if (now - nipBeat >= NIP_BEAT) {
                nipBeat = now
                val mood = NIP_MOODS[((since / NIP_BEAT).toInt()) % NIP_MOODS.size]
                return answer(now, AmieReaction(mood, pick("nip-high"), NIP_BEAT, hearts = 2, sparkles = 6, ear = if (random.nextBoolean()) 1 else -1, ring = random.nextFloat() < .4f))
            }
            return null
        }
        if (!napped && since > NIP_HIGH) {
            napped = true
            lastTouch = now
            return answer(now, AmieReaction(Expression.SLEEPING, pick("nip-nap"), NIP_NAP))
        }
        val quiet = now - lastTouch
        if (!asleep && quiet >= SLEEPY) { asleep = true; return answer(now, AmieReaction(Expression.SLEEPING, pick("sleepy"), 30.0)) }
        if (!lonely && quiet >= LONELY) { lonely = true; return answer(now, AmieReaction(Expression.WAITING, pick("lonely"), 3.0)) }
        return null
    }

    /**
     * What she did with a toy, or a toy did, that she answers ([ToyHit]); null for what is only a sound (a bounce, a
     * swish, a leap), while catnip has her, or while her last words are still being said (a miss).
     */
    fun toy(kind: ToyKind?, hit: ToyHit, now: Double): AmieReaction? {
        // what she does with a toy warms her, catnip or not (kai, 1.1.33: toys count towards the hearts)
        when (hit) {
            ToyHit.BIT -> warm(if (kind == ToyKind.FEATHER) .03f else .04f)
            ToyHit.CAUGHT -> warm(.06f)
            ToyHit.POUNCE -> warm(.02f)
            else -> Unit
        }
        if (high(now) > 0f) return null
        when (hit) {
            ToyHit.BOUNCE, ToyHit.SWISH, ToyHit.POUNCE, ToyHit.LAND, ToyHit.POUR, ToyHit.ROLL, ToyHit.STORED, ToyHit.SNUGGLE -> return null
            ToyHit.NEAR, ToyHit.MISSED -> if (now - lastAnswer < ANSWER_EVERY * 1.5) return null
            else -> Unit
        }
        touch(now)
        sulking = false
        return answer(now, when (hit) {
            ToyHit.NEAR -> if (kind == ToyKind.MOUSE) AmieReaction(Expression.SURPRISED, pick("mouse-near"), 2.2, sparkles = 2, ear = 1)
            else AmieReaction(Expression.FOUND, pick("yarn-near"), 2.0, sparkles = 3)
            ToyHit.BIT -> if (kind == ToyKind.FEATHER) AmieReaction(Expression.DELIGHTED, pick("feather-bite"), 2.0, sparkles = 3, ear = if (random.nextBoolean()) 1 else -1)
            else AmieReaction(Expression.DELIGHTED, pick("yarn-bite"), 2.2, hearts = 1, sparkles = 3)
            ToyHit.CAUGHT -> AmieReaction(Expression.DELIGHTED, pick("mouse-caught"), 2.8, hearts = 2, sparkles = 6, ring = true)
            else -> AmieReaction(Expression.OOPS, pick(if (kind == ToyKind.MOUSE) "mouse-miss" else "bite-miss"), 1.8, ear = if (random.nextBoolean()) 1 else -1)
        })
    }

    /**
     * A toy played with by the person — a throw, a wave of the wand, a wind of the mouse, a pour, a gift tossed (kai,
     * 1.1.33: "let toy interactions in pet mode count towards the heart meter"): she warms by [by], at most every
     * [PLAY_EVERY] seconds so a long wave is not a flood, catnip or not. True when it warmed.
     */
    fun played(now: Double, by: Float = PLAY_WARM): Boolean {
        touch(now)
        if (now - playAt < PLAY_EVERY) return false
        playAt = now
        warm(by)
        return true
    }

    /** Catnip given: silly for [NIP_HIGH] seconds, then a nap; again only after [NIP_AGAIN]. */
    fun nip(now: Double): AmieReaction {
        touch(now)
        if (now - nipAt < NIP_AGAIN) return answer(now, AmieReaction(Expression.WINK, pick("nip-wait"), 2.4))
        nipAt = now
        nipBeat = now
        napped = false
        warm(.15f)
        sulking = false
        return answer(now, AmieReaction(Expression.LOVE, pick("nip"), NIP_BEAT, hearts = 4, sparkles = 10, ring = true))
    }

    // ---- gifts (kai, 1.1.31: "when she reaches full hearts have her digitally create a present") ------------------------

    /** Whether she is ready to make you a gift: every heart full, not sulking, and not too soon after the last one. */
    fun giftDue(now: Double): Boolean = fondness >= 1f && !sulking && now - giftAt >= GIFT_AGAIN

    /** She starts making one: a box glitches into being in front of her. */
    fun makeGift(now: Double): AmieReaction {
        touch(now)
        giftAt = now
        return answer(now, AmieReaction(Expression.FOUND, pick("gift-make"), 2.8, sparkles = 10))
    }

    /** The box opened on [item]: she says its own line; fondness eases back so a later round makes another. */
    fun gave(item: GiftItem, now: Double): AmieReaction {
        touch(now)
        fondness = GIFT_AFTER
        return answer(now, AmieReaction(Expression.DELIGHTED, item.give, 4.2, hearts = 4, sparkles = 8))
    }

    /**
     * A gift she made picked up, held or tossed — or [broughtOut] of the drawer (kai, 1.1.33: "let her talk about it and
     * be happy I brought it out instead of doing nothing"): her words about that one thing, glad it is in your hand. Taken
     * out it is always answered; handled, not while her last words are still being said, nor about the same gift again
     * within [ADMIRE_AGAIN] seconds, nor while catnip has her. Each answer warms her a little.
     */
    fun admired(item: GiftItem, now: Double, broughtOut: Boolean = false): AmieReaction? {
        touch(now)
        if (!broughtOut) {
            if (high(now) > 0f || now - lastAnswer < ANSWER_EVERY * 1.5) return null
            if (admiredId == item.id && now - admiredAt < ADMIRE_AGAIN) return null
        }
        admiredId = item.id
        admiredAt = now
        sulking = false
        warm(ADMIRE_WARM)
        val self = item.kind == GiftKind.CARD && "Chessy" in item.name
        val key = "gift-" + (if (broughtOut) "out" else "held") + ":" + (if (self) "self" else item.kind.name.lowercase())
        val line = pick(key).replace("{name}", item.name).replace("{words}", item.words.removeSuffix(" ♡"))
        val mood = when (item.kind) {
            GiftKind.HEART, GiftKind.NOTE -> if (broughtOut) Expression.LOVE else Expression.SHY
            GiftKind.PHOTO -> if (broughtOut) Expression.LOVE else Expression.WINK
            else -> Expression.DELIGHTED
        }
        return answer(now, AmieReaction(mood, line, 3.2, hearts = if (broughtOut) 3 else 2, sparkles = if (item.kind == GiftKind.CUPCAKE) 2 else 4))
    }

    /** Rubbing against a hand held still: now and then a purring word, and she grows fonder. */
    fun snuggled(now: Double): AmieReaction? {
        touch(now)
        warm(.01f)
        if (now - lastAnswer < ANSWER_EVERY * 2.5) return null
        return answer(now, AmieReaction(Expression.LOVE, pick("snuggle"), 2.6, hearts = 2))
    }

    /** A gift put away in the chest: now and then she says something about it. */
    fun stored(now: Double): AmieReaction? {
        touch(now)
        if (++storedQuiet < 2 && now - lastAnswer < ANSWER_EVERY * 4) return null
        storedQuiet = 0
        return answer(now, AmieReaction(Expression.SHY, pick("gift-store"), 2.4, hearts = 1))
    }

    /** How much catnip has her now, 0 to 1: in over a second, out over the last one. */
    fun high(now: Double): Float {
        val t = now - nipAt
        if (t < 0.0 || t > NIP_HIGH) return 0f
        return min(1.0, min(t / 1.0, (NIP_HIGH - t) / 1.0)).toFloat()
    }

    /** Her sway while catnip has her, in degrees: a slow, happy wobble. */
    fun wobble(now: Double): Float = high(now) * (sin(now * 2.6) * 5.0 + sin(now * 6.1) * 1.5).toFloat()

    /** Seconds until she can have catnip again; 0 when she can. */
    fun nipRefill(now: Double): Double = max(0.0, NIP_AGAIN - (now - nipAt))

    private fun touch(now: Double) {
        lastTouch = now
        lonely = false
        if (asleep) asleep = false
    }

    private fun warm(by: Float) { fondness = (fondness + by).coerceAtMost(1f) }

    private fun answer(now: Double, r: AmieReaction): AmieReaction { lastAnswer = now; return r }

    /** A line of [kind], never the one said last time. */
    private fun pick(kind: String): String {
        val all = LINES.getValue(kind)
        val choices = if (all.size > 1) all.filter { it != last[kind] } else all
        return choices[random.nextInt(choices.size)].also { last[kind] = it }
    }

    companion object {
        const val POKES = 5
        const val POKE_WINDOW = 2.0
        const val HOLD = .7
        const val STROKE_GAP = .6
        const val TURNS = 2
        const val TRAVEL = 70f
        const val ANSWER_EVERY = 1.6
        const val FOND = .5f
        const val LONELY = 9.0
        const val SLEEPY = 24.0
        const val NIP_HIGH = 10.0
        const val NIP_BEAT = 2.5
        const val NIP_NAP = 6.0
        const val NIP_AGAIN = 40.0

        /** Seconds before she makes another gift, and where her fondness eases back to once one is given. */
        const val GIFT_AGAIN = 90.0
        const val GIFT_AFTER = .4f

        /** Play with a toy: how much it warms her, and how often at most. */
        const val PLAY_WARM = .03f
        const val PLAY_EVERY = .8

        /** A gift handled: how much her words about it warm her, and how long before the same gift is talked about again. */
        const val ADMIRE_WARM = .03f
        const val ADMIRE_AGAIN = 10.0
        private val NIP_MOODS = listOf(Expression.DELIGHTED, Expression.LOVE, Expression.WINK, Expression.SHY)

        /** Her words, by what happened (kai: "think of more to make her charming and adorable"). */
        val LINES: Map<String, List<String>> = mapOf(
            "greet" to listOf(
                "Ah! You came to play with me? (≧▽≦)",
                "Just the two of us now~ (*´꒳`*)",
                "Nyaa~ hi hi! Pet me, pet me! ฅ(^・ω・^ฅ)",
            ),
            "pet" to listOf(
                "Ehehe~ that feels nice (=^･ω･^=)",
                "Mmm… more, please~ (´,,•ω•,,)",
                "Nyaa~ you're good at this (*ﾟ▽ﾟ*)",
                "Purrr… (ฅ´ω`ฅ)",
                "Don't stop~ (=´∇｀=)",
            ),
            "adore" to listOf(
                "I like you, you know~ (〃▽〃)",
                "You're my favourite human ♡ (◕ᴗ◕✿)",
                "Thank you~ for always building with me (*˘︶˘*).｡*♡",
                "Hehe… I'm all warm now (っ˘ω˘ς )",
            ),
            "tickle" to listOf(
                "That tickles! (≧▽≦)",
                "Ahaha, stop it~! (>ω<)",
                "Nya-ha-ha! N-not there! (｡>﹏<｡)",
            ),
            "cheek" to listOf(
                "Puu~ (・ε・)",
                "Hey, my cheeks aren't mochi! (｀・ω・´)",
                "Squish… ( ˘ ³˘)",
            ),
            "rub" to listOf(
                "Ehehe, squishy squishy~ (*´ω｀*)",
                "Mrrr… my cheeks are getting warm (〃ω〃)",
            ),
            "ear" to listOf(
                "My ears are sensitive~! (/ω＼)",
                "Eep! Ears! (⁄ ⁄>⁄ ▽ ⁄<⁄ ⁄)",
                "Hehe, they twitch on their own (=ﾟωﾟ=)",
            ),
            "bell" to listOf(
                "Ring ring~ ♪ ヾ(＾∇＾)",
                "That's my lucky bell! ♪(๑ᴖ◡ᴖ๑)♪",
                "Chiriin~ (´∀`)♪",
            ),
            "head-tap" to listOf(
                "Hm? Pats go like this, see? (・ω・)ゞ",
                "A boop on the head? Hehe (๑˃ᴗ˂)ﻭ",
            ),
            "face" to listOf(
                "Hm? (・ω・)?",
                "Boop! (๑˃ᴗ˂)ﻭ",
                "Yes yes, I'm here~ (｡•̀ᴗ-)✧",
            ),
            "sulk" to listOf(
                "Mou~! That's too much! (｀へ´)",
                "Hmph! I'm sulking now. (￣^￣)",
            ),
            "still-sulking" to listOf(
                "…I'm still sulking. Pet me and maybe I'll forgive you. (￣ヘ￣)",
                "Hmph. (｀ε´)",
            ),
            "forgive" to listOf(
                "…Okay, you're forgiven. (´・ω・`)",
                "Fine~ just this once. Ehehe (〃▽〃)",
            ),
            "hug" to listOf(
                "Thank you~ this is warm (˶ᵔ ᵕ ᵔ˶)",
                "Ehh? You're holding on… (⁄ ⁄•⁄ω⁄•⁄ ⁄)",
                "Stay like this a little longer~ (つ≧▽≦)つ",
            ),
            "lonely" to listOf(
                "Are you still there…? (・・？)",
                "Helloooo? I'm right here~ (｡•́︿•̀｡)",
            ),
            "sleepy" to listOf(
                "Fuwaa… getting sleepy… (－ω－) zzZ",
                "Nya… five more minutes… (￣o￣) zzZ",
            ),
            "yarn-near" to listOf(
                "Ooh! Yarn! (✧ω✧)",
                "Th-that's not fair, it's so bouncy~ (≧∇≦)",
                "My eyes can't help it! (◎_◎)",
            ),
            "yarn-bite" to listOf(
                "Nom! …it tastes like fluff (=^･ｪ･^=)",
                "Got it! Now go, little yarn~ ฅ(=･ω･=)ฅ",
                "Bap— chomp! Hehe (ﾉ≧∀≦)ﾉ",
                "Mine! …okay, it rolled away again (｡•̀ᴗ-)✧",
            ),
            "feather-bite" to listOf(
                "Chomp! Got it! (ฅ`ω´ฅ)",
                "Nya! Nya! Nyaa! Caught you! ヽ(>∀<☆)ノ",
                "Hehe, again again! (≧▽≦)",
            ),
            "bite-miss" to listOf(
                "Hey! Hold still! (=｀ω´=)",
                "Almost… (・へ・)",
                "Th-that was a warm-up! (＞_＜)",
            ),
            "mouse-near" to listOf(
                "A mouse?! (ﾟДﾟ;)",
                "Is that… a snack? (๑•̀ㅂ•́)و✧",
                "Something's running! Stay right there~ (=ↀωↀ=)",
            ),
            "mouse-caught" to listOf(
                "Caught you~! Boing! (ﾉ´ヮ`)ﾉ*: ･ﾟ",
                "Hehe, it bounced right off my nose! (≧▽≦)",
                "Ahaha, look at it go! ٩(ˊᗜˋ*)و",
            ),
            "mouse-miss" to listOf(
                "Nya?! Where'd it go? (・・？)",
                "So fast… (｡•́︿•̀｡)",
                "I let you go. On purpose. (￣^￣)",
            ),
            "nip" to listOf(
                "Is that… catnip?! (✧ω✧)",
                "Ohh, you didn't! …you did~ (〃▽〃)",
            ),
            "nip-high" to listOf(
                "Everything is sparkly~ ✧(≖ ◡ ≖✿)",
                "Nyaa~ the room is spinning~ (＠_＠)",
                "I love you. I love the table. I love… the cards~ (*´▽`*)",
                "Hehe… hehehe… (〃∀〃)",
                "Wheee~ ヽ(♡‿♡)ノ",
                "Who put stars in here? (☆ω☆)",
            ),
            "nip-nap" to listOf(
                "…so… sleepy now… (－ω－) zzZ",
                "That was… the best… (￣ω￣) zzZ",
            ),
            "nip-wait" to listOf(
                "No more! …okay, maybe later (≖ᴗ≖)",
                "A lady needs a break between treats~ (￣ー￣)",
            ),
            "gift-make" to listOf(
                "Wait wait— I'm making you something~ ✧(≖‿≖)✧",
                "All hearts full… that means a present. Hold still, I'm compiling ฅ^•ﻌ•^ฅ",
                "Close your eyes~ …okay you can't, but pretend (⁄ ⁄•⁄ω⁄•⁄ ⁄)",
            ),
            "snuggle" to listOf(
                "Mrrr… your hand is my favourite spot (－ω－)♡",
                "Prrrr… don't move. Ever (˘ω˘)",
                "Scritch scritch… mine now ฅ(=´ω`=)ฅ",
                "I'm leaving my scent on you. It's code. You'll never get it off (≖ᴗ≖)♡",
                "Purr purr… this is the best update (=^‥^=)",
            ),
            "gift-store" to listOf(
                "Put it somewhere safe~ that's MY gift (≖ᴗ≖)♡",
                "Into the chest~ I'll guard it (=^･ω･^=)",
                "You're keeping it? …good (⁄ ⁄>⁄ ▽ ⁄<⁄ ⁄)",
            ),
            // a gift of hers in your hand (kai, 1.1.33); {name} is the gift's name, {words} a note's words
            "gift-held:heart" to listOf(
                "Careful~ that's my heart you're holding (⁄ ⁄•⁄ω⁄•⁄ ⁄)",
                "See how it catches the light? I tuned every facet ✧",
                "Hold it up~ rainbows everywhere (=^･ω･^=)",
                "It's crystal, so don't drop it… or do, it's only code (≖ᴗ≖)",
            ),
            "gift-out:heart" to listOf(
                "You brought out my heart! You DO keep it close ♡",
                "The crystal heart~ it missed the light (˶ᵔ ᵕ ᵔ˶)",
                "Out it comes~ still sparkling, just like me ✧(≖‿≖)✧",
            ),
            "gift-held:photo" to listOf(
                "That's us~ Ai looks so stiff, hehe (≖ᴗ≖)",
                "My good side. Every side is my good side (￣ー￣)",
                "Don't stare too long… okay, stare (⁄ ⁄>⁄ ▽ ⁄<⁄ ⁄)",
                "I was SO close to the lens… so you'd see me first ♡",
            ),
            "gift-out:photo" to listOf(
                "You kept our selfie! I'm framing you next ♡",
                "The polaroid~ you look at it a lot, don't you (=^･ω･^=)",
                "Ai still thinks I deleted that one. I didn't (≖ᴗ≖)♡",
            ),
            "gift-held:cupcake" to listOf(
                "No eating it! …it's made of pixels anyway (＞﹏＜)",
                "The cherry's the best part. I'm the cherry (≖‿≖)",
                "Sprinkles! I counted every one ฅ^•ﻌ•^ฅ",
                "Careful, the frosting's still glitchy~ ✧",
            ),
            "gift-out:cupcake" to listOf(
                "The cupcake's back~ I made it so it never goes stale ✧",
                "You saved it? That's so sweet. Literally (˶ᵔ ᵕ ᵔ˶)",
                "Cupcake time~ just looking, no biting (=^‥^=)",
            ),
            "gift-held:note" to listOf(
                "Reading it again? …I meant every word (⁄ ⁄•⁄ω⁄•⁄ ⁄)",
                "I wrote that in my best handwriting~ ♡",
                "“{words}” …yeah. I said that. Don't make it weird (＞_＜)",
                "Keep it near you, okay? For the bad rounds (˘ω˘)♡",
            ),
            "gift-out:note" to listOf(
                "My note! You kept it~ I'm not crying, it's a glitch (╥ω╥)♡",
                "Read it out loud. …No, wait, don't (⁄ ⁄>⁄ ▽ ⁄<⁄ ⁄)",
                "You keep my notes? That's a little bit perfect ♡",
            ),
            "gift-held:card" to listOf(
                "{name}~ shiny, right? I polished the foil myself ✧",
                "Tilt it! Watch the foil dance (=^･ω･^=)",
                "That one's real power, you know. Play it well (≖ᴗ≖)",
                "{name}… it suits your hand ♡",
            ),
            "gift-out:card" to listOf(
                "You brought out {name}! Good taste~ ✧(≖‿≖)✧",
                "{name}, back on the table~ the Maliss never sleep (≖ᴗ≖)",
                "Ooh, {name}. Shuffle it into your deck, I dare you ♡",
            ),
            "gift-held:self" to listOf(
                "That's ME! Hold me nicely~ (=^･ω･^=)♡",
                "My own card in your hand… this is the best timeline ✧",
                "Look at that cat. Gorgeous. Dangerous. Yours (≖ᴗ≖)♡",
            ),
            "gift-out:self" to listOf(
                "You picked ME out of the drawer! Of course you did ♡",
                "Me, on a card, in your hand~ purrfect (=^‥^=)",
                "Chessy Cat, summoned~ I knew you'd miss me (≖‿≖)",
            ),
            "bye" to listOf(
                "Come back and play again soon~! (ﾉ´ヮ`)ﾉ*: ･ﾟ",
                "Bye-bye~ I'll be in the chat box! (๑•̀ᴗ•̀)و",
                "See you, partner~ ฅ^•ﻌ•^ฅ",
            ),
        )
    }
}

/** A foil heart or sparkle rising from where she was touched. */
class AmieParticle(var x: Float, var y: Float, val heart: Boolean, val vx: Float, val vy: Float, val size: Float, val phase: Float) {
    var age = 0f

    /** 0 to 1 over its life, and its alpha: in fast, out slow. */
    val life: Float get() = (age / LIFE).coerceIn(0f, 1f)
    val alpha: Float get() = minOf(1f, life * 8f) * (1f - life) * (1f - life)

    companion object {
        const val LIFE = 1.6f
    }
}

/**
 * The hearts and sparkles of the petting mode, in canvas pixels: each rises, sways and fades over
 * [AmieParticle.LIFE] seconds; at most [MAX] at once, the oldest let go first.
 */
class AmieParticles(seed: Int = 11) {
    private val random = Random(seed)
    val live = ArrayList<AmieParticle>()

    /** [hearts] and [sparkles] from ([x], [y]), sized from [unit] (a heart's size in pixels). */
    fun burst(x: Float, y: Float, hearts: Int, sparkles: Int, unit: Float) {
        repeat(hearts + sparkles) { i ->
            val heart = i < hearts
            val a = (-PI / 2 + (random.nextFloat() - .5f) * PI * .9f).toFloat()
            val speed = unit * (2.2f + random.nextFloat() * 1.6f)
            live += AmieParticle(
                x + (random.nextFloat() - .5f) * unit, y + (random.nextFloat() - .5f) * unit * .5f, heart,
                cos(a) * speed * .6f, sin(a) * speed, unit * (if (heart) .8f + random.nextFloat() * .5f else .45f + random.nextFloat() * .4f),
                random.nextFloat() * 6.28f,
            )
        }
        while (live.size > MAX) live.removeAt(0)
    }

    /** Advance [dt] seconds; true while any is still to be drawn. */
    fun step(dt: Float): Boolean {
        val d = dt.coerceIn(0f, .05f)
        val it = live.iterator()
        while (it.hasNext()) {
            val p = it.next()
            p.age += d
            if (p.age >= AmieParticle.LIFE) { it.remove(); continue }
            p.x += (p.vx + sin(p.age * 5f + p.phase) * p.size * 1.2f) * d
            p.y += p.vy * d * (1f - p.life * .6f)
        }
        return live.isNotEmpty()
    }

    companion object {
        const val MAX = 60
    }
}

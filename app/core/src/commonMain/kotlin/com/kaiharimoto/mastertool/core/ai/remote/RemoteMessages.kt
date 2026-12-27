package com.kaiharimoto.mastertool.core.ai.remote

import com.kaiharimoto.mastertool.core.ai.feedback.Feedback as FeedbackTaps
import com.kaiharimoto.mastertool.core.ai.crew.CrewForm
import com.kaiharimoto.mastertool.core.sync.Sha256
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * What a paired phone may send the desk (O.3e; `O.md` §10.2, item 4): five kinds, never a permission. Tiers, profiles and
 * safeguards are the desk's Settings alone; a Start names a profile saved on the desk, never carries one.
 */
@Serializable
sealed interface RemoteMessage {
    /**
     * An answer to a question in the tray: yes grants, so it is signed; no and assume grant nothing. A yes signs [print], the
     * question as the phone showed it ([RemoteMessages.print]), so a yes read off a planted or stale screen never grants
     * another question of the same id (the review of slice 11).
     */
    @Serializable
    @SerialName("answer")
    data class Answer(val conversation: String, val question: String, val reply: String, val approval: Approval? = null, val print: String = "") : RemoteMessage

    /** Stop a task, or a whole crew when [task] is empty: it only ever ends work. */
    @Serializable
    @SerialName("stop")
    data class Stop(val conversation: String, val task: String = "") : RemoteMessage

    /**
     * Start a crew from a profile on the desk, by its name, with a brief and a budget of [minutes] chosen on the phone.
     * Always signed — over the profile and the minutes, so the budget the person approved is the one that runs.
     */
    @Serializable
    @SerialName("start")
    data class Start(
        val profile: String,
        val brief: String,
        val minutes: Int = 0,
        val approval: Approval? = null,
        /**
         * The deck the crew works on, as the phone was shown it (the red team on 680dbe9c): its id signed by its hash, its
         * name in the prompt. The desk refuses when another deck is open. "" for none open.
         */
        val deck: String = "",
        val deckName: String = "",
        /**
         * Nothing from outside the app (IMPROVEMENTS #74, #78): the desk dialog's switch, from the phone. Said on the prompt and
         * signed when on ([approves]), so a desk that cannot read it refuses the signature rather than start a crew that reads
         * outside; off, the signed id is as it always was.
         */
        val insideOnly: Boolean = false,
    ) : RemoteMessage

    /**
     * Keep or undo one of a run's changes in its review. Always signed: an undo writes too. [change] is its number in the
     * conversation's review — unique there across every crew run, since a new write takes one past the highest recorded and
     * the record keeps every decided one — and [print] the change as the phone showed it ([RemoteMessages.print]), signed,
     * so a signature made from a stale screen never keeps or undoes another change (the review of slice 10).
     */
    @Serializable
    @SerialName("review")
    data class Review(val conversation: String, val change: String, val keep: Boolean, val approval: Approval? = null, val print: String = "") : RemoteMessage

    /**
     * Pause, resume or confirm a standing schedule. Always signed: a schedule acts unattended. [print] is the schedule's
     * fingerprint as the phone was shown it (`Schedules.print`): signed, and a confirm is refused when the schedule has
     * changed since — a yes is to what the person saw.
     */
    /**
     * The person's one-tap feedback on a crew's change (AUTONOMY §3): good, not good or not now ([Feedback.KINDS]). Ground truth
     * the loop is graded by, so signed like a Review, over the change as the phone showed it ([RemoteMessages.print]); the
     * desk works the print out again before it keeps the tap.
     */
    @Serializable
    @SerialName("feedback")
    data class Feedback(val conversation: String, val change: String, val kind: String, val approval: Approval? = null, val print: String = "") : RemoteMessage

    @Serializable
    @SerialName("schedule")
    data class Schedule(val id: String, val op: String, val print: String = "", val approval: Approval? = null) : RemoteMessage

    /**
     * Heavy Swarm (Phase X, `X.md` §5.7): reverse one decision of the advisor's journal to [to] (keep or undo), with the
     * person's [why]. Always signed, over the entry's [print] as the phone showed it (`SwarmFeed.print`).
     */
    @Serializable
    @SerialName("swarm-reverse")
    data class SwarmReverse(val campaign: String, val n: Int, val to: String, val why: String = "", val print: String = "", val approval: Approval? = null, /** It was in the day's spot check (§5.8): what the rate counts. */ val sampled: Boolean = false) : RemoteMessage

    /**
     * Up to [SWARM_BATCH] decisions of one filter reversed at once (§5.7): signed over [print], the SHA-256 of their prints
     * joined in order, on a card listing every title.
     */
    @Serializable
    @SerialName("swarm-reverse-batch")
    data class SwarmReverseBatch(val campaign: String, val ns: List<Int>, val to: String, val why: String = "", val print: String = "", val approval: Approval? = null, /** The ones of [ns] in the day's spot check. */ val sampled: List<Int> = emptyList()) : RemoteMessage

    /**
     * A steer mark on the guide (§10.3): [target] a block, an item, a matchup or a chapter; [mark] one of [STEER_MARKS]; a
     * WRONG with [words] is the person's correction. Always signed: it will count as what the person said.
     */
    @Serializable
    @SerialName("swarm-steer")
    data class SwarmSteer(val campaign: String, val deck: String, val target: String, val mark: String, val words: String = "", val print: String = "", val approval: Approval? = null) : RemoteMessage

    /** A failover order saved on the desk, chosen by its [order] name (§9): it carries no connection and no key. Signed. */
    @Serializable
    @SerialName("swarm-route")
    data class SwarmRoute(val campaign: String, val order: String, val print: String = "", val approval: Approval? = null) : RemoteMessage

    /** A calibration class paused or resumed (§5.8). Signed. */
    @Serializable
    @SerialName("swarm-class")
    data class SwarmClass(val campaign: String, val cls: String, val op: String, val print: String = "", val approval: Approval? = null) : RemoteMessage

    /** A campaign saved on the desk started, paused or stopped by name (§6, §10.4): never one carried here. Signed. */
    @Serializable
    @SerialName("swarm-start")
    data class SwarmStart(val campaign: String, val op: String = "start", val print: String = "", val approval: Approval? = null) : RemoteMessage
}

object RemoteMessages {
    const val YES = "yes"
    const val NO = "no"
    const val ASSUME = "assume"
    val REPLIES = setOf(YES, NO, ASSUME)
    val SCHEDULE_OPS = setOf("pause", "resume", "confirm")

    /** A tap's words on the phone's prompt. */
    val FEEDBACK_WORDS: Map<String, String> = mapOf(FeedbackTaps.GOOD to "good", FeedbackTaps.NOT_GOOD to "not good", FeedbackTaps.NOT_NOW to "not now")

    /** Heavy Swarm's words (Phase X). */
    /** Reverse to keep or undo; "agree" marks a decision looked at and agreed with (§5.8), which counts for calibration. */
    val SWARM_TO = setOf("keep", "undo", "agree")
    val STEER_MARKS = setOf("PRIORITY", "DEEPER", "QUESTION", "WRONG", "ENOUGH")
    val CLASS_OPS = setOf("pause", "resume")
    val CAMPAIGN_OPS = setOf("start", "pause", "stop")
    const val SWARM_BATCH = 20

    /** Said to an older desk's phone, and by an older desk, for a kind it does not read: in words, never silently dropped. */
    const val UNKNOWN_KIND = "a message of a kind this desk does not read: update Neue on the desk"

    /** Said on the phone when a message left it and no answer came: the desk may still have done it. */
    const val NOT_KNOWN = "Not known: this was sent, and the desk did not say what came of it. Look at your desk before you send it again."

    /** Why [text] did not decode, in words: a kind this build does not know is said as one. */
    fun unreadable(text: String): String =
        if (text.length <= MOST && Regex("\"type\"\\s*:\\s*\"[a-z-]+\"").containsMatchIn(text)) UNKNOWN_KIND else "not a message the desk reads"


    /** The most a message may be, in characters: a brief is short; anything longer is refused unread. */
    const val MOST = 8_000

    /**
     * What a Start that reads nothing from outside adds to the id it signs (#78): after the deck's hash, which is fixed in
     * shape, so it is never read as part of another id.
     */
    const val INSIDE_ONLY = "/inside"

    private val JSON = Json { ignoreUnknownKeys = true; classDiscriminator = "type" }

    fun encode(m: RemoteMessage): String = JSON.encodeToString(RemoteMessage.serializer(), m)

    /** A message from the wire, or null: too long, unreadable, or a kind this build does not know. */
    fun decode(text: String): RemoteMessage? = if (text.length > MOST) null else runCatching { JSON.decodeFromString(RemoteMessage.serializer(), text) }.getOrNull()

    /**
     * What the phone's prompt says before a grant is signed (the review of c043089f): the message's own words — for a
     * question, [asked] is the question as the tray shows it ("Allow Ai to write to Labrynth?"). Null for one that grants
     * nothing.
     */
    fun words(m: RemoteMessage, name: String = "Ai", asked: String = ""): String? = when (m) {
        is RemoteMessage.Answer -> if (m.reply == YES) asked.ifBlank { "Say yes to $name's question" }.trim().take(200).let { if (it.endsWith("?")) it else "$it?" } else null
        is RemoteMessage.Stop -> null
        is RemoteMessage.Start -> "Start a swarm under '${m.profile}' for ${m.minutes} minutes" +
            (if (m.deckName.isBlank()) "" else " on ${m.deckName.trim().take(80)}") +
            (if (m.insideOnly) ", reading nothing from outside the app" else "") + ": ${m.brief.trim()}?"
        // What the change is goes on the prompt (2026-12): the person signs the change they read, one at a time.
        is RemoteMessage.Review -> (if (m.keep) "Keep this change of $name's" else "Undo this change of $name's") +
            asked.trim().take(160).let { if (it.isBlank()) "?" else ": $it?" }
        is RemoteMessage.Feedback -> "Mark this change of $name's " + (FEEDBACK_WORDS[m.kind] ?: "?") +
            asked.trim().take(160).let { if (it.isBlank()) "?" else ": $it?" }
        is RemoteMessage.Schedule -> when (m.op) {
            "pause" -> "Pause this schedule?"
            "resume" -> "Resume this schedule?"
            // The whole card is the prompt (the red team on 680dbe9c): what it does, how often, under what, within what.
            else -> "Confirm this schedule to run on the desk?" + asked.trim().let { if (it.isBlank()) "" else "\n$it" }
        }
        // Heavy Swarm: what is decided is on the prompt, as the phone showed it.
        is RemoteMessage.SwarmReverse -> (when (m.to) { "keep" -> "Keep this"; "agree" -> "Agree with the advisor on this"; else -> "Undo this" }) + asked.trim().take(200).let { if (it.isBlank()) "?" else ": $it?" }
        is RemoteMessage.SwarmReverseBatch -> (if (m.to == "keep") "Keep these ${m.ns.size}" else "Undo these ${m.ns.size}") + asked.trim().take(1_600).let { if (it.isBlank()) "?" else ":\n$it" }
        is RemoteMessage.SwarmSteer -> "Mark ${m.target.take(80)} ${m.mark.lowercase()}" + (if (m.words.isBlank()) "?" else ": ${m.words.trim().take(300)}?")
        is RemoteMessage.SwarmRoute -> "Use the order '${m.order.take(60)}' for this campaign?"
        is RemoteMessage.SwarmClass -> "${m.op.replaceFirstChar { it.uppercase() }} the advisor's ${m.cls.take(60)}?"
        is RemoteMessage.SwarmStart -> "${m.op.replaceFirstChar { it.uppercase() }} the campaign" + asked.trim().take(200).let { if (it.isBlank()) "?" else " $it?" }
    }

    /**
     * A change as the phone is shown it, in short (2026-12, the review of slice 10): who made it, with what tool on what,
     * what it changed and its words. The desk works it out again from the live change before it keeps or undoes one.
     */
    fun print(c: RemoteFeed.Change): String = Sha256.hex(listOf(c.conversation, c.n, c.who, c.on, c.summary, c.words, c.outside.toString()).joinToString("\n"))

    /** A question as the phone is shown it, in short (the review of slice 11): the desk works it out again before a yes grants. */
    fun print(q: RemoteFeed.Question): String = Sha256.hex(listOf(q.conversation, q.id, q.who, q.title, q.detail).joinToString("\n"))

    /**
     * Why a Start is refused at a desk whose open deck is [open] (its id, "" for none): the phone signed another deck (the red
     * team on 680dbe9c). Null when it is the deck the phone showed.
     */
    fun deckRefusal(m: RemoteMessage.Start, open: String): String? =
        if (m.deck != open) "The deck open on your desk changed since your phone showed it: open your desk again." else null

    /**
     * Why a yes to [live] (the question as the desk holds it now, its print worked out afresh) is refused: [m] was signed over
     * another question's print — a planted feed, a stale screen. Null when it is the question the phone showed, or [m] is
     * not a yes (the review of slice 11).
     */
    fun notAsShown(m: RemoteMessage.Answer, live: RemoteFeed.Question): String? =
        if (m.reply == YES && print(live.copy(print = "")) != m.print) "That question is not the one your phone showed: open your desk again." else null

    /** What a message's approval signs: its kind and the id it is about. Null for one that needs none. */
    fun approves(m: RemoteMessage): Pair<String, String>? = when (m) {
        // The question as the phone showed it is signed with its id (the review of slice 11).
        is RemoteMessage.Answer -> if (m.reply == YES) "answer" to "${m.conversation}/${m.question}/${m.print}" else null
        is RemoteMessage.Stop -> null
        // What the prompt shows is what is signed (the review of 4759b373): the brief too, by its hash.
        is RemoteMessage.Start -> "start" to "${m.profile}/${m.minutes}/${Sha256.hex(m.brief)}/${Sha256.hex(m.deck)}" + if (m.insideOnly) INSIDE_ONLY else ""
        // The change as the phone showed it is signed with its number (the review of slice 10).
        is RemoteMessage.Review -> "review" to "${m.conversation}/${m.change}/${if (m.keep) "keep" else "undo"}/${m.print}"
        is RemoteMessage.Feedback -> "feedback" to "${m.conversation}/${m.change}/${m.kind}/${m.print}"
        is RemoteMessage.Schedule -> "schedule" to "${m.id}/${m.op}/${m.print}"
        // Heavy Swarm: every one is signed, over what its card showed.
        is RemoteMessage.SwarmReverse -> "swarm-reverse" to "${m.campaign}/${m.n}/${m.to}/${m.print}/${Sha256.hex(m.why)}" + (if (m.sampled) "/sampled" else "")
        is RemoteMessage.SwarmReverseBatch -> "swarm-reverse-batch" to "${m.campaign}/${m.ns.joinToString(",")}/${m.to}/${m.print}/${Sha256.hex(m.why)}" + (if (m.sampled.isNotEmpty()) "/sampled:" + m.sampled.joinToString(",") else "")
        is RemoteMessage.SwarmSteer -> "swarm-steer" to "${m.campaign}/${Sha256.hex(m.deck)}/${Sha256.hex(m.target)}/${m.mark}/${Sha256.hex(m.words)}/${m.print}"
        is RemoteMessage.SwarmRoute -> "swarm-route" to "${m.campaign}/${Sha256.hex(m.order)}/${m.print}"
        is RemoteMessage.SwarmClass -> "swarm-class" to "${m.campaign}/${Sha256.hex(m.cls)}/${m.op}/${m.print}"
        is RemoteMessage.SwarmStart -> "swarm-start" to "${m.campaign}/${m.op}/${m.print}"
    }

    /**
     * Why [m]'s signed id could be read two ways; null when it cannot (the review of 7e31419e). Its parts are joined by '/',
     * so a part that may hold one — an id, a step, a fingerprint — is refused, on the phone before it signs and on the
     * desk before it checks. A profile's name may hold one: the minutes and the brief's hash after it are fixed in shape.
     */
    fun ambiguity(m: RemoteMessage): String? {
        val parts = when (m) {
            is RemoteMessage.Answer -> listOf(m.conversation, m.question, m.print)
            is RemoteMessage.Review -> listOf(m.conversation, m.change, m.print)
            is RemoteMessage.Schedule -> listOf(m.id, m.op, m.print)
            is RemoteMessage.Feedback -> listOf(m.conversation, m.change, m.kind, m.print)
            is RemoteMessage.Start, is RemoteMessage.Stop -> emptyList()
            is RemoteMessage.SwarmReverse -> listOf(m.campaign, m.to, m.print)
            is RemoteMessage.SwarmReverseBatch -> listOf(m.campaign, m.to, m.print)
            is RemoteMessage.SwarmSteer -> listOf(m.campaign, m.mark, m.print)
            is RemoteMessage.SwarmRoute -> listOf(m.campaign, m.print)
            is RemoteMessage.SwarmClass -> listOf(m.campaign, m.op, m.print)
            is RemoteMessage.SwarmStart -> listOf(m.campaign, m.op, m.print)
        }
        return if (parts.any { '/' in it }) "an id in a signed message holds a '/'" else null
    }

    /**
     * Why the desk refuses [m] on [device]'s connection (`Nonces.connection`: whose nonces it spends; its approval key
     * [publicKey]) at [now]; null to apply it under the
     * supervisor's own rules. [profiles] are the names of the profiles saved on the desk.
     */
    fun refusal(m: RemoteMessage, device: String, publicKey: ByteArray, profiles: Set<String>, nonces: Nonces, now: Long, check: SignatureCheck): String? {
        shape(m, profiles)?.let { return it }
        val (kind, id) = approves(m) ?: return null
        val a = when (m) {
            is RemoteMessage.Answer -> m.approval
            is RemoteMessage.Start -> m.approval
            is RemoteMessage.Review -> m.approval
            is RemoteMessage.Schedule -> m.approval
            is RemoteMessage.Feedback -> m.approval
            is RemoteMessage.Stop -> null
            is RemoteMessage.SwarmReverse -> m.approval
            is RemoteMessage.SwarmReverseBatch -> m.approval
            is RemoteMessage.SwarmSteer -> m.approval
            is RemoteMessage.SwarmRoute -> m.approval
            is RemoteMessage.SwarmClass -> m.approval
            is RemoteMessage.SwarmStart -> m.approval
        }
        return RemoteApproval.refusal(a, kind, id, device, publicKey, nonces, now, check)
    }

    /**
     * Why [m] is refused by its shape alone, whatever carried it ([profiles]: the desk's saved profiles); null when its shape
     * is one the desk applies. The door's [refusal] and the synced letters' ([RemoteMail]) both start here (2026-12).
     */
    fun shape(m: RemoteMessage, profiles: Set<String>): String? {
        val shape = when (m) {
            is RemoteMessage.Answer -> when {
                m.reply !in REPLIES -> "an answer is yes, no or assume"
                m.reply == YES && m.print.isBlank() -> "a yes is signed as the phone showed the question: update Neue on the phone"
                else -> null
            }
            is RemoteMessage.Stop -> null
            is RemoteMessage.Start -> when {
                m.profile !in profiles -> "no profile called '${m.profile}' is saved on the desk: a profile is chosen there, never sent"
                m.brief.isBlank() -> "a swarm needs a brief"
                m.minutes !in 1..CrewForm.MAX_MINUTES -> "a swarm from the phone runs for 1 to ${CrewForm.MAX_MINUTES} minutes"
                else -> null
            }
            // A change is named by its number in its crew's review: anything else is refused before it is read.
            is RemoteMessage.Review -> when {
                m.change.toIntOrNull()?.takeIf { it > 0 } == null -> "a change is named by its number"
                // Review is new with its print: nothing older sends one without, so none is read.
                m.print.isBlank() -> "a change is signed as the phone showed it: update Neue on the phone"
                else -> null
            }
            is RemoteMessage.Schedule -> if (m.op !in SCHEDULE_OPS) "a schedule is paused, resumed or confirmed from the phone" else null
            is RemoteMessage.Feedback -> when {
                m.kind !in FeedbackTaps.KINDS -> "feedback is good, not good or not now"
                m.change.toIntOrNull()?.takeIf { it > 0 } == null -> "a change is named by its number"
                m.print.isBlank() -> "feedback is signed as the phone showed the change"
                else -> null
            }
            is RemoteMessage.SwarmReverse -> when {
                m.to !in SWARM_TO -> "a decision is kept, undone or agreed with"
                m.n <= 0 -> "a decision is named by its number"
                m.print.isBlank() -> "a decision is signed as the phone showed it"
                m.why.length > 600 -> "say why in 600 characters or fewer"
                else -> null
            }
            is RemoteMessage.SwarmReverseBatch -> when {
                m.to !in setOf("keep", "undo") -> "decisions are reversed to keep or undo"
                m.ns.isEmpty() || m.ns.size > SWARM_BATCH -> "a batch is 1 to $SWARM_BATCH decisions"
                m.ns.any { it <= 0 } || m.ns.toSet().size != m.ns.size -> "each decision of a batch once, by its number"
                m.print.isBlank() -> "a batch is signed as the phone showed it"
                m.why.length > 600 -> "say why in 600 characters or fewer"
                else -> null
            }
            is RemoteMessage.SwarmSteer -> when {
                m.mark !in STEER_MARKS -> "a mark is priority, deeper, question, wrong or enough"
                m.target.isBlank() || m.target.length > 200 -> "a mark names what it is on"
                m.words.length > 2_000 -> "a mark's words are at most 2,000 characters"
                m.print.isBlank() -> "a mark is signed as the phone showed it"
                else -> null
            }
            is RemoteMessage.SwarmRoute -> if (m.order.isBlank() || m.order.length > 60) "an order is named as it is saved on the desk" else if (m.print.isBlank()) "an order is signed as the phone showed it" else null
            is RemoteMessage.SwarmClass -> if (m.op !in CLASS_OPS) "a class is paused or resumed" else if (m.print.isBlank()) "a class is signed as the phone showed it" else null
            is RemoteMessage.SwarmStart -> if (m.op !in CAMPAIGN_OPS) "a campaign is started, paused or stopped from the phone" else if (m.print.isBlank()) "a campaign is signed as the phone showed it" else null
        }
        return shape ?: ambiguity(m)
    }
}

package com.kaiharimoto.mastertool.core.ai.remote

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
    @Serializable
    @SerialName("schedule")
    data class Schedule(val id: String, val op: String, val print: String = "", val approval: Approval? = null) : RemoteMessage
}

object RemoteMessages {
    const val YES = "yes"
    const val NO = "no"
    const val ASSUME = "assume"
    val REPLIES = setOf(YES, NO, ASSUME)
    val SCHEDULE_OPS = setOf("pause", "resume", "confirm")

    /** The most a message may be, in characters: a brief is short; anything longer is refused unread. */
    const val MOST = 8_000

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
        is RemoteMessage.Start -> "Start a crew under '${m.profile}' for ${m.minutes} minutes" +
            (if (m.deckName.isBlank()) "" else " on ${m.deckName.trim().take(80)}") + ": ${m.brief.trim()}?"
        // What the change is goes on the prompt (2026-12): the person signs the change they read, one at a time.
        is RemoteMessage.Review -> (if (m.keep) "Keep this change of $name's" else "Undo this change of $name's") +
            asked.trim().take(160).let { if (it.isBlank()) "?" else ": $it?" }
        is RemoteMessage.Schedule -> when (m.op) {
            "pause" -> "Pause this schedule?"
            "resume" -> "Resume this schedule?"
            // The whole card is the prompt (the red team on 680dbe9c): what it does, how often, under what, within what.
            else -> "Confirm this schedule to run on the desk?" + asked.trim().let { if (it.isBlank()) "" else "\n$it" }
        }
    }

    /**
     * A change as the phone is shown it, in short (2026-12, the review of slice 10): who made it, with what tool on what,
     * what it changed and its words. The desk works it out again from the live change before it keeps or undoes one.
     */
    fun print(c: RemoteFeed.Change): String = Sha256.hex(listOf(c.conversation, c.n, c.who, c.on, c.summary, c.words, c.outside.toString()).joinToString("\n")).take(16)

    /** A question as the phone is shown it, in short (the review of slice 11): the desk works it out again before a yes grants. */
    fun print(q: RemoteFeed.Question): String = Sha256.hex(listOf(q.conversation, q.id, q.who, q.title, q.detail).joinToString("\n")).take(16)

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
        is RemoteMessage.Start -> "start" to "${m.profile}/${m.minutes}/${Sha256.hex(m.brief)}/${Sha256.hex(m.deck)}"
        // The change as the phone showed it is signed with its number (the review of slice 10).
        is RemoteMessage.Review -> "review" to "${m.conversation}/${m.change}/${if (m.keep) "keep" else "undo"}/${m.print}"
        is RemoteMessage.Schedule -> "schedule" to "${m.id}/${m.op}/${m.print}"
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
            is RemoteMessage.Start, is RemoteMessage.Stop -> emptyList()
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
            is RemoteMessage.Stop -> null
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
                m.brief.isBlank() -> "a crew needs a brief"
                m.minutes !in 1..CrewForm.MAX_MINUTES -> "a crew from the phone runs for 1 to ${CrewForm.MAX_MINUTES} minutes"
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
        }
        return shape ?: ambiguity(m)
    }
}

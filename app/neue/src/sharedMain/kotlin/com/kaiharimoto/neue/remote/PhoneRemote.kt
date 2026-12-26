package com.kaiharimoto.neue.remote

import java.util.Base64
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMail
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.mastertool.core.ai.remote.RemoteNotices
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.ai.remote.ApprovalKeyPlan
import com.kaiharimoto.mastertool.core.ai.remote.RemoteFeed
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.mastertool.core.ai.remote.RemotePairing
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.isActive
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * The phone's side of the remote (O.3e; `O.md` §10.2): the desk it paired with, kept on this phone (`ai/remote/desk.json`,
 * device-only — an address, a port and the desk's fingerprint, never the pairing secret), the line while the remote is open,
 * and the desk's feed as it comes. Every grant goes through [keys]' prompt with the message's own words
 * ([RemoteMessages.words]) and is signed only on the owner's yes; a Stop, a no or an assume grant nothing and are sent
 * unsigned. Compose state, so the screen reads it as it changes.
 *
 * [read]/[write] are the phone's own files (`AiFiles`).
 */
class PhoneRemote(
    private val keys: RemoteKeys,
    private val read: (String) -> String?,
    private val write: (String, String?) -> Unit,
    private val name: () -> String = { "Ai" },
    /** A notification of the desk's (2026-12): the platform's own, or a test's. */
    private val notify: (RemoteNotices.Notice) -> Unit = { n -> Platform.notice(n.key, n.title, n.line) },
    /** A file's size before it is read (the re-check of f3caf14a), null when there is none. */
    private val size: (String) -> Long? = { null },
    /** How long each of the desk's answers is waited for. */
    private val patience: Long = PhoneLink.TIMEOUT_MS.toLong(),
) {
    /** A desk this phone paired with. */
    @Serializable
    data class Desk(
        val address: String,
        val port: Int,
        val fingerprint: String,
        val pairedAt: Long = 0,
        /** The desk through kai's door, as its feed last named it (2026-12); "" while it allows the home network only. */
        val door: String = "",
    )

    var desk by mutableStateOf(readDesk())
        private set

    /** The desk's latest feed; null until it first says. */
    var feed by mutableStateOf<RemoteFeed?>(null)
        private set

    /** Connected now. */
    var connected by mutableStateOf(false)
        private set

    /** What went wrong last, in words; or what the desk said it did. */
    var note by mutableStateOf<String?>(null)

    /** A message is on its way (the prompt, the desk's answer). */
    var busy by mutableStateOf(false)
        private set

    @Volatile private var link: PhoneLink? = null

    /**
     * The remote is on screen (2026-12): its feed is read there, so nothing is notified. Closed while the desk has a run going
     * or a question waiting, the line stays open — held by the foreground service — and each new question or finished run is
     * a notification ([RemoteNotices]); once nothing is going, the line closes.
     */
    var watching by mutableStateOf(false)

    /** A feed from the desk: notices while not watched, and the line kept only while something goes. */
    private fun heard(f: RemoteFeed) {
        val before = feed
        feed = f
        // The desk's door kept as it names it, or let go when it allows the home network only.
        desk?.takeIf { it.door != f.door }?.let { d -> d.copy(door = f.door).also { desk = it; write(PATH, JSON.encodeToString(Desk.serializer(), it)) } }
        if (following) RemoteNotices.between(before, f).forEach(notify)
        follow()
    }

    /** The line was kept open by a remote closed while the desk had something going: the notifications' line. */
    @Volatile private var following = false

    /** Held while the line is taken or let go of, and while the phone is asked to stay awake: the line's thread and the page's both do. */
    private val turn = Any()

    /** Counts the lines let go of: one that was still opening then is not taken. */
    private var lines = 0L
    private val awake = Any()

    /** Holds the phone awake while a closed remote follows a run; lets the line go once nothing goes. */
    private fun follow() {
        if (following && !stay()) letGo(null, followed = true)
    }

    /** Decided and asked for one at a time, so what is asked last is what is so, whichever thread came first. Whether it is held. */
    private fun stay(): Boolean = synchronized(awake) {
        val going = following && connected && RemoteNotices.going(feed)
        Platform.keepAwake(KEEP, going, "Following your desk", "A run is going on your computer: you are told when it asks or finishes.")
        going
    }

    /** The remote is open again: it is watched there, so nothing is notified and the service lets go. */
    fun watched() {
        synchronized(turn) { following = false }
        stay()
    }

    /** The remote closed: the line stays, followed, only while the desk has something going. */
    fun closed() {
        watching = false
        following = true
        follow()
    }

    private fun readDesk(): Desk? = read(PATH)?.let { runCatching { JSON.decodeFromString(Desk.serializer(), it) }.getOrNull() }

    /** This phone's lock allows a remote at all; the words why not otherwise. */
    fun refusal(): String? = runCatching { keys.refusal() }.getOrElse { ApprovalKeyPlan.UNREADABLE }

    /**
     * Pairs with the desk whose QR read [text]: new keys, the proof over this phone's own certificate, and the desk kept.
     * Null when paired, else why not.
     */
    suspend fun pair(text: String, phoneName: String, now: Long): String? = withContext(Dispatchers.IO) {
        val code = RemotePairing.read(text) ?: return@withContext "That is not a code from Neue's Remote on a computer."
        keys.make()?.let { return@withContext it }
        val fp = keys.certFingerprint() ?: return@withContext "This phone could not make its keys."
        val public = keys.approvalPublic() ?: return@withContext "This phone could not make its keys."
        val said = runCatching { PhoneLink.pair(code, keys.tls(code.deskFingerprint), phoneName, fp, public) }.getOrElse { unreachable(it) }
        if (said != null) {
            keys.forget()
            return@withContext said
        }
        val d = Desk(code.address, code.port, code.deskFingerprint, now)
        write(PATH, JSON.encodeToString(Desk.serializer(), d))
        desk = d
        null
    }

    /** Opens the line to the paired desk; the feed follows as it comes. */
    suspend fun connect(): String? = withContext(Dispatchers.IO) {
        val d = desk ?: return@withContext "This phone is not paired with a desk."
        val mine = letGo(null)
        // One at a time: the desk lets go of the oldest of more than two that have not shown who they are (B472).
        opening.withLock { open(d, mine) }
    }

    /** Held while a line is opened. */
    private val opening = Mutex()

    private fun open(d: Desk, mine: Long): String? {
        if (synchronized(turn) { lines != mine }) return null
        val home = runCatching { PhoneLink.open(d.address, d.port, keys.tls(d.fingerprint)) { f -> heard(f) } }
        // Not on the home network: through kai's door, when the desk allows it — the same pins, the same rules.
        val got = if (home.isSuccess || d.door.isBlank()) home else runCatching { PhoneLink.openThroughDoor(d.door, keys.tls(d.fingerprint)) { f -> heard(f) } }
        got.onSuccess { l ->
            l.patience = patience
            val taken = synchronized(turn) {
                (lines == mine).also { if (it) { link = l; connected = true; note = null } }
            }
            // Let go of while it opened: it is closed, not come back to.
            if (taken) l.whenOver { ended(l) } else l.close()
        }
        val why = got.exceptionOrNull()?.let { unreachable(home.exceptionOrNull() ?: it) } ?: return null
        // How one ended that another has taken the place of is nobody's news.
        return why.takeIf { synchronized(turn) { (lines == mine).also { if (it) note = why } } }
    }

    /** [l] ended by itself: nothing is followed on it any more, and the service that said so lets go (B538). */
    private fun ended(l: PhoneLink) {
        letGo(l)
    }

    fun disconnect() {
        letGo(null)
    }

    /** The line let go of; [ended] is one that ended by itself, and never takes a newer one with it; [followed], only while nobody watches. What [lines] says then. */
    private fun letGo(ended: PhoneLink?, followed: Boolean = false): Long {
        var now = 0L
        val l = synchronized(turn) {
            if (ended != null && link !== ended || followed && !following) return lines
            now = ++lines
            // Let go of before it is closed: a line closed here did not end by itself.
            link.also {
                link = null
                connected = false
                following = false
                if (ended != null) note = ENDED
            }
        }
        l?.close()
        stay()
        return now
    }

    /**
     * Sends [m]: when it grants something, the owner's prompt shows [RemoteMessages.words] (a question's own [asked] words)
     * and the approval key signs only on their yes. The desk's reply goes to [note]; true when it did it.
     */
    suspend fun send(m: RemoteMessage, now: Long, asked: String = ""): Boolean {
        val l = link ?: run { note = "Not connected to the desk."; return false }
        busy = true
        return try {
            val words = RemoteMessages.words(m, name(), asked)
            val reply = l.send(m, now) { data ->
                keys.sign(words ?: error("nothing to approve"), data).getOrElse { throw Declined(it.message ?: "Not approved.") }
            }
            note = reply.refused?.let { "The desk refused: $it" } ?: reply.ok
            reply.refused == null
        } catch (e: Declined) {
            note = e.message
            false
        } catch (e: Exception) {
            // Withdrawn (the person left, the screen closed), and not the desk's own time run out, which is a cancellation too.
            val withdrawn = e is CancellationException && !currentCoroutineContext().isActive
            if (l.unanswered || !withdrawn) disconnect()
            note = when {
                l.unanswered -> RemoteMessages.NOT_KNOWN
                // Nothing was signed or sent, and the line stays: its nonce was never spent.
                withdrawn -> "Not approved."
                else -> unreachable(e)
            }
            if (withdrawn) throw e
            false
        } finally {
            busy = false
        }
    }

    /**
     * The desk's feed as the last sync brought it (2026-12, [RemoteMail]): what a phone with no line to the desk is shown.
     * Null when the desk never wrote one.
     */
    fun syncedFeed(): RemoteFeed? = synced().feed

    /** The synced feed, or why there is none to show: a feed not sealed by this phone's desk is never shown (the review of slice 11). */
    data class Synced(val feed: RemoteFeed?, val problem: String? = null)

    fun synced(): Synced {
        val d = desk ?: return Synced(null)
        // Its size before it is read or opened (the re-check of f3caf14a); called off the frame thread.
        if ((size(RemoteMail.FEED) ?: 0L) > SYNCED_MOST) return Synced(null, NOT_SEALED)
        val text = read(RemoteMail.FEED) ?: return Synced(null)
        val payload = MailSeal.open(text, RemoteMail.FEED, d.fingerprint) ?: return Synced(null, NOT_SEALED)
        return Synced(RemoteFeed.decode(payload))
    }

    /** What the desk did with this phone's letters, the latest last: only a file the desk sealed is believed. */
    fun syncedReplies(): List<RemoteMail.Reply> {
        val d = desk ?: return emptyList()
        val fp = keys.certFingerprint() ?: return emptyList()
        val path = RemoteMail.replies(fp)
        if ((size(path) ?: 0L) > SYNCED_MOST) return emptyList()
        return RemoteMail.readReplies(MailSeal.open(read(path), path, d.fingerprint))
    }

    /**
     * Sends [m] as a letter through sync (2026-12): signed by the approval key on the owner's unlock — a Stop too, since a
     * synced file has no line to vouch for it — numbered after this phone's last, and left in Ai's synced folder for the
     * desk's next sync. Letters the desk has answered are cleared. True when it was written.
     */
    suspend fun sendBySync(m: RemoteMessage, now: Long, asked: String = ""): Boolean {
        val fp = keys.certFingerprint() ?: run { note = "This phone is not paired with a desk."; return false }
        busy = true
        return try {
            val seq = (read(RemoteMail.SEQ)?.trim()?.toLongOrNull() ?: 0L) + 1
            val text = RemoteMessages.encode(m)
            val words = RemoteMessages.words(m, name(), asked) ?: "Send this to your desk through sync?"
            val sig = keys.sign(words, RemoteMail.signed(fp, seq, now, text)).getOrElse { note = it.message ?: "Not approved."; return false }
            write(RemoteMail.SEQ, seq.toString())
            write(RemoteMail.path(fp, seq), RemoteMail.write(RemoteMail.Letter(phone = fp, seq = seq, at = now, message = text, signature = Base64.getEncoder().encodeToString(sig))))
            // What the desk answered is done with: its letters go.
            syncedReplies().forEach { r -> if (r.seq < seq) write(RemoteMail.path(fp, r.seq), null) }
            note = "Sent through sync: your desk takes it at its next sync."
            true
        } finally {
            busy = false
        }
    }

    /** Unpaired on this phone: the keys and the desk forgotten (the desk forgets it from its own Settings). */
    fun unpair() {
        disconnect()
        keys.forget()
        write(PATH, null)
        desk = null
        feed = null
    }

    private class Declined(message: String) : Exception(message)

    private fun unreachable(e: Throwable): String =
        "The desk did not answer (${e.message ?: e::class.simpleName}). Is its door open in Settings › Assistant › Runs & usage › Remote, and is this phone on the same network?"

    companion object {
        /** The most a synced file may hold before it is read: a sealed feed at its largest, with room. */
        const val SYNCED_MOST = 4L * RemoteFeed.BYTES_MOST

        /** Said in place of a synced feed the desk did not seal. */
        const val NOT_SEALED = "This feed isn't signed by your desk, so nothing in it is shown. Open the desk's Remote on your computer and sync again."

        /** The foreground service's key while a closed remote follows a run. */
        private const val KEEP = "remote"
        private const val ENDED = "The line to your desk ended. Try again to reach it."

        const val PATH = "remote/desk.json"
        private val JSON = Json { ignoreUnknownKeys = true }
    }
}

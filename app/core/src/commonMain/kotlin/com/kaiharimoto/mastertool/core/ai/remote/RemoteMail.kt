package com.kaiharimoto.mastertool.core.ai.remote

import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.Json
import kotlin.io.encoding.Base64
import kotlin.io.encoding.ExperimentalEncodingApi

/**
 * The remote through sync (`O.md` §10.1's third way, 2026-12): with no line to the desk, a paired phone writes its message as
 * a **letter** into Ai's synced folder; the desk reads it at its next sync and applies it under the same rules as the door's,
 * and writes back its feed and what it did. Slower (minutes), and it needs no open port.
 *
 * - **Every letter is signed** by the phone's approval key, which signs only after its owner unlocks the phone, over the
 *   letter's phone, number, time and message ([signed]) — a Stop too, since a synced file has no line to vouch for it.
 * - **A number per phone, only rising** ([Letter.seq]): the desk keeps the last it applied from each phone (device-only), so a
 *   letter seen again — copied, restored, replayed — is refused; and only a letter whose signature checks moves it, so a
 *   forged one with a huge number cannot block the real ones.
 * - **A letter goes stale** after [MAX_AGE_MS], and one dated ahead of the desk by more than [RemoteApproval.SKEW_MS] is refused.
 * - **Its shape is the door's** ([RemoteMessages.shape]): a Start names a profile saved on the desk, and so on. The remote
 *   widens nothing: the desk applies it by its own means, as a press at the desk.
 *
 * Paths are under Ai's folder (`ai/`), which syncs: each phone writes its own folder, the desk its own, never another's.
 */
object RemoteMail {
    /** Under `ai/`: a phone's letters, by its folder ([folder]). */
    fun path(phone: String, seq: Long) = "mail/${folder(phone)}/$seq.json"

    /** Under `ai/`: the desk's feed for its phones, written at each sync. */
    const val FEED = "mail/desk/feed.json"

    /**
     * How old the hour in a feed that stands may be while a campaign runs: a phone believes one that runs for half an hour from it
     * (`SWARM_FEED_FRESH_MS`), and leaves its deck's guide alone meanwhile. No phone reads the hour otherwise.
     */
    const val HOUR_MS = 15 * 60_000L

    /**
     * Whether the feed that [stands] sealed in sync says what [next] does, its hour aside, so that nothing is to be written at [now]
     * (B1190): sealed anew at every sync, though nothing in it changed, it was something to send each time, and two open devices woke
     * each other without end.
     */
    fun feedStands(stands: String?, next: String, now: Long): Boolean {
        val feed = RemoteFeed.decode(next) ?: return false
        val at = stands?.let(RemoteFeed::decode)?.let { it.swarm?.at ?: 0L } ?: return false
        if (RemoteFeed.encode(feed.copy(swarm = feed.swarm?.copy(at = at))) != stands) return false
        return feed.swarm?.campaigns.orEmpty().none { it.state == Campaign.RUNNING } || now - at in 0 until HOUR_MS
    }

    /**
     * [feedStands] with how far the work has come aside: what a crew's tasks say as they go, and a campaign's lanes and spend. A crew that
     * works all night with no phone looking is no news every twenty seconds; its end, a question or a change that waits is.
     */
    fun feedRests(stands: String?, next: String, now: Long): Boolean = feedStands(stands?.let(::aside), aside(next), now)

    private fun aside(text: String): String {
        val feed = RemoteFeed.decode(text) ?: return text
        val crews = feed.crews.map { c -> c.copy(tasks = c.tasks.map { it.copy(progress = "") }) }
        val campaigns = feed.swarm?.campaigns.orEmpty().map { it.copy(running = 0, queued = 0, spend = "", providers = "") }
        return RemoteFeed.encode(feed.copy(crews = crews, swarm = feed.swarm?.copy(campaigns = campaigns)))
    }

    /** Under `ai/`: what the desk did with [phone]'s letters, the latest last. */
    fun replies(phone: String) = "mail/desk/replies-${folder(phone)}.json"

    /** Under `ai/remote/` (this desk's alone): the last letter number applied from each phone. */
    const val SEEN = "remote/mail-seen.json"

    /** Under `ai/remote/` (this phone's alone): the last number this phone gave a letter. */
    const val SEQ = "remote/mail-seq.txt"

    const val MAX_AGE_MS = 3 * 24 * 3_600_000L

    /** At most this many letters a phone, and replies kept a phone. */
    const val MOST = 30

    /**
     * What the desk writes to sync, sealed (the review of slice 11): [payload] — the feed, or a phone's replies — signed with
     * the desk's own TLS key, the one each phone pinned at pairing, and [cert] the desk's certificate so the phone checks it
     * against its pin. The signature covers the file's path too ([sealedBytes]), so a phone's replies moved to another's
     * file, or to the feed's, do not check. A phone shows nothing from a file that is not sealed by its desk.
     */
    @Serializable
    data class Sealed(val v: Int = 1, val payload: String, val cert: String, val sig: String)

    /** What a [Sealed] file's signature covers: its kind, where it lives and what it holds. */
    fun sealedBytes(path: String, payload: String): ByteArray = "neue-remote-mail/v1\n$path\n$payload".encodeToByteArray()

    fun writeSealed(s: Sealed): String = JSON.encodeToString(Sealed.serializer(), s)

    /** A sealed file, or null when [text] is not one (an older desk's plain file, or something else). */
    fun readSealed(text: String?): Sealed? = text?.let { runCatching { JSON.decodeFromString(Sealed.serializer(), it) }.getOrNull() }
        ?.takeIf { it.payload.isNotEmpty() && it.cert.isNotBlank() && it.sig.isNotBlank() }

    /** A phone's folder: the first 16 hex of its certificate's fingerprint, lowercased — stable, and safe as a path. */
    fun folder(phone: String): String = phone.lowercase().filter { it in '0'..'9' || it in 'a'..'f' }.take(16).ifBlank { "unknown" }

    @Serializable
    data class Letter(
        val v: Int = 1,
        /** The phone's certificate fingerprint, as the desk pinned it at pairing. */
        val phone: String,
        val seq: Long,
        val at: Long,
        /** The message as [RemoteMessages.encode] writes it. */
        val message: String,
        /** The approval key's signature over [signed], base64. */
        val signature: String,
    )

    @Serializable
    data class Reply(val seq: Long, val at: Long, val done: Boolean, val said: String)

    private val JSON = Json { ignoreUnknownKeys = true }

    /** What the phone's approval key signs for a letter. */
    fun signed(phone: String, seq: Long, at: Long, message: String): ByteArray =
        "neue-remote-mail/1\n$phone\n$seq\n$at\n$message".encodeToByteArray()

    fun write(l: Letter): String = JSON.encodeToString(Letter.serializer(), l)

    /** The largest letter file read at all: its bytes are checked before it is read (the red team on 680dbe9c). */
    const val LETTER_BYTES = RemoteMessages.MOST * 2 * 4

    /**
     * Which of a phone folder's file [names] are read (the red team on 680dbe9c: a folder of a million files is never read
     * whole): `<seq>.json` only, numbered past [after] (the last applied from that phone), the lowest [MOST] — so the phone's
     * next letters come first, and files with made-up high numbers cannot crowd them out.
     */
    fun toRead(names: List<String>, after: Long): List<String> =
        // Only "<n>.json" as a phone writes it (the re-check of f3caf14a): "0N.json", "+N.json" and "00N.json" would each be
        // letter N again, thirty of them filling the window.
        names.mapNotNull { n -> n.removeSuffix(".json").takeIf { n.endsWith(".json") }?.toLongOrNull()?.takeIf { it > 0 && n == "$it.json" }?.let { it to n } }
            .filter { it.first > after }.sortedBy { it.first }.take(MOST).map { it.second }

    fun read(text: String?): Letter? = text?.takeIf { it.length <= RemoteMessages.MOST * 2 }?.let { runCatching { JSON.decodeFromString(Letter.serializer(), it) }.getOrNull() }

    fun writeReplies(r: List<Reply>): String = JSON.encodeToString(ListSerializer(Reply.serializer()), r.takeLast(MOST))

    fun readReplies(text: String?): List<Reply> = text?.let { runCatching { JSON.decodeFromString(ListSerializer(Reply.serializer()), it) }.getOrNull() }.orEmpty()

    private val SEEN_SER = MapSerializer(String.serializer(), Long.serializer())

    fun writeSeen(seen: Map<String, Long>): String = JSON.encodeToString(SEEN_SER, seen)

    fun readSeen(text: String?): Map<String, Long> = text?.let { runCatching { JSON.decodeFromString(SEEN_SER, it) }.getOrNull() }.orEmpty()

    /** One letter judged: its message when the desk applies it, else why not. */
    data class Judged(val letter: Letter, val message: RemoteMessage?, val refusal: String?)

    /**
     * [letters] from the synced folder judged against the [devices] paired with this desk and the numbers already [seen], at
     * [now]: each phone's in number order, applied only past the last seen and only with its own signature. Returns each
     * judgement and the numbers seen after them — moved only by a letter whose signature checked.
     */
    @OptIn(ExperimentalEncodingApi::class)
    fun judge(
        letters: List<Letter>,
        devices: List<RemoteDevice>,
        seen: Map<String, Long>,
        profiles: Set<String>,
        now: Long,
        check: SignatureCheck,
    ): Pair<List<Judged>, Map<String, Long>> {
        val next = seen.toMutableMap()
        val out = ArrayList<Judged>()
        letters.groupBy { it.phone }.forEach { (phone, mine) ->
            val device = devices.firstOrNull { it.fingerprint == phone }
            for (l in mine.sortedBy { it.seq }.take(MOST)) {
                fun no(why: String) { out += Judged(l, null, why) }
                if (device == null) { no("this phone is not paired with the desk"); continue }
                if (l.v != 1) { no("a letter of a kind this desk does not read"); continue }
                if (l.seq <= (next[phone] ?: 0L)) { no("already applied, or older than one that was"); continue }
                if (now - l.at > MAX_AGE_MS) { no("more than three days old"); continue }
                if (l.at - now > RemoteApproval.SKEW_MS) { no("dated ahead of the desk's clock"); continue }
                val m = RemoteMessages.decode(l.message)
                if (m == null) { no("its message cannot be read"); continue }
                val sig = runCatching { Base64.decode(l.signature) }.getOrNull()
                val key = runCatching { Base64.decode(device.approvalKey) }.getOrNull()
                if (sig == null || key == null || !check.verify(key, signed(phone, l.seq, l.at, l.message), sig)) {
                    no("its signature is not this phone's")
                    continue
                }
                // Signed by the phone: its number is spent whatever the message's fate, so it is never applied twice.
                next[phone] = l.seq
                RemoteMessages.shape(m, profiles)?.let { no(it); continue }
                out += Judged(l, m, null)
            }
        }
        return out to next
    }
}

package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.operator.PairedMeasures
import com.kaiharimoto.mastertool.core.operator.OperatorCall
import com.kaiharimoto.mastertool.core.operator.OperatorPrefs
import com.kaiharimoto.mastertool.core.operator.OperatorRefusal
import kotlinx.serialization.json.JsonObject
import com.kaiharimoto.mastertool.core.operator.OperatorInbox
import com.kaiharimoto.mastertool.core.operator.InboxMessage
import com.kaiharimoto.mastertool.core.operator.ShotBox
import com.kaiharimoto.mastertool.core.operator.SightNode
import java.io.File

/**
 * What the operator's server reads of the app (Phase K): the data folder, the token, its switches, the live state, a
 * picture of the window, and where each call is written down. [OperatorCenter] is the app's; a test gives its own.
 */
interface OperatorDesk {
    val data: File

    /** What the app has to say to Claude (REDTEAM S4a), or null where there is none (a test's desk). */
    val inbox: OperatorInbox? get() = null
    val version: String
    fun token(): String?
    fun prefs(): OperatorPrefs
    /** desk_status's live part: connections, the page, what runs in the app now. */
    suspend fun live(): String
    /** The conversations whose crews run in the app now: their logs are read as live, not as stopped. */
    fun liveCrews(): Set<String>
    /** NeuePreferences (Ai's inside) as JSON: no key is ever a setting. */
    suspend fun prefsJson(): String
    /** The window as it is drawn now, a JPEG at most 1280 wide, or null with why. */
    suspend fun screenshot(): Result<ByteArray>

    /**
     * The window, or the [crop] of it (in the window's pixels), at most 1280 wide, with the pixels sent kept for a comparison
     * (S7). A desk without the window's pixels answers with the picture alone.
     */
    suspend fun shot(crop: ShotBox?): Result<Shot> = screenshot().map { Shot(it, 0, 0, null) }

    /** The window's accessibility tree (S7, desk_tree), or why it cannot be read. */
    suspend fun tree(): Result<SightNode> = Result.failure(IllegalStateException("This desk has no window to read"))
    /** Every value the app keeps with its secrets: withheld from every result, whatever file it turned up in. */
    fun secrets(): Collection<String>
    /** Settings' Test: the nonce its knock carries, while one is out. */
    fun probeNonce(): String?
    /** A call made: written to `<data>/operator/log.jsonl` and shown in the bar. */
    fun called(call: OperatorCall)

    /** An operate tool (K.2a, `K.md` §3) answered on the app as kai; [who] is the door and address it came through. */
    suspend fun operate(name: String, input: JsonObject, who: String): Operated

    /** Knocks refused, a line an address a minute: `<data>/operator/refused.jsonl`, apart from the calls. */
    fun refused(rows: List<OperatorRefusal>)

    /**
     * [messages] were just given to a reader (desk_inbox, desk_wait): the first read of each of Ai's starts the target lock's
     * window, and each is a reason for the next operate call (REDTEAM S5, E5).
     */
    fun delivered(messages: List<InboxMessage>) {}

    /** Each deck's evidence for the paired measures (AUTONOMY §4.4): its exam sittings and the games played with it. */
    suspend fun measureDecks(): List<PairedMeasures.Deck> = emptyList()
}

/**
 * A picture of the window (S7): the JPEG sent; the window's size in its own pixels; the part sent ([part], the whole window
 * when no crop was asked); and the pixels sent, ARGB, [pixelsWidth] wide, for a later comparison (null where none are kept).
 */
class Shot(
    val jpeg: ByteArray,
    val windowWidth: Int,
    val windowHeight: Int,
    val part: ShotBox?,
    val pixels: IntArray? = null,
    val pixelsWidth: Int = 0,
    val pixelsHeight: Int = 0,
)

/**
 * The operator's token (Phase K's review): read once and kept in memory. A fresh one is made only when the keys file was
 * read whole and holds none — never on a failed read, which would write a store of one key over every other.
 */
object OperatorToken {
    fun resolve(read: Result<String?>, make: () -> String, keep: (String) -> Result<Unit>): String? =
        read.fold(
            onSuccess = { kept -> kept ?: make().takeIf { keep(it).isSuccess } },
            onFailure = { null },
        )
}

/** A running operator server. */
interface OperatorHandle {
    val port: Int
    fun stop()
}

/** The desk's server; a phone or tablet has none ([available] false). */
expect object OperatorPlatform {
    val available: Boolean

    /** Opens the server on 127.0.0.1:[port] for [desk]; why it could not, as the failure. */
    fun start(desk: OperatorDesk, port: Int): Result<OperatorHandle>

    /** The values kept with the app's secrets. */
    fun secrets(): Collection<String>

    /** [key] in the app's secrets: null when none is kept, a failure when the keys file could not be read. */
    fun secret(key: String): Result<String?>

    /** [value] kept as [key], or why it was not (the keys file unreadable: nothing is written over it). */
    fun keep(key: String, value: String): Result<Unit>

    /** The window, drawn as it is now, as a JPEG at most [maxWidth] wide. */
    suspend fun screenshot(maxWidth: Int): Result<ByteArray>

    /** The window or its [crop], at most [maxWidth] wide, with the pixels sent (S7). */
    suspend fun shot(maxWidth: Int, crop: ShotBox?): Result<Shot>

    /** The window's accessibility tree, read on its own thread (S7). */
    suspend fun tree(): Result<SightNode>
}

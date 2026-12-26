package com.kaiharimoto.mastertool.core.ai.wire

import com.kaiharimoto.mastertool.core.ai.Withheld

/**
 * A request that never reached its service, said in words a person can act on (1.0.61, kai's
 * phone: "Unable to resolve host "api.xiaomimimo.com": No address associated with hostname").
 * The address was right; the device could not look the name up — offline for a moment, or a
 * Private DNS, ad blocker or VPN refusing it. Each platform words that failure its own way.
 */
object Unreachable {
    private val lookup = listOf(
        "unable to resolve host", // Android
        "no address associated with hostname", // Android, Linux
        "unknownhostexception",
        "name or service not known", // Linux
        "nodename nor servname provided", // macOS
        "no such host is known", // Windows
        "temporary failure in name resolution", // Linux
    )
    /** The line closed by the other end, each library's way of saying so. */
    private val closed = listOf(
        "unexpected end of stream", "peer disconnected", "connection reset", "connection was reset", "broken pipe", "eof",
        "connection closed", "socket closed", "forcibly closed", "closed before",
    )
    private val offline = listOf("network is unreachable", "no route to host", "failed to connect", "connection refused", "timed out", "timeout")

    /**
     * Whether [failure] is the network's — a lookup, a connection, a timeout, a stream cut — and so worth one more try
     * (1.0.98, the red team). Anything else (a parse error, the app's own bug) fails the same way again, and is said as
     * what it is, never as "could not reach".
     */
    fun isNetwork(failure: Throwable): Boolean = generateSequence(failure) { it.cause }.take(6).any { t ->
        val kind = t::class.simpleName.orEmpty().lowercase()
        val low = t.message.orEmpty().lowercase() + " " + kind
        "ioexception" in kind || "socket" in kind || "timeout" in kind || "connect" in kind || "eof" in kind || "ssl" in kind ||
            lookup.any { it in low } || offline.any { it in low } || "connection reset" in low || "broken pipe" in low || "unexpected end of stream" in low
    }

    /** What a failure that is not the network's says (1.0.98): the app could not read the answer. */
    fun unreadable(service: String, failure: Throwable): String =
        "The app could not read $service's answer: ${failure.message?.takeIf { it.isNotBlank() } ?: failure::class.simpleName}"

    /** The host of [url] ([Withheld.host]): never the rest of it, which may hold a key. */
    fun host(url: String): String = Withheld.host(url).ifBlank { "the address" }

    /**
     * What went wrong with a request to [url], for a tool's answer: the app's own refusal — an
     * [IllegalStateException], what `error("…")` throws ("YGOPRODeck answered 503", a page whose
     * layout changed) — in its own words, anything else as a failure to reach the service ([say]).
     * Never the bare exception text: `UnknownHostException: ygoprodeck.com` tells a person nothing.
     */
    fun of(url: String, failure: Throwable): String = when {
        failure is IllegalStateException && !failure.message.isNullOrBlank() -> failure.message!!
        // The JVM's UnknownHostException often says only the host: its class says what happened.
        else -> say(url, failure.message ?: failure::class.simpleName, failure::class.simpleName)
    }

    /**
     * What went wrong reaching [url], from the error's own [message] (and its class name, where the
     * message is empty); [kind], the error's class name, is read for what happened but never shown.
     */
    fun say(url: String, message: String?, kind: String? = null): String {
        val raw = message?.trim().orEmpty()
        val low = raw.lowercase() + " " + kind.orEmpty().lowercase()
        val name = host(url)
        return when {
            lookup.any { it in low } ->
                "This device could not look up $name, so the request never left it. It may be offline for a moment, " +
                    "or a Private DNS, ad blocker or VPN may be blocking it. Check the connection and try again."
            offline.any { it in low } ->
                "Could not connect to $name: the network did not answer. Check the connection and try again."
            closed.any { it in low } -> "$name closed the connection before it had answered. Try again in a moment."
            else -> "Could not reach $name: ${raw.ifEmpty { "no answer" }}"
        }
    }

    /** The answers that refuse a key: 401 and 403, and Google's 400. */
    private val REFUSED = setOf(400, 401, 403)

    /**
     * What trying a key came to where [url] gave no list of its models (B1013): only a key the service itself refused did not
     * work. A service that is down, and one that was never reached, say so, for the key was not tried.
     */
    fun keyTried(url: String, none: NoList): String =
        if (none.status in REFUSED) "That key did not work: ${none.message}" else say(url, none.message, none.kind)
}

/** A service that gave no list of its models: [status] its answer's, null where none came; [kind] the failure's class then. */
class NoList(val status: Int?, override val message: String, val kind: String? = null) : IllegalStateException(message)

package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.async.thread
import java.awt.Desktop
import java.awt.EventQueue
import java.awt.Frame
import java.io.File
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.ServerSocket
import java.net.Socket
import java.util.UUID
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit

/**
 * The app opened while it is open already (B24): the second start asks the running one to bring its window to the front,
 * and leaves. The running app listens on this computer alone, and `<data>/neue.open` says where: its port, a word only who
 * can read the data folder knows, and its version. All that can be asked is its window.
 *
 * **An update's new build must never take that answer for its own**: started while the build it replaces is closing, it
 * would leave and there would be no app. So the listening ends as the closing begins ([stop]), a build of another version
 * is not answered, and [InstanceLock.take] still watches the lock for a moment after an answer.
 */
object SecondStart {
    const val FILE = "neue.open"

    /** What a person reads where the running app did not answer. */
    const val STILL_OPEN = "Neue is already open. Look for its window on the taskbar or in the dock."

    private const val SHOWN = "shown"
    private const val CONNECT_MS = 500
    private const val HEAR_MS = 2_000
    private const val ANSWER_MS = 4_000
    private const val MOST = 200
    private const val AGAIN_MS = 250L

    private class Listening(val server: ServerSocket, val file: File)

    private var listening: Listening? = null

    /** Listens for a second start on [data]; [show] brings the window up, and is false where it could not. */
    @Synchronized
    fun listen(data: File, version: String, show: () -> Boolean = ::raise) {
        stop()
        runCatching {
            val server = ServerSocket(0, 4, InetAddress.getLoopbackAddress())
            val word = UUID.randomUUID().toString()
            val file = File(data, FILE)
            listening = Listening(server, file)
            file.writeText("${server.localPort}\n$word\n$version\n")
            Background.thread("a second start's asking") {
                serve(server) { answer(it, "$word $version", show, server) }
            }
        }.onFailure {
            DiagnosticLog.event("a second start cannot be answered: ${it::class.simpleName}")
            stop()
        }
    }

    /** Every start that comes is answered until [server] is closed. One that cannot be taken in is tried again after a moment. */
    internal fun serve(server: ServerSocket, answer: (Socket) -> Unit) {
        while (!server.isClosed) {
            val asked = runCatching { server.accept() }.getOrNull()
            // With no file left to open it fails at once, each time.
            if (asked == null) { if (!server.isClosed) Thread.sleep(AGAIN_MS) } else runCatching { asked.use(answer) }
        }
    }

    private fun answer(asked: Socket, word: String, show: () -> Boolean, server: ServerSocket) {
        asked.soTimeout = HEAR_MS
        if (line(asked) == word && !server.isClosed && show() && !server.isClosed) asked.getOutputStream().write("$SHOWN\n".toByteArray())
    }

    /** The app is closing, and answers no start from here on. */
    @Synchronized
    fun stop() {
        val l = listening ?: return
        listening = null
        runCatching { l.server.close() }
        runCatching { l.file.delete() }
    }

    /** Asks the app that is open on [data] to show its window: whether it did. A build of another [version] is not asked. */
    fun ask(data: File, version: String): Boolean = runCatching {
        val (port, word, theirs) = File(data, FILE).readLines()
        if (theirs != version) false else Socket().use { s ->
            s.connect(InetSocketAddress(InetAddress.getLoopbackAddress(), port.toInt()), CONNECT_MS)
            s.soTimeout = ANSWER_MS
            s.getOutputStream().write("$word $version\n".toByteArray())
            line(s) == SHOWN
        }
    }.getOrDefault(false)

    /** One line said, and no more read of it than one can be long. */
    private fun line(s: Socket): String {
        val said = StringBuilder()
        while (said.length < MOST) {
            val c = s.getInputStream().read()
            if (c < 0 || c == '\n'.code) break
            said.append(c.toChar())
        }
        return said.toString()
    }

    /** The app's window up from the taskbar and in front. A start that has no window yet will show it by itself. */
    private fun raise(): Boolean {
        val done = CompletableFuture<Boolean>()
        EventQueue.invokeLater {
            done.complete(
                runCatching {
                    val open = Frame.getFrames().filter { it.isVisible }
                    (open.lastOrNull { it.title == TITLE } ?: open.lastOrNull())?.let(::front)
                }.isSuccess,
            )
        }
        return runCatching { done.get(3, TimeUnit.SECONDS) }.getOrDefault(false)
    }

    private fun front(window: Frame) {
        window.extendedState = window.extendedState and Frame.ICONIFIED.inv()
        // Windows lets no program take the front by asking; a window that is on top of all for a moment is left there.
        val always = window.isAlwaysOnTop
        window.isAlwaysOnTop = true
        window.toFront()
        window.isAlwaysOnTop = always
        window.requestFocus()
        runCatching { Desktop.getDesktop().requestForeground(true) }
    }

    /** Said where the running app did not answer, for a minute: a start with nobody there must not stay for good. */
    fun say() = SystemDialogs.say(TITLE, STILL_OPEN, 60_000)

    private const val TITLE = "Neue Master Tool"
}

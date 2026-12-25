package com.kaiharimoto.neue.ai.swarm

import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignLog
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.swarm.SwarmPaths
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.neue.ai.bookChanged
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.BookLocks
import java.io.File
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import java.nio.channels.FileChannel
import java.nio.channels.FileLock
import java.nio.channels.OverlappingFileLockException
import java.nio.file.StandardOpenOption
import java.util.concurrent.ConcurrentHashMap
import java.io.RandomAccessFile

/**
 * Heavy Swarm's files on the desk (the X.1–X.2 review): one way to add a line to a journal or a log — after a newline if a
 * crash left the last line cut, flushed to the disk before it returns — and one way into the deck's guide book.
 */
internal object SwarmFiles {
    /** [line] (ending in a newline) added to [f]: a half-written last line is ended first, so it alone is lost. */
    fun append(f: File, line: String) {
        f.parentFile?.mkdirs()
        RandomAccessFile(f, "rw").use { raf ->
            val len = raf.length()
            if (len > 0) {
                raf.seek(len - 1)
                if (raf.read() != '\n'.code) {
                    raf.seek(len)
                    raf.write('\n'.code)
                }
            }
            raf.seek(raf.length())
            raf.write(line.encodeToByteArray())
            raf.fd.sync()
        }
    }

    /**
     * A chapter put into [deck]'s guide book by [put], under the book's lock (`BookLocks`, which `reader_guide` takes too): a
     * book this build cannot read is left as it is and said in the diagnostic log; one that already says it is not written.
     */
    fun intoBook(ai: AiState, deck: String, title: String, what: String, put: (GuideBook?) -> GuideBook): SwarmBook.Step {
        val path = GuideBook.path(deck)
        // Missing and unreadable told apart: the store's read says null for both, the file's presence does not.
        val step = BookLocks.with(deck) { SwarmBook.update({ ai.files.read(path) }, { ai.files.write(path, it) }, title, { ai.files.file(path).isFile }, put) }
        when (step) {
            is SwarmBook.Step.Unreadable -> DiagnosticLog.note("heavy-swarm", "$what not written: ${step.why}")
            is SwarmBook.Step.Write -> ai.bookChanged()
            SwarmBook.Step.Same -> {}
        }
        return step
    }

    /** A campaign restored from a backup, paused: a line of its log, so it waits for the person's Go on. */
    fun pauseRestored(root: File, campaign: String) {
        val f = File(root, SwarmPaths.log(campaign))
        if (!f.isFile) return
        val all = CampaignLog.read(f.readText())
        append(f, CampaignLog.line(CampaignEntry(CampaignLog.next(all), System.currentTimeMillis(), CampaignKinds.PAUSED, why = RESTORED)))
        DiagnosticLog.event("heavy-swarm campaign $campaign paused: $RESTORED")
    }

    const val RESTORED = "restored from a backup: press Go on to run it again"

    /**
     * This desk's id for Heavy Swarm (`swarm/desk-id`, never synced or backed up): a campaign made on another desk, or brought
     * here in a copied folder, is paused at launch rather than run ([com.kaiharimoto.mastertool.core.ai.swarm.CampaignDecisions.atLaunch]).
     */
    fun deskId(root: File): String {
        val f = File(root, "${SwarmPaths.ROOT}/desk-id")
        runCatching { f.readText().trim() }.getOrNull()?.takeIf { it.length in 8..64 }?.let { return it }
        val id = "desk-" + java.util.UUID.randomUUID().toString().take(12)
        f.parentFile?.mkdirs()
        runCatching { f.writeText(id) }
        return id
    }

    private val deskLocks = ConcurrentHashMap<String, FileLock>()

    /**
     * This process's hold on [f] (`swarm/desk.lock`), kept for the process's life (the X.1–X.3 review): taken again in the
     * same process it is the same hold, never a second `tryLock`, which the JDK refuses with an exception. False only when
     * another process holds it.
     */
    fun lockDesk(f: File): Boolean = synchronized(deskLocks) {
        val key = f.absolutePath
        deskLocks[key]?.takeIf { it.isValid }?.let { return true }
        f.parentFile?.mkdirs()
        val ch = runCatching { FileChannel.open(f.toPath(), StandardOpenOption.CREATE, StandardOpenOption.WRITE) }.getOrElse { return false }
        val lock = try {
            ch.tryLock()
        } catch (e: OverlappingFileLockException) {
            ch.close()
            return true
        } catch (t: Throwable) {
            ch.close()
            return false
        }
        if (lock == null) {
            ch.close()
            return false
        }
        deskLocks[key] = lock
        true
    }
}

/**
 * [body] launched in this scope with its failure caught and handed to [failed] (the X.1–X.3 review): under the loop's
 * supervisor, one unit's throw never cancels its siblings or ends the loop. A cancellation goes on as one.
 */
internal fun CoroutineScope.supervisedChild(failed: (Throwable) -> Unit, body: suspend CoroutineScope.() -> Unit): Job = launch {
    try {
        body()
    } catch (e: CancellationException) {
        throw e
    } catch (t: Throwable) {
        failed(t)
    }
}

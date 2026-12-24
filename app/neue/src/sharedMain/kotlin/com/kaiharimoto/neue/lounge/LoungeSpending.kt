package com.kaiharimoto.neue.lounge

import com.kaiharimoto.mastertool.core.duel.lounge.AiSpend
import com.kaiharimoto.neue.platform.FileToChange
import com.kaiharimoto.neue.platform.UnreadableFile
import kotlinx.serialization.json.Json
import java.io.File
import java.time.LocalDate

/**
 * What Ai spends at the Lounge's tables a day, every room together, in `ai-spend.json` under [dir]. A request counts by its
 * size while it is under way, so no more is begun than the day has, and by what it spent once it is over. What is over and
 * cannot be written down just then is kept until it can be.
 */
internal class LoungeSpending(private val dir: File, private val today: () -> String = { LocalDate.now().toString() }) {
    private val file get() = File(dir, "ai-spend.json")

    /** The sizes of the requests under way. */
    private var open = 0L
    /** Of requests that are over, and not written down yet. */
    private var unwritten = 0L

    /** What the file says is spent; null while it is there and cannot be read, when nothing more is spent either (B430). */
    private var kept: AiSpend? = read()

    private fun read(): AiSpend? = try {
        FileToChange.read(file, file.name, { runCatching { json.decodeFromString(AiSpend.serializer(), it) }.getOrNull() ?: allSpent() }, tries = 1) ?: AiSpend()
    } catch (e: UnreadableFile) {
        null
    }

    /** For a file that says nothing this version knows: as if today's were spent, kept so, and tomorrow starts at nothing. */
    private fun allSpent() = AiSpend(today(), Long.MAX_VALUE / 2).also(::write)

    private fun write(spend: AiSpend) {
        runCatching {
            dir.mkdirs()
            file.writeText(json.encodeToString(AiSpend.serializer(), spend))
        }
    }

    private fun book() {
        val was = kept ?: read()?.also { kept = it } ?: return
        if (unwritten == 0L) return
        val spend = was.add(today(), unwritten)
        unwritten = 0L
        kept = spend
        write(spend)
    }

    /** A request of [size] is under way. */
    fun begun(size: Long) { open += size }

    /** It is over, and spent [tokens]. */
    fun over(size: Long, tokens: Long) {
        open -= size
        unwritten += tokens
        book()
    }

    /** Today's, with what is under way; null while it cannot be read. */
    fun now(): AiSpend? {
        book()
        return kept?.add(today(), open)
    }

    private companion object {
        val json = Json { ignoreUnknownKeys = true }
    }
}

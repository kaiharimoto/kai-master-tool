package com.kaiharimoto.neue.companion

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.neue.platform.Platform
import java.io.File
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/** Android's elapsed clock includes sleep. Wall time is only the fallback after a reboot. */
@Serializable
internal data class RoundInstant(val elapsed: Long, val wall: Long) {
    companion object {
        fun now() = RoundInstant(companionElapsedMillis(), System.currentTimeMillis())
    }
}

/** Nothing ticks in storage. Pausing banks the elapsed time, starting records one instant. */
@Serializable
internal data class RoundTimer(
    val minutes: Int = 50,
    val extension: Int = 0,
    val bankedMs: Long = 0L,
    val started: RoundInstant? = null,
) {
    init {
        require(minutes in 1..999 && extension >= 0 && bankedMs >= 0L)
    }

    fun elapsedAt(now: RoundInstant): Long {
        val from = started ?: return bankedMs
        val span = if (now.elapsed >= from.elapsed) now.elapsed - from.elapsed else now.wall - from.wall
        return bankedMs + span.coerceAtLeast(0L)
    }

    fun secondsAt(now: RoundInstant) = (minutes.toLong() + extension) * 60L - elapsedAt(now) / 1000L

    fun toggle(now: RoundInstant): RoundTimer = if (started == null) copy(started = now)
    else copy(bankedMs = elapsedAt(now), started = null)

    fun reset() = RoundTimer(minutes)
    val running get() = started != null
    val fresh get() = started == null && bankedMs == 0L && extension == 0
}

internal fun roundTime(seconds: Long): String {
    val total = kotlin.math.abs(seconds)
    val sign = if (seconds < 0) "−" else ""
    return sign + (total / 60).toString().padStart(2, '0') + ":" + (total % 60).toString().padStart(2, '0')
}

internal enum class Player(val label: String) { ME("You"), OTHER("Opponent") }

internal enum class LifeChange(val label: String) {
    SUBTRACT("Subtract"), ADD("Add"), SET("Set"), HALF("Half");

    fun result(before: Int, amount: Int = 0): Int {
        require(amount >= 0)
        return when (this) {
            SUBTRACT -> (before - amount).coerceAtLeast(0)
            ADD -> (before.toLong() + amount).coerceAtMost(Int.MAX_VALUE.toLong()).toInt()
            SET -> amount
            // The same rounding as the Duel table's /2 command.
            HALF -> before / 2
        }
    }
}

@Serializable
internal data class LifeTotals(val you: Int = 8000, val opponent: Int = 8000, val game: Int = 1) {
    init {
        require(you >= 0 && opponent >= 0 && game > 0)
    }

    operator fun get(player: Player) = if (player == Player.ME) you else opponent
}

/** The totals after a change, and what the round clock showed when it happened. */
@Serializable
internal data class LifeEntry(val totals: LifeTotals, val seconds: Long) {
    fun describe(previous: LifeTotals): String {
        if (totals.game != previous.game) return "Game ${totals.game} · Both at 8000"
        val who = if (previous.you != totals.you) Player.ME else Player.OTHER
        val change = totals[who] - previous[who]
        val amount = if (change < 0) "−${-change}" else "+$change"
        return "${who.label}  ${previous[who]}  $amount  →  ${totals[who]}"
    }
}

@Serializable
internal data class CompanionSession(
    val version: Int = 1,
    val timer: RoundTimer = RoundTimer(),
    val history: List<LifeEntry> = emptyList(),
    val notes: String = "",
    /** Null follows the builder, including unsaved changes. A saved list is identified by id, never by title. */
    val savedDeckId: String? = null,
    val look: String? = null,
) {
    val totals get() = history.lastOrNull()?.totals ?: LifeTotals()
    fun description(i: Int) = history[i].describe(history.getOrNull(i - 1)?.totals ?: LifeTotals())

    fun change(player: Player, operation: LifeChange, amount: Int, now: RoundInstant): CompanionSession {
        val lp = operation.result(totals[player], amount)
        if (lp == totals[player]) return this
        val next = if (player == Player.ME) totals.copy(you = lp) else totals.copy(opponent = lp)
        return copy(history = history + LifeEntry(next, timer.secondsAt(now)))
    }

    fun nextGame(now: RoundInstant): CompanionSession =
        copy(history = history + LifeEntry(LifeTotals(game = totals.game + 1), timer.secondsAt(now)))

    fun undo() = if (history.isEmpty()) this else copy(history = history.dropLast(1))
    fun newMatch() = copy(timer = timer.reset(), history = emptyList())
}

/** The match belongs to this device. Neither the deck library nor the sync tree contains match notes. */
internal class CompanionFile(private val file: File) {
    private val json = Json { encodeDefaults = true }

    fun read(): CompanionSession {
        if (!file.exists()) return CompanionSession()
        return json.decodeFromString(CompanionSession.serializer(), file.readText()).also { require(it.version == 1) }
    }

    fun write(session: CompanionSession) {
        file.parentFile?.mkdirs()
        val pending = File(file.parentFile, "." + file.name + ".tmp")
        pending.writeText(json.encodeToString(CompanionSession.serializer(), session))
        try {
            Files.move(pending.toPath(), file.toPath(), StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE)
        } catch (_: java.io.IOException) {
            Files.move(pending.toPath(), file.toPath(), StandardCopyOption.REPLACE_EXISTING)
        }
    }
}

/** A screen works with the latest match, even for two taps received before the next frame. */
internal class MatchState(initial: CompanionSession, private val onChange: (CompanionSession) -> Unit) {
    var session by mutableStateOf(initial)
        private set
    var problem by mutableStateOf<String?>(null)

    fun edit(change: (CompanionSession) -> CompanionSession) {
        val after = change(session)
        if (after != session) {
            session = after
            onChange(after)
        }
    }
}

/**
 * One ordered writer survives screen changes. Rapid taps and typing can coalesce because every snapshot
 * contains the whole match. The writer sleeps between changes, even with a running clock.
 */
internal object CompanionStore {
    // The first screen can finish composing after the file read. Replay the result to new
    // subscribers instead of updating a Compose snapshot created in that unfinished screen.
    private val loadedMatch = MutableStateFlow<MatchState?>(null)
    val match = loadedMatch.asStateFlow()

    init {
        // Construct and publish MatchState on the UI thread between compositions. Otherwise
        // a fast disk read can hand the initial composition state newer than its snapshot.
        Background.scope("Duel companion", Dispatchers.Main).launch {
            val loaded = withContext(Dispatchers.IO) {
                runCatching {
                    val file = CompanionFile(File(Platform.dataDir, "companion/match.json"))
                    file to file.read()
                }
            }
            if (loaded.isFailure) {
                // Keep a session written by a newer app intact. A match can still be tracked in memory.
                loadedMatch.value = MatchState(CompanionSession()) {}.apply {
                    problem = "The saved match could not be opened. Changes will only last while the app is open."
                }
            } else {
                val pending = Channel<CompanionSession>(Channel.CONFLATED)
                val (file, sessionAtOpen) = loaded.getOrThrow()
                val active = MatchState(sessionAtOpen) { pending.trySend(it) }
                loadedMatch.value = active
                for (session in pending) {
                    val saved = withContext(Dispatchers.IO) { runCatching { file.write(session) }.isSuccess }
                    active.problem = if (saved) null
                    else "Could not save this match. Check device storage. The next change will retry."
                }
            }
        }
    }
}

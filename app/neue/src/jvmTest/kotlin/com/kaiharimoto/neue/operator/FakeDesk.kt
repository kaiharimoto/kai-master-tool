package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
import com.kaiharimoto.mastertool.core.operator.OperatorCall
import com.kaiharimoto.mastertool.core.operator.OperatorPrefs
import com.kaiharimoto.mastertool.core.operator.OperatorRefusal
import kotlinx.serialization.json.JsonObject
import java.io.File
import java.nio.file.Files
import java.util.Collections

/**
 * A data folder as an overnight run leaves it — a crew whose task stalled, the app's log, a campaign — with secrets planted
 * where the app keeps them and where it never should: no operator tool's answer may carry [SECRET].
 */
class FakeDesk(var prefs: OperatorPrefs = OperatorPrefs(on = true)) : OperatorDesk {
    override val data: File = Files.createTempDirectory("desk").toFile()
    override val version = "9.9.9-test"
    @Volatile var token: String? = "c0ffee".repeat(10) + "abcd"
    val calls: MutableList<OperatorCall> = Collections.synchronizedList(mutableListOf())
    @Volatile var nonce: String? = null
    var picture: Result<ByteArray> = Result.success(byteArrayOf(-1, -40, -1, -32, 1, 2, 3))

    init {
        File(data, "secrets").mkdirs()
        File(data, "secrets/credentials.json").writeText("""{"ai:anthropic":"$SECRET","operator:token":"$token"}""")
        File(data, "ai").mkdirs()
        File(data, "ai/credentials.json").writeText("""{"old":"$SECRET"}""")
        File(data, "browser/Default").mkdirs()
        File(data, "browser/Default/Cookies").writeText("session=$SECRET")
        File(data, "cli-run").mkdirs()
        File(data, "cli-run/mcp-1.json").writeText("Bearer $SECRET")
        File(data, "logs").mkdirs()
        File(data, "logs/neue.log").writeText((1..400).joinToString("\n") { "2026-12-04 02:${it % 60} line $it" } + "\n2026-12-04 03:00 crew c1 task t2 stalled\n")
        // A secret leaked into an ordinary file by a bug: withheld all the same.
        File(data, "ai/notes.md").writeText("The key was $SECRET, written by mistake.")
        val crew = File(data, "ai/crews/c1").apply { mkdirs() }
        val entries = listOf(
            CrewEntry(1, 1_000, "root", kind = CrewEntry.SPAWNED, text = "Study the deck", role = "worker", parent = "root", steps = 40, lane = "api:conn-1", model = "a-model"),
            CrewEntry(2, 1_100, "t1", kind = CrewEntry.STARTED),
            CrewEntry(3, 1_200, "root", kind = CrewEntry.SPAWNED, text = "Write the guide", role = "writer", parent = "root", steps = 40, lane = "cli:conn-2"),
            CrewEntry(4, 1_300, "t2", kind = CrewEntry.STARTED),
            CrewEntry(5, 2_000, "t1", kind = CrewEntry.SPENT, input = 1000, output = 200, costUsd = 0.25),
            CrewEntry(6, 3_000, "t1", kind = CrewEntry.ENDED, state = CrewEntry.DONE, text = ""),
            CrewEntry(7, 9_000, "t2", kind = CrewEntry.ENDED, state = CrewEntry.FAILED, text = "Stalled: no progress in 20 minutes"),
        ).mapIndexed { i, e -> if (e.kind == CrewEntry.SPAWNED) e.copy(from = if (i == 0) "t1" else "t2") else e }
        File(crew, "log-1000.jsonl").writeText(entries.joinToString("\n") { CrewLog.line(it) } + "\n")
        File(crew, "t2").mkdirs()
        File(crew, "t2/session.json").writeText("{}")
        File(data, "ai/swarm/camp1").mkdirs()
        File(data, "ai/swarm/camp1/campaign.json").writeText("""{"id":"camp1","name":"Overnight","deck":"d1","state":"paused"}""")
        File(data, "ai/swarm/camp1/journal.jsonl").writeText("""{"at":1,"text":"Paused: the connection refused its key"}""" + "\n")
        File(data, "pictures").mkdirs()
        // A link out of the data folder, and one inside it to the keys: both refused.
        runCatching { Files.createSymbolicLink(File(data, "ai/out").toPath(), Files.createTempDirectory("elsewhere").toAbsolutePath()) }
        runCatching { Files.createSymbolicLink(File(data, "ai/keys").toPath(), File(data, "secrets").toPath().toAbsolutePath()) }
    }

    override fun token(): String? = token
    override fun prefs(): OperatorPrefs = prefs
    override suspend fun live(): String = "App: Neue Master Tool $version\nConnections:\n- conn-1: anthropic · Main · model a-model ← the panel's\n"
    override fun liveCrews(): Set<String> = emptySet()
    override suspend fun prefsJson(): String = """{"theme":"PAPER","operator":{"on":true},"ai":{"connections":[{"id":"conn-1","provider":"anthropic"}]}}"""
    override suspend fun screenshot(): Result<ByteArray> = picture
    override fun secrets(): Collection<String> = listOf(SECRET, token.orEmpty())
    override fun probeNonce(): String? = nonce
    override fun called(call: OperatorCall) { calls += call }
    val operated: MutableList<Pair<String, JsonObject>> = Collections.synchronizedList(mutableListOf())
    override suspend fun operate(name: String, input: JsonObject, who: String): Operated {
        operated += name to input
        return Operated("operated $name for $who")
    }
    val refusals: MutableList<OperatorRefusal> = Collections.synchronizedList(mutableListOf())
    override fun refused(rows: List<OperatorRefusal>) { refusals += rows }

    companion object {
        const val SECRET = "sk-ant-PLANTED-5ecret-value-0123456789"
    }
}

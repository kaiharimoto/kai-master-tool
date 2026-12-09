package com.kaiharimoto.neue.operator

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeProbe
import com.kaiharimoto.mastertool.core.operator.OperatorCall
import com.kaiharimoto.mastertool.core.operator.OperatorDoor
import com.kaiharimoto.mastertool.core.operator.OperatorPrefs
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.platform.Platform
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter

/**
 * Settings › Claude at your desk (Phase K, `K.md` §4): the switch, this computer's address, the token and the line Claude
 * Code adds it with, the door through the tunnel and its steps, Test, and what Claude did. The desk's alone; these controls
 * are the only way the operator is turned on.
 */
@Composable
fun OperatorSection(op: OperatorCenter, row: @Composable (label: String, help: String, onToggle: (() -> Unit)?, control: @Composable () -> Unit) -> Unit) {
    val p = op.prefs
    LaunchedEffect(Unit) { op.load() }

    val toggle = { op.update { it.copy(on = !it.on) } }
    row(
        "Let Claude work in this app",
        "Claude, from claude.ai or Claude Code, reads this app as you see it: its files, its log, its runs, its window. Everything " +
            "you can do, except reading keys or running code with the disk in reach. Every call is written down below.",
        toggle,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Toggle(p.on, { toggle() }, name = "Let Claude work in this app")
            // What is wrong in Medium, the state quiet (§6.5).
            Words(op.problem ?: if (op.running) "On at ${op.address}" else "Off", medium = op.problem != null, quiet = op.problem == null)
        }
    }

    if (op.canKeepRunning) {
        val keepToggle = { op.update { it.copy(keepRunning = !it.keepRunning) } }
        row(
            "Keep Neue running",
            "Starts the app when you sign in, and again within ten minutes if it closed without you quitting it — after a " +
                "crash, so Claude and running work come back with nobody here. Quitting it yourself is respected until you open it again. A task of your own user's (Task Scheduler on Windows, a LaunchAgent on a " +
                "Mac); no administrator. Off removes it.",
            keepToggle,
        ) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Toggle(p.keepRunning, { keepToggle() }, name = "Keep Neue running")
                Words(op.keepProblem ?: if (p.keepRunning) "Registered" else "Off", medium = op.keepProblem != null, quiet = op.keepProblem == null)
            }
        }
    }

    var port by remember(p.port) { mutableStateOf(p.port.toString()) }
    val keepPort = { port.toIntOrNull()?.let { n -> op.update { it.copy(port = n) } } ?: run { port = p.port.toString() } }
    row(
        "On this computer",
        "Claude Code on this computer adds the app with the line below. The port is ${OperatorPrefs.DEFAULT_PORT} unless you choose another.",
        null,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Words(OperatorDoor.localUrl(p.port), maxLines = 1)
            Field(port, { port = it.filter(Char::isDigit).take(5) }, Modifier.widthIn(min = 64.dp, max = 88.dp), placeholder = "47617", dense = true,
                onSubmit = keepPort, onFocusChange = { if (!it) keepPort() })
            Action("Copy", { Platform.copy(op.address) })
        }
    }

    row(
        "Token",
        "What Claude sends with every call. Kept with the app's secrets on this computer: never synced, never in a backup, " +
            "never in a log. Regenerate shuts out every client holding the old one at once.",
        null,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Words(op.token?.let { "••••••••" + it.takeLast(4) } ?: "None yet", maxLines = 1)
            Action("Copy", { op.loadToken()?.let { Platform.copy(it) } })
            Action("Regenerate", op::regenerate)
        }
    }

    row(
        "Claude Code",
        "Paste in a terminal on this computer, then start a new Claude Code session: ${OperatorDoor.addCommand(p.port, "<token>")}",
        null,
    ) {
        Action("Copy the line", { Platform.copy(op.command) }, Modifier.flushStart())
    }

    val doorToggle = { op.update { it.copy(door = !it.door) } }
    row(
        "Through your door",
        "Claude on claude.ai reaches this app through the Cloudflare tunnel the Lounge uses (its token is in Settings › Lounge). " +
            "The tunnel starts with the app and starts itself again if it stops. Off, every call through the tunnel is refused, " +
            "even with the token. ${op.tunnel ?: ""}",
        doorToggle,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Toggle(p.door, { doorToggle() }, name = "Through your door")
            Words(if (p.door) "Open to the tunnel" else "Closed", quiet = true)
        }
    }

    var host by remember(p.hostname) { mutableStateOf(p.hostname) }
    val keepHost = { op.update { it.copy(hostname = host) } }
    row(
        "Hostname",
        "In Cloudflare, Networking › Tunnels › your tunnel › Routes › Add route › Published application: a subdomain such as " +
            "desk, your domain, and the Service URL http://localhost:${p.port}. Type the whole name here: desk.labrynth.info.",
        null,
    ) {
        Field(host, { host = it.take(200) }, Modifier.widthIn(min = 200.dp, max = 300.dp), placeholder = "desk.labrynth.info", dense = true,
            onSubmit = keepHost, onFocusChange = { if (!it) keepHost() })
    }

    val onlyToggle = { op.update { it.copy(onlyClaude = !it.onlyClaude) } }
    row(
        "Only Claude's servers",
        "Through the door, only calls from Anthropic's range for connectors (${OperatorDoor.CLAUDE_RANGE}) are let in. Leave it on.",
        onlyToggle,
    ) {
        Toggle(p.onlyClaude, { onlyToggle() }, name = "Only Claude's servers")
    }

    val check = op.check
    row(
        "Can Claude reach it?",
        when {
            op.checking -> "Knocking on ${p.hostname} from outside…"
            check != null -> check.words
            else -> "Knocks from this computer, out through the internet and back in through the tunnel, and says what is wrong if it does not come back here."
        },
        null,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            if (op.checking) Working("Testing…")
            else Action("Test", op::test, enabled = p.hostname.isNotBlank(), reason = "Type the hostname first")
            // The verdict in words, Medium when it failed: the family has no tick or cross.
            check?.let {
                Words(when (it.verdict) { LoungeProbe.Verdict.OK -> "Reached"; LoungeProbe.Verdict.WARN -> "Unsure"; LoungeProbe.Verdict.FAIL -> "Not reached" },
                    medium = it.verdict == LoungeProbe.Verdict.FAIL)
            }
        }
    }

    val connector = OperatorDoor.connectorUrl(p.hostname)
    row(
        "On claude.ai",
        "Customize › Connectors › Add custom connector: the address ${connector ?: "https://<hostname>/mcp"}, and under " +
            "request headers, Authorization with the value Bearer and the token. Then start a new chat: connectors are read when a chat begins.",
        null,
    ) {
        if (connector != null) Action("Copy the address", { Platform.copy(connector) }, Modifier.flushStart())
    }

    row(
        "What Claude did",
        "The last fifty calls, newest first. The whole record is operator/log.jsonl in the data folder." +
            if (op.refusedCount > 0) " ${op.refusedCount} knocks were refused since the app opened (operator/refused.jsonl, counted a minute at a time)." else "",
        null,
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            if (op.calls.isEmpty()) Words("Nothing yet.", quiet = true)
            // A refused or failed call in Medium.
            op.calls.take(OperatorCenter.KEEP).forEach { Words(callLine(it), medium = !it.ok, maxLines = 2) }
        }
    }
}

private val STAMP = DateTimeFormatter.ofPattern("MM-dd HH:mm:ss").withZone(ZoneId.systemDefault())

/** One call in a line: when, which door, the tool, how it went. */
fun callLine(call: OperatorCall): String =
    "${STAMP.format(Instant.ofEpochMilli(call.at))}  ${call.door}  ${call.tool}${if (call.input.isNotBlank()) " (${call.input.take(60)})" else ""}  " +
        (if (call.ok) "ok ${call.ms} ms" else "failed: ${call.why.take(60)}")

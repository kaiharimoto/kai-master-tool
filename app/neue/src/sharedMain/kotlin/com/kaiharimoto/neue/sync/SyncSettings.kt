package com.kaiharimoto.neue.sync

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.sync.Cloud
import com.kaiharimoto.mastertool.core.sync.SyncPrefs
import com.kaiharimoto.mastertool.core.sync.SyncReport
import com.kaiharimoto.mastertool.core.sync.WebDavStore
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart

/**
 * Settings › Sync (1.0.68, kai: "give users options to use any service they choose. Bring your
 * cloud"): where the devices meet — a folder another app keeps in sync, a WebDAV server, or a sign-in
 * to Google Drive — this device's name, and what the last sync did. [row] is
 * Settings' own row, label and help beside the control.
 */
@Composable
fun SyncSection(sync: SyncCenter, row: @Composable (label: String, help: String, onToggle: (() -> Unit)?, control: @Composable () -> Unit) -> Unit) {
    val prefs = sync.prefs
    val clouds = Cloud.entries.filter { it.ready }
    val choices = listOf(SyncPrefs.OFF, SyncPrefs.FOLDER, SyncPrefs.WEBDAV) + clouds.map { it.id }
    var choice by remember(prefs.service) { mutableStateOf(prefs.service.takeIf { it in choices } ?: SyncPrefs.OFF) }

    row(
        "Sync",
        "Decks, webs, Prep, settings, ${aiName(sync)}'s notes and your own pictures on every device, through a place you already have.",
        null,
    ) {
        Box(Modifier.horizontalScroll(rememberScrollState())) {
            Choice.row(choice, choices, ::serviceLabel, { v ->
                choice = v
                if (v == SyncPrefs.OFF) sync.turnOff()
            })
        }
    }

    when (choice) {
        SyncPrefs.FOLDER -> row(
            "Folder",
            "A folder another app keeps in sync: iCloud Drive, Dropbox, OneDrive, Google Drive or Syncthing.",
            null,
        ) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                prefs.folder?.takeIf { prefs.service == SyncPrefs.FOLDER }?.let { Words(SyncPlatform.folderLabel(it), Modifier.weight(1f, fill = false).widthIn(max = 320.dp), maxLines = 1) }
                Action(if (prefs.folder != null && prefs.service == SyncPrefs.FOLDER) "Change" else "Choose folder", { sync.chooseFolder() }, opens = true)
            }
        }
        SyncPrefs.WEBDAV -> WebDav(sync, row)
        SyncPrefs.OFF -> Unit
        else -> Cloud.of(choice)?.let { cloud -> CloudRow(sync, cloud, row) }
    }

    if (choice == SyncPrefs.OFF) return
    var name by remember(prefs.deviceName) { mutableStateOf(prefs.deviceName) }
    row("This device", "What your other devices call it, on the copy kept when both changed one deck.", null) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Field(name, { name = it.take(40) }, Modifier.widthIn(min = 160.dp, max = 240.dp), placeholder = SyncPlatform.deviceName, onSubmit = { sync.update { it.copy(deviceName = name.trim()) } })
            if (name.trim() != prefs.deviceName) Action("Rename", { sync.update { it.copy(deviceName = name.trim()) } })
        }
    }
    row("Status", status(sync), { sync.update { it.copy(auto = !it.auto) } }) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Action(
                if (sync.running) "Syncing" else "Sync now",
                { sync.syncNow() },
                enabled = sync.on && !sync.running,
                reason = if (sync.running) "Syncing" else "Choose where to sync first",
            )
            Words("By itself")
            Toggle(prefs.auto, { on -> sync.update { it.copy(auto = on) } }, name = "Sync by itself")
        }
    }
}

@Composable
private fun WebDav(sync: SyncCenter, row: @Composable (String, String, (() -> Unit)?, @Composable () -> Unit) -> Unit) {
    val prefs = sync.prefs
    var url by remember { mutableStateOf(prefs.webdavUrl) }
    var user by remember { mutableStateOf(prefs.webdavUser) }
    var password by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val connected = prefs.service == SyncPrefs.WEBDAV && sync.configured(prefs)
    row(
        "WebDAV",
        "Nextcloud, ownCloud, pCloud, Koofr, Synology or any WebDAV server: a folder's address, your user name and an app password.",
        null,
    ) {
        Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(Modifier.flushStart().horizontalScroll(rememberScrollState())) {
                WebDavStore.PRESETS.forEach { (label, address) ->
                    Action(label, { url = address }, caption = "Fill in $label's address")
                }
            }
            Field(url, { url = it }, Modifier.fillMaxWidth(), placeholder = "https://cloud.example.com/remote.php/dav/files/you/", keyboardType = androidx.compose.ui.text.input.KeyboardType.Uri)
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Field(user, { user = it }, Modifier.weight(1f), placeholder = "User name")
                Field(password, { password = it }, Modifier.weight(1f), placeholder = if (connected) "Password kept" else "App password", secret = true)
            }
            Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Action(
                    if (busy) "Connecting" else if (connected) "Connect again" else "Connect",
                    {
                        busy = true
                        problem = null
                        sync.connectWebDav(url, user, password) { why ->
                            busy = false
                            problem = why
                            if (why == null) password = ""
                        }
                    },
                    primary = true,
                    enabled = !busy && url.isNotBlank() && user.isNotBlank() && password.isNotBlank(),
                    reason = if (busy) "Connecting" else "Fill in the address, user name and password",
                )
                when {
                    problem != null -> Words(problem!!, medium = true)
                    connected -> Words("Connected as ${prefs.webdavUser}.", quiet = true)
                }
            }
        }
    }
}

@Composable
private fun CloudRow(sync: SyncCenter, cloud: Cloud, row: @Composable (String, String, (() -> Unit)?, @Composable () -> Unit) -> Unit) {
    val prefs = sync.prefs
    val signedIn = prefs.service == cloud.id && sync.configured(prefs)
    val waiting = sync.signingIn == cloud
    row(
        cloud.label,
        if (waiting) "Finish signing in in the browser, then come back." else "Your own account. The app sees only its own folder: ${cloud.where}.",
        null,
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            if (signedIn) {
                Words("Signed in" + prefs.account.takeIf { it.isNotBlank() }?.let { " as $it" }.orEmpty())
                Action("Sign out", { sync.signOut(cloud) })
            } else {
                Action(
                    if (waiting) "Waiting for the browser" else "Sign in with ${cloud.label}",
                    { sync.signIn(cloud) },
                    Modifier.flushStart(),
                    primary = true,
                    goes = !waiting,
                    enabled = sync.signingIn == null,
                    reason = "Signing in",
                )
            }
        }
        if (waiting) PasteAddress(sync)
        }
    }
}

/**
 * The way through when the browser cannot reach the app (1.0.87, kai's phone: "connection timed out"): the address it
 * shows after Continue — `localhost:53682/?state=…&code=…` — pasted here finishes the same sign-in.
 */
@Composable
private fun PasteAddress(sync: SyncCenter) {
    var address by remember { mutableStateOf("") }
    var refused by remember { mutableStateOf(false) }
    fun finish() { refused = !sync.paste(address) }
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Words("Stuck on a page that will not load? Copy its whole address from the browser and paste it here.")
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Field(
                address, { address = it; refused = false }, Modifier.weight(1f), placeholder = "http://localhost:53682/?state=…",
                keyboardType = androidx.compose.ui.text.input.KeyboardType.Uri, onSubmit = { finish() },
            )
            Action("Finish", { finish() }, enabled = address.isNotBlank(), reason = "Paste the address first")
        }
        if (refused) Words("That address has no sign-in in it. It starts with http://localhost:53682/?state=", medium = true)
    }
}

/** What the last sync did, or why there was none, in a line. */
private fun status(sync: SyncCenter): String {
    val p = sync.prefs
    sync.problem?.let { return it }
    if (!sync.on) return if (p.service == SyncPrefs.OFF) "Off." else "Not set up yet."
    if (sync.running) return "Syncing…"
    val last = sync.last ?: return if (p.auto) "Checks on opening, after saves and while you work." else "Tap Sync now to check both devices."
    val art = sync.guideArt
    return describe(last) + when {
        art.failed > 0 -> " Guide artwork pending. Sync the device with the original, then try again."
        art.sent + art.received > 0 -> " Guide artwork this session · ${art.sent} sent · ${art.received} received."
        else -> ""
    }
}

fun describe(r: SyncReport): String {
    val parts = buildList {
        if (r.sent > 0) add("${r.sent} sent")
        if (r.received > 0) add("${r.received} received")
        if (r.merged > 0) add("${r.merged} merged")
        if (r.copies > 0) add("${r.copies} kept as copies")
        if (r.recoveries.isNotEmpty()) add("guide originals kept in ai/guide-recovery")
        if (r.unread.isNotEmpty()) add("${r.unread.size} waiting, as they cannot be read (${r.unread[0]})")
    }
    val with = if (r.devices.isEmpty()) " No other device has synced here yet." else " With ${r.devices.joinToString(", ")}."
    return "Synced " + clock(r.at) + (if (parts.isEmpty()) ", nothing changed." else ": " + parts.joinToString(", ") + ".") + with
}

internal fun clock(at: Long): String =
    java.time.format.DateTimeFormatter.ofPattern("HH:mm").format(java.time.Instant.ofEpochMilli(at).atZone(java.time.ZoneId.systemDefault())).let { "at $it" }

private fun serviceLabel(id: String): String = when (id) {
    SyncPrefs.OFF -> "Off"
    SyncPrefs.FOLDER -> "Folder"
    SyncPrefs.WEBDAV -> "WebDAV"
    else -> Cloud.of(id)?.label ?: id
}

private fun aiName(sync: SyncCenter) = sync.aiName

package com.kaiharimoto.neue.pages

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.ToolTier
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.advisor.Advisor
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepProfile
import com.kaiharimoto.mastertool.core.ai.crew.Route
import com.kaiharimoto.mastertool.core.ai.crew.Routes
import com.kaiharimoto.mastertool.core.ai.crew.Schedules
import com.kaiharimoto.mastertool.core.ai.memory.Persona
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.remote.RemoteDevices
import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignView
import com.kaiharimoto.mastertool.core.ai.swarm.ForReview
import com.kaiharimoto.mastertool.core.ai.swarm.Rests
import com.kaiharimoto.mastertool.core.ai.swarm.WarnLine
import com.kaiharimoto.mastertool.core.ai.voice.VoiceModel
import com.kaiharimoto.mastertool.core.data.PoolCheck
import com.kaiharimoto.mastertool.core.data.PoolProgress
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeProbe
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.input.TouchMetrics
import com.kaiharimoto.mastertool.core.layout.ScreenOrientation
import com.kaiharimoto.mastertool.core.offline.ArtCount
import com.kaiharimoto.mastertool.core.offline.Offline
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prefs.NeueTheme
import com.kaiharimoto.mastertool.core.prefs.Renderer
import com.kaiharimoto.mastertool.core.prefs.TierCeiling
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import com.kaiharimoto.mastertool.core.settings.SettingsTopic
import com.kaiharimoto.mastertool.core.sync.Cloud
import com.kaiharimoto.mastertool.core.sync.SyncPrefs
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.NeueState
import com.kaiharimoto.neue.ai.orSaid
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.AiUsageTools
import com.kaiharimoto.neue.ai.VoiceModelChoice
import com.kaiharimoto.neue.ai.avatar.AiName
import com.kaiharimoto.neue.ai.crew.RouteEditor
import com.kaiharimoto.neue.ai.forget
import com.kaiharimoto.neue.ai.lab.LabSection
import com.kaiharimoto.neue.ai.lab.Labs
import com.kaiharimoto.neue.ai.openWizard
import com.kaiharimoto.neue.ai.rename
import com.kaiharimoto.neue.ai.use
import com.kaiharimoto.neue.ai.voiceModel
import com.kaiharimoto.neue.art.ArtLibrary
import com.kaiharimoto.neue.backup.BackupCenter
import com.kaiharimoto.neue.cards.Foils
import com.kaiharimoto.neue.cards.NameStyles
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.holdsKey
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.ScrollbarFor
import com.kaiharimoto.neue.kit.SectionTitle
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.lounge.LoungeCenter
import com.kaiharimoto.neue.lounge.LoungeSection
import com.kaiharimoto.neue.operator.OperatorCenter
import com.kaiharimoto.neue.operator.OperatorSection
import com.kaiharimoto.neue.platform.Diagnostics
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.QrScan
import com.kaiharimoto.neue.platform.QrSource
import com.kaiharimoto.neue.qr.QrMatrix
import com.kaiharimoto.neue.qr.QrPicture
import com.kaiharimoto.neue.remote.RemoteDoor
import com.kaiharimoto.neue.site.SitePublisher
import com.kaiharimoto.neue.site.SiteSection
import com.kaiharimoto.neue.sync.SyncCenter
import com.kaiharimoto.neue.sync.SyncSection
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.world.WorldPython
import java.text.SimpleDateFormat
import java.util.Date
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.flow.first

/** What Settings needs from outside the deck: the updater, the folders, the way to write back. */
class SettingsHost(
    val version: String,
    val dataDir: String,
    val updateStatus: String,
    val checking: Boolean,
    val onCheckUpdates: () -> Unit,
    val onReportIssue: () -> Unit,
    val onOpenDataDir: () -> Unit,
    val onSearchEffects: (Boolean) -> Unit,
    val art: ArtLibrary? = null,
    /** The assistant, for its section (1.0.43). */
    val ai: AiState? = null,
    /** Sync across devices, for its section (1.0.68). */
    val sync: SyncCenter? = null,
    /** Backups, for theirs (1.0.69). */
    val backups: BackupCenter? = null,
    /** Shows the setup offered on opening again (1.0.69). */
    val onSetupAgain: (() -> Unit)? = null,
    /** The Lounge, for its section: friends duel here from a browser (docs/LOUNGE.md). The desk only. */
    val lounge: LoungeCenter? = null,
    /** The diagnostics file (H.8): the log, a crash, Ai's run traces — one file to send. */
    val diagnostics: Diagnostics? = null,
    /** The person's guide on their own site (2026-12, `NEUE.md` §4φ). */
    val site: SitePublisher? = null,
    /** Claude at your desk (Phase K, `K.md` §4): the desk's alone, null on a phone or tablet. */
    val operator: OperatorCenter? = null,
    /** The harness lab (`docs/harness/LAB.md`): its budget and kai's pick. The desk's alone, null on a phone or tablet. */
    val lab: Labs? = null,
)

/** Each preference still writes through the same host or device handler as soon as it changes. */
@Composable
fun SettingsPage(state: DeckBuilderState, neue: NeueState, host: SettingsHost) {
    val ai = host.ai
    val aiOn = ai != null && neue.prefs.ai.enabled
    val available = SettingsTopic.entries.filterTo(linkedSetOf()) { topic ->
        when (topic) {
            SettingsTopic.CONNECTIONS -> ai != null
            SettingsTopic.PERMISSIONS, SettingsTopic.TEACHING, SettingsTopic.MEMORY -> aiOn
            // Unpair stays reachable even while Ai is switched off. The lab has its own host.
            SettingsTopic.RUNS -> aiOn || host.lab != null ||
                ai?.hasRemoteSettings() == true
            SettingsTopic.PICTURES -> Platform.os != DesktopOs.ANDROID
            SettingsTopic.SYNC -> host.sync != null
            SettingsTopic.BACKUPS -> host.backups != null
            SettingsTopic.LOUNGE -> host.lounge?.available == true
            SettingsTopic.OPERATOR -> host.operator?.available == true
            SettingsTopic.SITE -> host.site != null
            else -> true
        }
    }
    val registerBack: ((() -> Unit)?) -> Unit = remember(neue) { { handler -> neue.settingsBack = handler } }
    val over = remember { SettingsOver() }
    Box(Modifier.fillMaxSize()) {
        CompositionLocalProvider(LocalSettingsOver provides over) {
            Column(Modifier.fillMaxSize()) {
                PageHeader(null, "Settings", "Settings", detail = "Stored on this ${if (neue.phone) "phone" else if (neue.touchFirst) "tablet" else "computer"} · v${host.version}")
                val content: @Composable (SettingsTopic) -> Unit = { topic ->
                    SettingsControls(topic, state, neue, host)
                }
                val captureOffset = neue.studioSettingsScroll
                if (captureOffset == null) {
                    SettingsNavigator(
                        available,
                        registerBack = registerBack,
                        rowAvailable = { topic, row -> settingsRowAvailable(topic, row, neue, host) },
                        content = content,
                    )
                } else {
                    StudioSettingsCapture(captureOffset, available, content)
                }
            }
        }
        over.shown.forEach { it() }
    }
}

private fun AiState.hasRemoteSettings() = (RemoteDoor.available && crews.here) || phoneRemote != null

/** Search only offers destinations that the selected topic can actually show on this host. */
private fun settingsRowAvailable(topic: SettingsTopic, row: String, neue: NeueState, host: SettingsHost): Boolean {
    val prefs = neue.prefs
    val ai = host.ai
    val connection = prefs.ai.connection
    val desktop = Platform.os != DesktopOs.ANDROID
    return when (topic) {
        SettingsTopic.DISPLAY -> when (row) {
            "Motion" -> prefs.lookInForce { it == NeuePreferences.LOOK_MATERIAL } == NeuePreferences.LOOK_MATERIAL
            "Screen" -> neue.touchFirst
            else -> true
        }
        SettingsTopic.CARD_TREATMENT -> row != "Foil follows the tilt" || neue.touchFirst
        SettingsTopic.NAVIGATION -> row != "Index" || !neue.touchFirst
        SettingsTopic.CONNECTIONS -> when {
            row == "Assistant" -> true
            !prefs.ai.enabled -> false
            row == "Thinking" -> !Providers.byId(connection?.provider)?.efforts.isNullOrEmpty()
            row == "Advisor on connection" -> connection != null && Advisor.choices(connection.provider, connection.model) { model ->
                Prices.of(connection, model) != null
            }.isNotEmpty()
            else -> true
        }
        SettingsTopic.PERMISSIONS -> row != "Limit on connection" || connection != null
        SettingsTopic.TEACHING -> when (row) {
            "Cat mode", "Petting sounds" -> prefs.ai.persona == AiPrefs.PERSONA_CHESSY
            "Seminars", "Seminar speech model", "Seminar language", "Keep a seminar's sound" -> ai?.h?.seminars?.canRecord == true
            else -> true
        }
        SettingsTopic.MEMORY -> when (row) {
            "Studies as swarms", "Heavy Swarm" -> ai?.crews?.here == true
            "Study a line", "Campaigns", "Keep the computer awake", "Start when you log in", "The advisor's journal" ->
                ai?.crews?.here == true && prefs.ai.heavySwarm
            else -> true
        }
        SettingsTopic.RUNS -> when (row) {
            "The harness lab", "Allow trials", "Its budget" -> host.lab != null
            "Remote" -> ai?.hasRemoteSettings() == true
            "Agents' models", "Schedules" -> prefs.ai.enabled && ai?.crews?.here == true
            "Sleep" -> prefs.ai.enabled && connection != null
            "Python in Ai World" -> prefs.ai.enabled && WorldPython.possible
            "Python to run" -> prefs.ai.enabled && WorldPython.possible && prefs.world.python
            else -> ai != null && prefs.ai.enabled
        }
        SettingsTopic.SYNC -> {
            // Opening the topic starts its service chooser on the configured service.
            val service = host.sync?.prefs?.service
            when (row) {
                "Folder" -> service == SyncPrefs.FOLDER
                "WebDAV" -> service == SyncPrefs.WEBDAV
                "This device", "Status" -> service == SyncPrefs.FOLDER || service == SyncPrefs.WEBDAV ||
                    (service != null && Cloud.of(service)?.ready == true)
                else -> true
            }
        }
        SettingsTopic.OFFLINE -> row != "High-resolution art" || host.art != null
        SettingsTopic.LOUNGE -> row != "Install cloudflared" ||
            (LoungeProbe.installLine(Platform.os) != null && host.lounge?.cloudflaredFound == false)
        SettingsTopic.OPERATOR -> row != "Keep Neue running" || host.operator?.canKeepRunning == true
        SettingsTopic.UPDATES -> row != "Setup" || host.onSetupAgain != null
        SettingsTopic.DIAGNOSTICS -> when (row) {
            "Diagnostics" -> host.diagnostics != null
            "Drawing", "Memory at rest" -> desktop
            "Phone preview" -> desktop && !neue.isPhonePreview
            else -> true
        }
        else -> true
    }
}

/** The Studio's explicit --settings-scroll capture uses a continuous strip, including end-relative pixel offsets. */
@Composable
private fun StudioSettingsCapture(offset: Int, available: Set<SettingsTopic>, content: @Composable (SettingsTopic) -> Unit) {
    val scroll = rememberScrollState()
    LaunchedEffect(offset) {
        val max = snapshotFlow { scroll.maxValue }.first { it < Int.MAX_VALUE }
        scroll.scrollTo(if (offset < 0) (max + offset).coerceAtLeast(0) else offset.coerceAtMost(max))
    }
    Box(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(NuGrid.gutter), verticalArrangement = Arrangement.spacedBy(32.dp)) {
            available.forEachIndexed { index, topic ->
                Column {
                    SectionTitle(index + 1, topic.title)
                    content(topic)
                }
            }
        }
        ScrollbarFor(scroll)
    }
}

@Composable
private fun SettingsControls(topic: SettingsTopic, state: DeckBuilderState, neue: NeueState, host: SettingsHost) {
    val prefs = neue.prefs
    val touch = neue.touchFirst
    when (topic) {
        SettingsTopic.DISPLAY -> {
            // Three looks (NEUE-UI §9, MATERIAL.md §11): Light and Dark are the theme; Material is a look, written with the
            // theme Dark so a build from before it reads Dark, its nearest flat look.
            // Material is offered to everyone (kai, 2026-12-09), after a release held back.
            val lookNow = prefs.lookInForce { it == NeuePreferences.LOOK_MATERIAL }
            SettingRow("Look", "Light is the default. Dark is its exact inversion. Material is a coloured ground of slowly moving pixels between the two.") {
                Choice.row(
                    lookNow,
                    listOf(NeuePreferences.LOOK_LIGHT, NeuePreferences.LOOK_DARK, NeuePreferences.LOOK_MATERIAL),
                    { when (it) { NeuePreferences.LOOK_DARK -> "Dark"; NeuePreferences.LOOK_MATERIAL -> "Material"; else -> "Light" } },
                    { v ->
                        neue.update {
                            when (v) {
                                NeuePreferences.LOOK_MATERIAL -> it.copy(look = NeuePreferences.LOOK_MATERIAL, theme = NeueTheme.INK)
                                NeuePreferences.LOOK_DARK -> it.copy(look = null, theme = NeueTheme.INK)
                                else -> it.copy(look = null, theme = NeueTheme.PAPER)
                            }
                        }
                    },
                )
            }
            // Material's one switch (§11): kai's tuning is the design page's, never sliders here.
            if (lookNow == NeuePreferences.LOOK_MATERIAL) SettingRow("Motion", "Material's ground drifts and answers the pointer. Off, it holds one still picture. This device only.") {
                Toggle(prefs.materialMotion, { on -> neue.update { it.copy(materialMotion = on) } }, name = if (prefs.materialMotion) "On" else "Off")
            }
            // Which way the screen turns (kai, v1.3.5): also one tap in the bar's menu.
            if (touch) SettingRow("Screen", "Portrait stands the phone up, Landscape lays it down, Auto follows how it is held. The rotation lock is respected.") {
                Choice.row(neue.orientation, ScreenOrientation.entries, { it.label }, { o -> neue.update { it.copy(orientation = o.key) } })
            }
            SettingRow("Contrast", "High increases the contrast of quiet text against the ground.") {
                Choice.row(prefs.contrast, listOf(NeuePreferences.CONTRAST_STANDARD, NeuePreferences.CONTRAST_HIGH), { if (it == NeuePreferences.CONTRAST_HIGH) "High" else "Standard" }, { v -> neue.update { it.copy(contrast = v) } })
            }
            SettingRow(
                "Interface scale",
                if (touch) "Everything, text and cards alike. For larger text alone, use Text size." else
                    "Everything, text and cards alike. ${chord(com.kaiharimoto.mastertool.core.input.DeskAction.ZOOM_IN)} and ${chord(com.kaiharimoto.mastertool.core.input.DeskAction.ZOOM_OUT)} step through it from anywhere.",
            ) {
                // Seven steps: the one in force, the rest a press away (NEUE-UI §6.5 B).
                Choice.menu(prefs.scale, NeuePreferences.SCALES, { "${kotlin.math.round(it * 100).toInt()}%" }, { s -> neue.update { it.copy(scale = s) } }, name = "interface scale")
            }
            // The type alone (touch swarm, rec 26): panes, cards and targets keep their size.
            SettingRow("Text size", "The type alone; the panes and the cards keep their size.") {
                Choice.row(prefs.textScaleOn(touch, neue.phone), NeuePreferences.TEXT_SCALES, { "${kotlin.math.round(it * 100).toInt()}%" }, { t -> neue.update { it.copy(textScale = t) } })
            }
        }
        SettingsTopic.CARD_TREATMENT -> {
            SettingRow("Foil", if (touch) "The light on a card's face." else "The light on a card's face. It follows the pointer across the card.") {
                Choice.row(prefs.foil, Foils.all.map { it.id }, Foils::label, { f -> neue.update { it.copy(foil = f) } })
            }
            // The foil follows the phone's tilt (kai, v1.3.6).
            if (touch) SettingRow("Foil follows the tilt", "Turn the phone and the light on every card moves with it, as a real foil catches a lamp. Held still, it settles in the middle.", onToggle = { neue.update { it.copy(foilTilt = !it.foilTilt) } }) {
                Toggle(prefs.foilTilt, { on -> neue.update { it.copy(foilTilt = on) } })
            }
            SettingRow("Card names", "The name printed across the top of a card, stamped in the same foil as its border. Holographic foil only.") {
                Choice.row(prefs.foilNames, NameStyles.all, NameStyles::label, { n -> neue.update { it.copy(foilNames = n) } })
            }
            SettingRow("Limit marks", "A 1 or 2 in the corner of Limited and Semi-Limited cards. A Forbidden card's 0 always shows.", onToggle = { neue.update { it.copy(limitMarks = !it.limitMarks) } }) {
                Toggle(prefs.limitMarks, { on -> neue.update { it.copy(limitMarks = on) } })
            }
        }
        SettingsTopic.NAVIGATION -> {
            SettingRow(
                "Zen by itself",
                "In immersive mode, idle ten seconds and the deck floats on its own. Off, zen comes only when asked for with ${chord(com.kaiharimoto.mastertool.core.input.DeskAction.ZEN)}.",
                onToggle = { neue.update { it.copy(autoZen = !it.autoZen) } },
            ) {
                Toggle(prefs.autoZen, { on -> neue.update { it.copy(autoZen = on) } })
            }
            // A tablet's index is always out (the strip): there is nothing to choose.
            if (!touch) SettingRow("Index", "Folded away until the pointer reaches the window's left edge, or always out. ${chord(com.kaiharimoto.mastertool.core.input.DeskAction.GO_BUILDER)} to ${chord(com.kaiharimoto.mastertool.core.input.DeskAction.GO_DUEL)} reach the pages either way.") {
                Choice.row(prefs.railPinned, listOf(false, true), { if (it) "Pinned" else "Auto-hide" }, { p -> neue.update { it.copy(railPinned = p) } })
            }
        }
        SettingsTopic.POOL -> {
            SettingRow("Pool columns", "Auto draws the pool's cards the size of the main deck's.") {
                Choice.menu(prefs.poolColumns, listOf(0, 3, 4, 5, 6, 8), { if (it == 0) "Auto" else it.toString() }, { n -> neue.update { it.copy(poolColumns = n) } }, name = "pool columns")
            }
            SettingRow("Search card text", "Match the words printed on a card as well as its name. name: and text: in a search choose one.", onToggle = { host.onSearchEffects(!state.searchEffects) }) {
                Toggle(state.searchEffects, host.onSearchEffects)
            }
        }
        SettingsTopic.PICTURES -> {
            SettingRow("Screenshot", "Picture is the deck as the builder draws it, groups and all. List is a decklist, each card once with its count and name, made to be read on a phone.") {
                Choice.row(prefs.shotStyle, listOf(NeuePreferences.SHOT_PICTURE, NeuePreferences.SHOT_LIST), { if (it == NeuePreferences.SHOT_LIST) "List" else "Picture" }, { v -> neue.update { it.copy(shotStyle = v) } })
            }
        }
        SettingsTopic.CONNECTIONS -> host.ai?.let { ConnectionsSettings(it, neue) }
        SettingsTopic.PERMISSIONS -> PermissionSettings(neue)
        SettingsTopic.TEACHING -> host.ai?.let { TeachingSettings(it, neue) }
        SettingsTopic.MEMORY -> host.ai?.let { MemorySettings(it, neue) }
        SettingsTopic.RUNS -> {
            host.ai?.let { ai ->
                if (prefs.ai.enabled) RunSettings(ai, neue)
                RemoteRows(ai, neue, aiOn = prefs.ai.enabled)
            }
            host.lab?.let { LabSection(it, prefs.lab) { label, help, toggle, control -> SettingRow(label, help, toggle, control = control) } }
        }
        SettingsTopic.SYNC -> host.sync?.let { SyncSection(it) { label, help, toggle, control -> SettingRow(label, help, toggle, control = control) } }
        SettingsTopic.BACKUPS -> host.backups?.let { BackupsSection(it) }
        SettingsTopic.OFFLINE -> OfflineSettings(state, neue, host)
        SettingsTopic.LOUNGE -> host.lounge?.let { LoungeSection(it) { label, help, toggle, control -> SettingRow(label, help, toggle, control = control) } }
        SettingsTopic.OPERATOR -> host.operator?.let { OperatorSection(it) { label, help, toggle, control -> SettingRow(label, help, toggle, control = control) } }
        SettingsTopic.SITE -> host.site?.let { SiteSection(it) { label, help, toggle, control -> SettingRow(label, help, toggle, control = control) } }
        SettingsTopic.UPDATES -> {
            SettingRow("Version", host.updateStatus) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Words(host.version)
                    if (host.checking) Working("Checking")
                    Action("Check now", host.onCheckUpdates, enabled = !host.checking, reason = "Checking")
                }
            }
            host.onSetupAgain?.let { again ->
                SettingRow("Setup", "The steps offered when the app opens: your look, your decks, sync, the assistant and offline art. Those the app can see are done are left out.") {
                    Action("Show again", again, goes = true)
                }
            }
            SettingRow("Report an issue", "Opens a new issue on GitHub with the version and the system filled in.") {
                Action("Report", host.onReportIssue, goes = true)
            }
        }
        SettingsTopic.DIAGNOSTICS -> DiagnosticsSettings(neue, host)
        SettingsTopic.LICENCES -> Words(
            "Instrument Sans, Inter and JetBrains Mono, SIL Open Font License 1.1. Card images and data from YGOPRODeck. Neue Master Tool is not affiliated with Konami.",
            Modifier.settingsRowAnchor("Licences"),
            quiet = true,
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun OfflineSettings(state: DeckBuilderState, neue: NeueState, host: SettingsHost) {
    val prefs = neue.prefs
    val check = state.poolCheck
    val clock = check?.let { checkedClock(it.checkedAt) }
    val updating = state.poolProgress ?: if (state.isSyncing) PoolProgress.Asking else null
    SettingRow("Card pool", Offline.poolLine(check, state.index.size, clock, updating)) {
        // These rows wrap: on a phone their buttons were measured last and left with no width (the red team, 2026-10).
        FlowRow(verticalArrangement = Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            if (updating != null) {
                Bar("${(updating.fraction * 100).toInt()}%")
            } else {
                Action(
                    if (state.checkingPool) "Checking" else "Check for updates",
                    state::checkCardPool,
                    enabled = !state.checkingPool,
                    reason = "Asking YGOPRODeck",
                )
                Action(
                    "Update now",
                    { state.refreshCardPool(force = true) },
                    // Behind, it is the one to press.
                    primary = check is PoolCheck.Behind,
                )
            }
        }
    }
    val art = host.art
    if (art != null) {
        val count = art.count
        SettingRow(
            "High-resolution art",
            (if (prefs.hdArt && neue.waitingForWifi) "Waiting for Wi-Fi. " else "") +
                "${art.describe(prefs.hdArt)}. Every card's full-size picture, about 2 GB, downloaded while you work, the deck and the card you are reading first.",
            onToggle = { neue.update { it.copy(hdArt = !it.hdArt) } },
        ) {
            FlowRow(verticalArrangement = Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Toggle(prefs.hdArt, { on -> neue.update { it.copy(hdArt = on) } })
                if (count.total > 0 && !count.complete) {
                    Bar("${count.percent}%", running = art.running)
                }
                if (!count.complete && !(prefs.hdArt && art.running && art.problem == null)) {
                    Action(
                        "Download all",
                        {
                            if (!prefs.hdArt) neue.update { it.copy(hdArt = true) }
                            art.downloadAll()
                        },
                    )
                }
                // A folder is a desktop's to open; Android has nothing to hand one to.
                if (Platform.os != DesktopOs.ANDROID) {
                    Action("Open folder", { art.dir.mkdirs(); neue.show(art.dir) })
                }
            }
        }
    }
    val ready = Offline.readiness(check, state.index.size, art?.count ?: ArtCount.NONE, prefs.hdArt && art != null)
    SettingRow(
        "Ready for offline",
        if (ready.ready) "The card pool is current and every card's picture is on this ${if (Platform.os == DesktopOs.ANDROID) "device" else "computer"}: nothing here needs the network." else ready.words + ".",
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            // The state in a word's weight (NEUE-UI §6.5): Ready in Medium, Not yet quiet.
            if (ready.ready) Words("Ready", medium = true) else Words("Not yet", quiet = true)
        }
    }
}

@Composable
private fun DiagnosticsSettings(neue: NeueState, host: SettingsHost) {
    val prefs = neue.prefs
    host.diagnostics?.let { d ->
        SettingRow(
            "Diagnostics",
            "One file to send when something goes wrong: the app's log, a crash it caught, and two weeks of Ai's runs — " +
                "rounds, tools, time and cost, never a word of a conversation. No decks, notes or keys.",
        ) {
            Action(d.working ?: "Save the file", d::save, enabled = d.working == null, reason = "Working")
        }
    }
    // What draws the window (docs/PERFORMANCE.md §1): read once, before the first window, so it takes effect at the next start.
    if (Platform.os != DesktopOs.ANDROID) {
        if (!neue.isPhonePreview) {
            SettingRow("Phone preview", "Open the touch layout beside this window. Both windows edit the same deck and guides.") {
                Row {
                    val view = neue.preview
                    if (view != null) Action("Rotate", { neue.preview = view.rotate() })
                    Action(if (view == null) "Open phone" else "Close phone", {
                        neue.preview = if (view == null) com.kaiharimoto.neue.PhoneViewport() else null
                    })
                }
            }
        }
        SettingRow("Drawing", "What draws the window. Automatic is the system's best; change it only to compare. Takes effect the next time the app starts.") {
            Choice.row(prefs.renderer, Renderer.offered(Platform.os), Renderer::label, { r -> neue.update { it.copy(renderer = r) } })
        }
        // Giving memory back at rest (docs/PERFORMANCE.md §2.2j, kai, 2026-12-09): on unless turned off here.
        SettingRow(
            "Memory at rest",
            "Two minutes into a rest the app hands memory it is not using back to the system, and takes it again at the next " +
                "key or click. Off keeps it all. This device only.",
        ) {
            Toggle(prefs.restGiveBack, { on -> neue.update { it.copy(restGiveBack = on) } }, name = if (prefs.restGiveBack) "On" else "Off")
        }
    }
    // On a tablet or phone the folder is lent to the Files app, read only, without its keys (I.2).
    val onDevice = Platform.os == DesktopOs.ANDROID
    SettingRow("Data folder", if (onDevice) "In the Files app as Neue Master Tool, read only. Your keys are never in it." else host.dataDir) {
        Action("Open", host.onOpenDataDir)
    }
}

/** The remote's rows (O.3e), the desk's and the phone's; with the assistant off ([aiOn] false), only the ways to stop it. */
@Composable
private fun RemoteRows(ai: AiState, neue: NeueState, aiOn: Boolean) {
    // The remote (O.3e): the desk's door for its paired phones, open only while the person keeps it open.
    if (RemoteDoor.available && ai.crews.here) {
        var open by remember { mutableStateOf(RemoteDoor.open) }
        var problem by remember { mutableStateOf<String?>(null) }
        var code by remember { mutableStateOf<String?>(null) }
        var left by remember { mutableStateOf(0L) }
        var devices by remember { mutableStateOf(RemoteDoor.devices(ai)) }
        LaunchedEffect(code) {
            // not ambient: the remote pairing code's countdown, a second a step, while a code is shown
            while (code != null) {
                left = RemoteDoor.windowLeft()
                devices = RemoteDoor.devices(ai)
                if (left == 0L) code = null
                delay(1_000)
            }
        }
        SettingRow(
            "Remote",
            if (aiOn) "Your phone, paired with this computer, follows ${ai.name}'s swarms, answers their questions and starts or stops them while you are away from the desk — on this network, or away from home when Also through your door is on; every yes signed after you unlock the phone. The door listens only while it is open here. Letters a phone sends through sync are taken at each sync while ${ai.name} is on."
            else "The assistant is off: the door is closed and nothing a phone sends is acted on — not through the door, not through sync. Unpair a phone here.",
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                // Several networks (Wi-Fi and a cable, a VPN): the person picks the one the phone shares; one, said.
                val addresses = remember(open) { RemoteDoor.addresses() }
                var chosen by remember { mutableStateOf(RemoteDoor.chosen(ai)) }
                when {
                    addresses.size > 1 -> Choice.menu(addresses.firstOrNull { it.second == chosen }, addresses, { it?.first ?: "Choose the network your phone is on" }, { a ->
                        if (a != null) { RemoteDoor.choose(ai, a.second); chosen = a.second; if (open) { problem = RemoteDoor.open(ai); open = RemoteDoor.open } }
                    })
                    addresses.size == 1 -> Words("On ${addresses.single().first}")
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    if (!open) {
                        if (aiOn) Action("Open the door", { problem = RemoteDoor.open(ai); open = RemoteDoor.open })
                    } else {
                        if (aiOn) Action("Pair a phone", { RemoteDoor.pairingCode().onSuccess { code = it }.onFailure { problem = it.message } })
                        Action("Close the door", { RemoteDoor.close(); open = false; code = null })
                    }
                }
                // Through kai's door too (2026-12): paired phones away from home reach the desk through the Lounge's tunnel, the
                // same pins inside it; pairing stays here. Off by default; needs the Lounge's door open and its address set.
                var through by remember { mutableStateOf(RemoteDoor.throughDoor(ai)) }
                if (aiOn) Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.Top) {
                    Toggle(through, { on -> problem = RemoteDoor.setThroughDoor(ai, on); through = RemoteDoor.throughDoor(ai); open = RemoteDoor.open }, name = "Also through your door")
                    Words(
                        if (neue.prefs.lounge.address.isBlank()) "Also through your door: set the Lounge's address first (Settings › Lounge)."
                        else "Also through your door (${neue.prefs.lounge.address}), while the Lounge's door is open: a paired phone away from home reaches this computer, end to end encrypted to it. Pairing stays on this network.",
                        Modifier.weight(1f),
                    )
                }
                problem?.let { Words(it, medium = true) }
                code?.let { c ->
                    QrMatrix.of(c)?.let { QrPicture(it, Modifier.size(180.dp).holdsKey(c)) }
                    Words("Scan it with Neue on your phone: good for ${left / 60}:${(left % 60).toString().padStart(2, '0')}, for one phone.")
                }
                // The note that a phone was paired may have unpaired it.
                LaunchedEffect(neue.note) { devices = RemoteDoor.devices(ai) }
                if (devices.isEmpty()) Words("No phone is paired.")
                devices.forEach { d ->
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        val moment = { at: Long -> SimpleDateFormat("d MMM yyyy, HH:mm").format(Date(at)) }
                        Words(RemoteDevices.shown(d.name) + (if (d.pairedAt > 0) " · paired ${moment(d.pairedAt)}" else "") + (if (d.lastSeen > 0) " · last here ${moment(d.lastSeen)}" else ""), Modifier.weight(1f, fill = false))
                        Action("Unpair", { RemoteDoor.revoke(ai, d.fingerprint); devices = RemoteDoor.devices(ai) })
                    }
                }
            }
        }
    }
    // The remote, the phone's side (O.3e): pair with the desk by its code, then follow its crews from here.
    ai.phoneRemote?.let { remote ->
        val scope = rememberCoroutineScope()
        var said by remember { mutableStateOf<String?>(null) }
        SettingRow("Remote", "This phone, paired with Neue on your computer, follows ${ai.name}'s swarms there, answers their questions and starts or stops them — on the same network, every yes only after you unlock the phone. On the computer, open the door in Settings › Assistant › Runs & usage › Remote and choose Pair a phone.") {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                val desk = remote.desk
                val locked = remember(desk) { remote.refusal() }
                when {
                    desk != null -> {
                        Words("Paired with ${desk.address}" + if (desk.pairedAt > 0) " since ${SimpleDateFormat("d MMM yyyy").format(Date(desk.pairedAt))}" else "")
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            if (aiOn) Action("Open the desk", { ai.remoteOpen = true })
                            Action("Unpair", { remote.unpair(); said = "Unpaired. Unpair it on the computer too, under Remote." })
                        }
                    }
                    locked != null -> Words(locked, medium = true)
                    !aiOn -> Words("Turn the assistant on to pair this phone.")
                    else -> Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Platform.scanSources.sortedBy { it.ordinal }.forEach { source ->
                            Action(if (source == QrSource.CAMERA) "Scan its code" else "Code from a picture", {
                                scope.launch {
                                    said = when (val r = Platform.scanQr(source)) {
                                        is QrScan.Read -> r.texts.firstOrNull { it.startsWith("NMTR1:") }
                                            ?.let { remote.pair(it, Platform.systemLine().substringAfterLast(" · "), System.currentTimeMillis()) ?: "Paired." }
                                            ?: "That is not a code from Neue's Remote on a computer."
                                        QrScan.Cancelled -> null
                                        QrScan.NotFound -> "No code was found."
                                        QrScan.NoCamera -> "No camera here."
                                    }
                                }
                            })
                        }
                    }
                }
                said?.let { Words(it, medium = true) }
            }
        }
    }
}

@Composable
private fun ConnectionsSettings(ai: AiState, neue: NeueState) {
    val prefs = neue.prefs.ai
    // Ai's mark by its name, for flavour (1.0.63).
    if (prefs.enabled) AiName(ai.name, Nu.colors.ink, mark = 28.dp)
    SettingRow(
        "Assistant",
        if (prefs.enabled) "${ai.name} is on: in the bar, on ${chord(com.kaiharimoto.mastertool.core.input.DeskAction.AI_PANEL).ifEmpty { "its button" }}, beside every page. Off hides every trace of it; what it remembers is kept."
        else "Off: nothing of the assistant shows anywhere in the app. Turn it on to set it up.",
        onToggle = { val on = !prefs.enabled; neue.update { it.copy(ai = it.ai.copy(enabled = on)) }; if (!on) RemoteDoor.close() },
    ) {
        // Off closes the remote's door too (the red team on 680dbe9c): nothing of Ai answers a phone while it is off.
        Toggle(prefs.enabled, { on -> neue.update { it.copy(ai = it.ai.copy(enabled = on)) }; if (!on) RemoteDoor.close() })
    }
    if (!prefs.enabled) return
    val connection = prefs.connection
    val provider = Providers.byId(connection?.provider)
    SettingRow(
        "Connection",
        if (provider == null) "Not connected yet. The wizard walks you through a Claude or ChatGPT plan, an API key, or a model on your own machine."
        else "${provider.label}${connection?.model?.takeIf { it.isNotBlank() }?.let { " · $it" } ?: ""}. ${provider.blurb}",
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Action(if (provider == null) "Set up" else "Change", { ai.openWizard() }, primary = provider == null, goes = true)
            if (prefs.connections.size > 1) {
                Choice.menu(
                    connection,
                    prefs.connections,
                    { c -> (c?.label ?: "").ifBlank { c?.provider.orEmpty() } + (c?.model?.takeIf { it.isNotBlank() }?.let { " · $it" } ?: "") },
                    { c -> c?.let { ai.use(it.id) } },
                )
            }
            if (connection != null) Action("Forget", { ai.forget(connection.id) })
        }
    }
    if (provider != null && provider.efforts.isNotEmpty()) {
        SettingRow("Thinking", "How hard it thinks before answering, where the model can be told. Higher is slower and costs more.") {
            val efforts = listOf("") + provider.efforts
            val pick = { e: String -> neue.update { it.copy(ai = it.ai.copy(effort = e)) } }
            // Five or fewer in a row; more, the one in force and the rest a press away (NEUE-UI §6.5).
            if (efforts.size <= 5) Choice.row(prefs.effort, efforts, ::effortWords, pick)
            else Choice.menu(prefs.effort, efforts, ::effortWords, pick, name = "thinking")
        }
    }
    SettingRow("Reasoning", "How its thinking shows above an answer, where the model shares it: its first lines, all of it, or none. Reading it is a way to learn along.") {
        Choice.row(
            prefs.showReasoning,
            AiPrefs.REASONINGS,
            { when (it) { AiPrefs.REASONING_OPEN -> "Open"; AiPrefs.REASONING_HIDDEN -> "Hidden"; else -> "Folded" } },
            { r -> neue.update { it.copy(ai = it.ai.copy(showReasoning = r)) } },
        )
    }
    SettingRow("Chat settings", "Choose the model, context window, voice and fact-checking for the assistant.") {
        Action("Open", { ai.quickOpen = true }, opens = true)
    }
    if (connection != null) {
        val named = connection.label.ifBlank { provider?.label ?: connection.provider }
        // Anthropic's advisor (O.3b): a stronger model the answering one may consult, on a pair Anthropic accepts.
        val advisors = Advisor.choices(connection.provider, connection.model) { m -> Prices.of(connection, m) != null }
        if (advisors.isNotEmpty()) {
            SettingRow(
                "Advisor on $named",
                "A stronger model ${ai.name} may consult while it answers, at that model's price, counted in what runs use. A " +
                    "conversation keeps the advisor it started with. Off at the table and in matches.",
            ) {
                Choice.menu(connection.advisor.takeIf { it in advisors }.orEmpty(), listOf("") + advisors, { m -> m.ifEmpty { "None" } }, { v ->
                    neue.update { it.copy(ai = it.ai.copy(connections = it.ai.connections.map { c -> if (c.id == connection.id) c.copy(advisor = v) else c })) }
                })
            }
        }
    }
}

@Composable
private fun TeachingSettings(ai: AiState, neue: NeueState) {
    val prefs = neue.prefs.ai
    // Chessy (kai, 2026-10): who answers, her voice, and her takeover, here as Ai's question says
    SettingRow("Who answers", "Ai, or Chessy, the cat girl who broke in. The same tools and the same care; Chessy is cute evil about it.") {
        Choice.row(prefs.persona, AiPrefs.PERSONAS, { if (it == AiPrefs.PERSONA_CHESSY) com.kaiharimoto.mastertool.core.ai.chessy.CHESSY_NAME else prefs.name }, { p -> neue.update { it.copy(ai = it.ai.copy(persona = p)) } })
    }
    if (prefs.persona == AiPrefs.PERSONA_CHESSY) {
        SettingRow("Cat mode", "Her full cat voice in every answer, nya and all (/catmode). Off, only her greetings and asides have it; card names, numbers and rulings never do.", onToggle = { neue.update { it.copy(ai = it.ai.copy(catMode = !it.ai.catMode)) } }) {
            Toggle(prefs.catMode, { on -> neue.update { it.copy(ai = it.ai.copy(catMode = on)) } })
        }
    }
    SettingRow("Takeover", "How Chessy broke in, played again (/takeover), and whether it plays its sound: the horn, her chime, the glitches.", onToggle = { neue.update { it.copy(ai = it.ai.copy(takeoverSound = !it.ai.takeoverSound)) } }) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Action("Play it", { ai.takeovers.start() })
            Label("Sound")
            Toggle(prefs.takeoverSound, { on -> neue.update { it.copy(ai = it.ai.copy(takeoverSound = on)) } })
        }
    }
    if (prefs.persona == AiPrefs.PERSONA_CHESSY) {
        SettingRow("Petting sounds", "Her meows, purrs and giggles, the toys and the chimes, when you play with her (hold her face in the chat box).", onToggle = { neue.update { it.copy(ai = it.ai.copy(petSound = !it.ai.petSound)) } }) {
            Toggle(prefs.petSound, { on -> neue.update { it.copy(ai = it.ai.copy(petSound = on)) } })
        }
    }
    var name by androidx.compose.runtime.remember(prefs.name) { androidx.compose.runtime.mutableStateOf(prefs.name) }
    SettingRow("Name", "What it is called. Ai by default, after the Ignis of VRAINS.") {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Field(name, { name = it.take(AiPrefs.MAX_NAME) }, Modifier.width(220.dp), placeholder = "Ai", onSubmit = { if (name.isNotBlank()) ai.rename(name) })
            if (name.trim() != prefs.name && name.isNotBlank()) Action("Rename", { ai.rename(name) })
        }
    }
    // Seminars (kai, 2026-12): the desk records them; their language, the speech model, and whether the sound is kept.
    if (ai.h.seminars.canRecord) SeminarSettings(ai, neue)
}

@Composable
private fun PermissionSettings(neue: NeueState) {
    val prefs = neue.prefs.ai
    val connection = prefs.connection
    val named = connection?.let { c -> c.label.ifBlank { Providers.byId(c.provider)?.label ?: c.provider } }.orEmpty()
    if (connection != null) {
        fun ceilingWords(preset: String) = when (preset) {
            TierCeiling.NO_LIMIT -> "No limit"
            TierCeiling.ASK_FIRST -> "Ask me first"
            TierCeiling.NO_WEB -> "No web"
            TierCeiling.READ_ONLY -> "Read only"
            else -> "Custom"
        }
        SettingRow("Limit on $named", "This connection can apply a stricter permission.") {
            Choice.menu(connection.ceiling.preset.orEmpty(), TierCeiling.PRESETS.keys.toList(), ::ceilingWords, { v ->
                val ceiling = TierCeiling.PRESETS.getValue(v)
                neue.update { it.copy(ai = it.ai.copy(connections = it.ai.connections.map { c -> if (c.id == connection.id) c.copy(ceiling = ceiling) else c })) }
            }, name = "connection limit")
        }
    }
    Label(
        "Default permissions",
        Modifier.padding(top = if (LocalPhone.current) 24.dp else 40.dp, bottom = 8.dp).semantics { heading() },
    )
    PermissionRow("Changes", "Edit decks, groups, notes and settings.", ToolTier.WRITE, prefs, named) { v ->
        neue.update { it.copy(ai = it.ai.copy(tiers = it.ai.tiers.copy(write = v))) }
    }
    PermissionRow("Deleting", "Delete a deck, web or Ai World app. Deletion is permanent.", ToolTier.DESTRUCTIVE, prefs, named) { v ->
        neue.update { it.copy(ai = it.ai.copy(alwaysAllow = v == TierPrefs.ALLOW, tiers = it.ai.tiers.copy(destructive = if (v == TierPrefs.OFF) TierPrefs.OFF else TierPrefs.ASK))) }
    }
    PermissionRow("Outside the app", "Reach the web and external services, including Python in Ai World.", ToolTier.OUTWARD, prefs, named) { v ->
        neue.update { it.copy(ai = it.ai.copy(tiers = it.ai.tiers.copy(outward = v))) }
    }
}

private fun policyWords(policy: String) = when (policy) {
    TierPrefs.ALLOW -> "Allow"
    TierPrefs.ASK -> "Ask me first"
    else -> "Off"
}

@Composable
private fun PermissionRow(label: String, help: String, tier: ToolTier, prefs: AiPrefs, connectionName: String, change: (String) -> Unit) {
    val chosen = ToolTiers.chosen(tier, prefs)
    val effective = ToolTiers.policy(tier, prefs)
    val note = if (effective != chosen && connectionName.isNotEmpty()) "With $connectionName · ${policyWords(effective)}" else null
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val compact = LocalPhone.current || maxWidth < 600.dp
        SettingRow(label, help, detail = note) {
            if (compact) Choice.menu(chosen, TierPrefs.POLICIES, ::policyWords, change, name = label)
            else Choice.row(chosen, TierPrefs.POLICIES, ::policyWords, change)
        }
    }
}

@Composable
private fun MemorySettings(ai: AiState, neue: NeueState) {
    val prefs = neue.prefs.ai
    SettingRow("What it knows", "Its voice, what it has learned about you, its own notes, and notes on your decks and webs: markdown files you can read and edit.") {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Action("Open", { ai.memoryOpen = "USER.md" })
            Action("Voice", { ai.memoryOpen = Persona.FILE })
            if (Platform.os != DesktopOs.ANDROID) {
                Action("Open folder", { ai.files.root.mkdirs(); neue.show(ai.files.root) })
            }
            Action("Forget everything", { ai.forgetAsked = true })
        }
    }
    // A deck's brain (Phase W): the person's switches, never Ai's (`AiSettings.INTERNAL`).
    SettingRow("Numbers from ${ai.name}'s code", "Whether a number ${ai.name}'s own admitted code computed may stand behind a guide entry, always said as its code's, apart from the app's.") {
        Toggle(prefs.codeProofs, { on -> neue.update { it.copy(ai = it.ai.copy(codeProofs = on)) } })
    }
    SettingRow("The brain's insights", "Patterns the app finds in your games and hypotheses tested only on games played after them. Off until you turn it on.") {
        Toggle(prefs.brainInsights, { on -> neue.update { it.copy(ai = it.ai.copy(brainInsights = on)) } })
    }
    SettingRow("The brain at the table", "At the duel table, ${ai.name} reads its playbook by card and by how well each entry was checked, and never reads one a check contradicted. Off, it reads as before.") {
        Toggle(prefs.brainRetrieval, { on -> neue.update { it.copy(ai = it.ai.copy(brainRetrieval = on)) } })
    }
    SettingRow("Cooled items at the table", "With the brain at the table on, the items a sleep cooled come after every other one, shown only where room is left. Nothing is deleted. Off, the table reads no cooling.") {
        Toggle(prefs.sleepCueCooling, { on -> neue.update { it.copy(ai = it.ai.copy(sleepCueCooling = on)) } })
    }
    // h2c: a study as a crew, its row only once the proof re-run held (`StudyCrewProofTest`); crews run on the desk alone.
    if (ai.crews.here) {
        SettingRow("Studies as swarms", "A course study or a self-study runs as a swarm of its own, held to its deck (and its course) and kept from writing beside a sleep, an exam or another swarm on that deck. What it writes is the same. Off, studies run as before.") {
            Toggle(prefs.studyAsCrew, { on -> neue.update { it.copy(ai = it.ai.copy(studyAsCrew = on)) } })
        }
    }
    // Heavy Swarm (Phase X): a standing study of a deck, its drafts kept or undone by the advisor; the desk's alone, the
    // person's switch alone (`AiSettings.INTERNAL`). Off, nothing of it is built.
    if (ai.crews.here) {
        SettingRow("Heavy Swarm", "A standing study of a deck: units draft what ${ai.name} learns, the app's gates check it, and the advisor keeps or undoes it without asking you. Every decision is saved for you to review and reverse. Off, nothing of it runs.") {
            Toggle(prefs.heavySwarm, { on ->
                // Off: every campaign's loop and units end, the desk may sleep, and the start at login is taken out.
                if (!on && ai.h.swarmStarted) ai.h.swarm.campaigns.switchedOff()
                // switchedOff takes the login entry out, off the frame thread, and its switch with it.
                neue.update { it.copy(ai = it.ai.copy(heavySwarm = on)) }
            })
        }
        if (prefs.heavySwarm) SwarmRows(ai)
    }
}

@Composable
private fun RunSettings(ai: AiState, neue: NeueState) {
    val prefs = neue.prefs.ai
    SettingRow("Test scores", "How ${ai.name} scores on questions with known answers — odds, rulings, decklists, card facts and duel puzzles — and on planted mistakes for the fact-checker, all graded by the app, each with a verdict and what a run costs.") {
        Action("Open", { ai.trustOpen = true }, goes = true)
    }
    // What the runs used (Phase O, O.2): read from this device's traces, each figure said as what it is.
    val usage by produceState(emptyList<String>(), ai.prefs.connections) {
        value = AiUsageTools.usageLines(ai.traces.read(8), System.currentTimeMillis(), ai.prefs.connections)
    }
    SettingRow("Usage", "What ${ai.name}'s runs used on this device, by connection: an API's dollars at list prices, and a plan's use as the app counted it — an estimate, since the plan's own meter cannot be read yet.") {
        Column { usage.forEach { Words(it.trim()) } }
    }
    // Agents' models (O.3c): the panel's by default; a preset is the person's choice, resolved when a run starts.
    if (ai.crews.here) {
        SettingRow("Agents' models", "Which model ${ai.name}'s agents run on — scouts, workers and advisors, each on any connection you have set up. Same as the panel is the default; a preset names the newest of a family, read from your provider when a run starts, so its price can change when a new model appears. Your own sets each kind of agent by hand. The start dialog shows what each comes to.") {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Choice.menu(prefs.routes.preset, Routes.PRESETS, { Routes.words(it).substringBefore(':') }, { p ->
                    neue.update { it.copy(ai = it.ai.copy(routes = if (p == Routes.CUSTOM) it.ai.routes.custom() else it.ai.routes.copy(preset = p))) }
                })
                Words(Routes.words(prefs.routes.preset))
                if (prefs.routes.preset == Routes.CUSTOM) {
                    // The connection is this device's own (routeConnections, never synced); the rest of the route travels.
                    Routes.ROLES.forEach { role ->
                        val shown = Routes.onDevice(prefs.routes.roles[role] ?: Route(), role, prefs.routeConnections)
                        RouteEditor(ai, role, shown) { r ->
                            neue.update {
                                it.copy(ai = it.ai.copy(
                                    routes = it.ai.routes.withRole(role, r.copy(connection = "")),
                                    routeConnections = it.ai.routeConnections + (role to r.connection),
                                ))
                            }
                        }
                    }
                }
            }
        }
    }
    // Sleep with Ai's own profile (2026-12; W.md §12.6–12.7): the person's alone, as what a sleep spends.
    if (prefs.connection != null) {
        val sp = prefs.sleep
        fun set(f: (SleepProfile) -> SleepProfile) = neue.update { it.copy(ai = it.ai.copy(sleep = f(it.ai.sleep).sanitised())) }
        SettingRow("Sleep", "How Sleep with ${ai.name} runs: the minutes it may take, a spending cap at list prices, its connection and thinking, and whether it proposes merges and distils. Every change it proposes still waits for your Keep.") {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Choice.menu(sp.minutes, listOf(5, 10, 20, 30, 60, 120, 240).let { if (sp.minutes in it) it else (it + sp.minutes).sorted() }, { "$it min" }, { m -> set { p -> p.copy(minutes = m) } })
                    Choice.menu(sp.dollars, listOf(0.0, 0.25, 0.5, 1.0, 2.0, 5.0).let { if (sp.dollars in it) it else (it + sp.dollars).sorted() }, { d -> if (d == 0.0) "No cap" else "At most $" + d.toString().let { t -> if (t.substringAfter('.').length == 1) t + "0" else t } }, { d -> set { p -> p.copy(dollars = d) } })
                    // This device's own (sleepConnection, never synced): another device's choice never shows here or stops a sleep.
                    Choice.menu(prefs.sleepConnection, listOf("") + prefs.connections.map { it.id }, { id ->
                        if (id.isBlank()) "The panel's" else prefs.connections.firstOrNull { it.id == id }?.let { c -> c.label.ifBlank { c.provider } } ?: id
                    }, { id -> neue.update { it.copy(ai = it.ai.copy(sleepConnection = id, sleep = it.ai.sleep.copy(connection = ""))) } })
                    Choice.menu(sp.effort, SleepProfile.EFFORTS, { "Thinking $it" }, { e -> set { p -> p.copy(effort = e) } })
                }
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Choice.row(
                        when { sp.merges && sp.distils -> "both"; sp.merges -> "merges"; else -> "distils" },
                        listOf("both", "merges", "distils"),
                        { when (it) { "both" -> "Merges and distils"; "merges" -> "Merges only"; else -> "Distils only" } },
                        { k -> set { p -> p.copy(merges = k != "distils", distils = k != "merges") } },
                    )
                }
                Words(sp.copy(connection = prefs.sleepConnection).words(prefs.connections.firstOrNull { it.id == prefs.sleepConnection }?.let { c -> c.label.ifBlank { c.provider } }.orEmpty()))
            }
        }
    }
    // Standing schedules (O.2c): listed on every device, run only by the desk that confirmed them; the person pauses or deletes.
    if (ai.crews.here) {
        val sched = ai.crews.schedules
        LaunchedEffect(Unit) { sched.read() }
        val scope = rememberCoroutineScope()
        SettingRow("Schedules", "Swarms ${ai.name} runs on a rhythm, each one a yes of yours. They run on the computer that said yes, while the app is open, each run a new conversation.") {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                if (sched.list.isEmpty()) Words("None yet.")
                sched.list.forEach { s ->
                    val here = s.desk == sched.desk
                    // Made here but not as this desk said yes to it: changed elsewhere, it waits for a new yes (933f74b3's review).
                    val waits = here && !sched.runsHere(s)
                    Words(
                        "${s.brief.take(80)} · ${Schedules.rhythmWords(s.everyMinutes)} · '${s.profile.name}', ${s.profile.budget.words}" +
                            (if (here) "" else " · made on ${s.deskName.ifBlank { "another computer" }}, runs there") +
                            (if (waits) " · changed on another device: confirm again to run it" else "") +
                            (if (s.paused) " · paused" else ""),
                        // One that waits for a yes is what needs attention: Medium.
                        medium = waits,
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        if (waits) Action("Confirm", { scope.launch { ai.orSaid { sched.confirmAgain(s.id) } } })
                        Action(if (s.paused) "Resume" else "Pause", { scope.launch { ai.orSaid { sched.pause(s.id, !s.paused) } } })
                        Action("Delete", { scope.launch { ai.orSaid { sched.delete(s.id) } } })
                    }
                }
            }
        }
    }
    WorldSettings(neue)
}

/**
 * Ai World's settings (1.0.97): whether the page follows Ai, how fast its code types in, and — on the desk only —
 * whether Python may run, which is the person's decision and never Ai's (`AiSettings.INTERNAL`).
 */
@Composable
private fun WorldSettings(neue: NeueState) {
    val w = neue.prefs.world
    val name = neue.prefs.ai.name
    SettingRow("Ai World follows", "When $name starts working in Ai World (${chord(com.kaiharimoto.mastertool.core.input.DeskAction.GO_WORLD).ifEmpty { "page 08" }}), the page comes forward so nothing it does is out of sight.", onToggle = { neue.update { it.copy(world = it.world.copy(follow = !it.world.follow)) } }) {
        Toggle(w.follow, { on -> neue.update { it.copy(world = it.world.copy(follow = on)) } })
    }
    SettingRow("Typing", "How fast $name's code types into the World's editor as you watch.") {
        Choice.row(
            w.typing,
            listOf(0, 1_500, 600, 200),
            { when (it) { 0 -> "Instant"; 1_500 -> "Fast"; 600 -> "Steady"; else -> "Slow" } },
            { v -> neue.update { it.copy(world = it.world.copy(typing = v)) } },
        )
    }
    if (!WorldPython.possible) return
    var found by androidx.compose.runtime.remember { androidx.compose.runtime.mutableStateOf<String?>(null) }
    LaunchedEffect(w.pythonPath, w.python) {
        found = withContext(Dispatchers.IO) {
            WorldPython.find(w.pythonPath)?.version ?: "No Python 3 found"
        }
    }
    SettingRow(
        "Python in Ai World",
        "JavaScript always runs there, shut away from your files and the network. Python runs as you, with your permissions: " +
            "allow it only if you are happy for $name's code to run on this computer. ${found.orEmpty()}",
        onToggle = { neue.update { it.copy(world = it.world.copy(python = !it.world.python)) } },
    ) {
        Toggle(w.python, { on -> neue.update { it.copy(world = it.world.copy(python = on)) } })
    }
    if (w.python) {
        var path by androidx.compose.runtime.remember(w.pythonPath) { androidx.compose.runtime.mutableStateOf(w.pythonPath) }
        SettingRow("Python to run", "Blank finds one on the PATH (python3, python, py -3); or the full path to a Python 3.") {
            Field(path, { path = it.take(400) }, Modifier.width(280.dp), placeholder = "On the PATH", onSubmit = { neue.update { it.copy(world = it.world.copy(pythonPath = path.trim())) } })
        }
    }
}

/**
 * Backups (1.0.69, kai: "I have a lot of progress in my current version … how do we account for that?"):
 * the last one and why it was made, Back up now, Export, and Restore from the list or a file.
 */
@Composable
private fun BackupsSection(b: BackupCenter) {
    val list = androidx.compose.runtime.remember(b.revision) { b.list() }
    var choosing by androidx.compose.runtime.remember { androidx.compose.runtime.mutableStateOf(false) }
    val last = list.firstOrNull()
    SettingRow(
        "Backups",
        (last?.let { "Last: ${com.kaiharimoto.neue.backup.BackupCenter.date(it.manifest.at)} · ${it.manifest.reason.lowercase()}. " } ?: "None yet. ") +
            "One is made by itself the first time a new version opens, before it changes anything, and once a week; the last ten are kept. " +
            "Each holds your decks, webs, Prep, settings, Ai's notes and your own pictures.",
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Action(b.working ?: "Back up now", b::backUpNow, enabled = b.working == null, reason = "Working")
            Action("Export", b::export, enabled = b.working == null, reason = "Working")
            Action("Restore", { choosing = true }, enabled = b.working == null, reason = "Working")
        }
    }
    if (choosing) OverSettings {
        NuDialog(
            title = "Restore a backup",
            onDismiss = { choosing = false },
            width = 560.dp,
            description = b.restores,
            footer = {
                Action("Cancel", { choosing = false })
                Action("From a file", { choosing = false; b.restoreFromFile() }, opens = true)
            },
        ) {
            // The backups a row each, together: a list is one part (§6.13). Each its date, what it holds quiet, and Restore.
            Column {
                if (list.isEmpty()) Words("No backups on this device yet.", quiet = true)
                list.forEach { e ->
                    Row(
                        Modifier.fillMaxWidth().padding(vertical = NuGrid.unit),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 3),
                    ) {
                        Column(Modifier.weight(1f)) {
                            Words(BackupCenter.date(e.manifest.at), medium = true)
                            Words("${e.manifest.reason} · ${e.manifest.decks} decks · v${e.manifest.version}".trim(), quiet = true)
                        }
                        Action("Restore", { choosing = false; b.restore(e) }, opens = true)
                    }
                }
            }
        }
    }
}

/**
 * A setting: its label and help beside its control. A switch's row is one target on a
 * tablet (touch swarm, rec 27, [onToggle]): the words beside a 36×18 track were dead.
 */
/** Heavy Swarm's rows while it is on (X.1): a unit on the open deck, started by hand, and the advisor's journal. */
@Composable
private fun SwarmRows(ai: AiState) {
    val h = ai.h
    val swarm = h.swarm
    val deck = h.builder.deckId
    SettingRow("Study a line", "One unit studies a line of the open deck: it drafts, runs each line on the engine, and the advisor keeps or undoes the draft after the app's gates. Nothing reaches the playbook before the advisor's Keep.") {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Action("Start", { if (deck != null) swarm.studyLine(deck, "") }, enabled = deck != null, reason = "Open a saved deck first")
            if (swarm.lastUnit.isNotBlank()) Words(swarm.lastUnit)
        }
    }
    // X.2: a campaign on the open deck — started only by the person's click on the start card.
    // Read and folded off the frame thread (the X.2 review): a long log is never folded while the page draws.
    val rev = swarm.campaigns.revision to swarm.revision
    val shown by produceState(emptyList<Triple<Campaign, CampaignView, String>>(), rev) {
        value = withContext(Dispatchers.IO) {
            swarm.campaigns.all().map { c ->
                val v = swarm.campaigns.view(c.id)
                Triple(c, v, Rests.page(v.state, ForReview.held(swarm.draftsOf(c.id)), swarm.campaigns.log(c.id)))
            }.filter { it.second.state != Campaign.STOPPED }
        }
    }
    val running = shown.map { it.first }
    SettingRow("Campaigns", "A campaign studies a deck until you stop it, through restarts and a provider running out, keeping its lanes full of units. Its spending only warns past your line.") {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            shown.forEach { (c, v, review) ->
                Words("${c.name}: ${v.state} · ${v.running.size} running · ${v.ended.size} ended · ${WarnLine.words(WarnLine.read(v, swarm.campaigns.day(System.currentTimeMillis()), c.warnAt))}")
                if (review.isNotEmpty()) Words(review)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (v.state == Campaign.RUNNING) Action("Pause", { swarm.campaigns.pause(c.id) })
                    else Action("Go on", { swarm.campaigns.resume(c.id) })
                    Action("Stop", { swarm.campaigns.stop(c.id) })
                }
            }
            if (deck != null && running.none { it.deck == deck }) {
                Action("Start one on this deck", { swarm.startDeck = deck }, goes = true)
            }
        }
    }
    SettingRow("Keep the computer awake", "While a campaign runs, the computer is asked not to sleep; the display may. A closed laptop lid still sleeps on most computers.") {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Toggle(ai.prefs.swarmKeepAwake, { on ->
                h.neue.update { it.copy(ai = it.ai.copy(swarmKeepAwake = on)) }
                swarm.campaigns.keepAwakeChanged(on)
            })
            swarm.campaigns.awakeWhy?.let { Words(it) }
        }
    }
    SettingRow("Start when you log in", "The app opens when you log in to this computer, so a running campaign is taken up.") {
        Toggle(ai.prefs.swarmLoginStart, { on -> swarm.campaigns.setLoginStart(on) { why -> swarm.lastUnit = why } })
    }
    SettingRow("The advisor's journal", "Every decision the advisor and the gates made, with why: undo a Keep, or keep what it undid.") {
        Action("Open", { swarm.journalOpen = true }, goes = true)
    }
}

/**
 * One setting: its label and its help in the first three modules, the control beside them (under them on a phone). The help
 * is never cut: it says what to type, click or paste, and a cut line hid the end of an instruction (slice 9, The Lounge).
 */
@Composable
private fun SettingRow(
    label: String,
    help: String,
    onToggle: (() -> Unit)? = null,
    detail: String? = null,
    control: @Composable () -> Unit,
) {
    val whole = onToggle != null && LocalTouchFirst.current
    BoxWithConstraints(Modifier.fillMaxWidth().settingsRowAnchor(label)) {
    // Narrow (a phone, v1.3.5), the label and its help stand over the control rather than
    // in a 260 column beside it, which left the control a sliver.
    val stacked = maxWidth < 600.dp
    val row = Modifier.fillMaxWidth()
        .let { if (whole) it.defaultMinSize(minHeight = TouchMetrics.SETTING_ROW.dp).muClickable(onClick = onToggle!!).cursorPointer(showsWords = true) else it }
        // No rule between settings (board `03-settings`): a line of space, and the label's column, set them apart.
        .padding(vertical = NuGrid.unit * 2)
    if (stacked) {
        Column(row, verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Column {
                Words(label)
                Words(help, quiet = true)
                if (detail != null) Label(detail, Modifier.padding(top = 8.dp), maxLines = Int.MAX_VALUE)
            }
            Box(Modifier.fillMaxWidth()) { control() }
        }
    } else {
        Row(
            row,
            // The control on its label's line (board `03-settings`), its help under the label alone.
            verticalAlignment = Alignment.Top,
            horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter),
        ) {
            // Three modules for the label and its help, the control on the fourth (board `03-settings`).
            Column(Modifier.width(NuGrid.span(3))) {
                Words(label)
                Words(help, quiet = true)
                if (detail != null) Label(detail, Modifier.padding(top = 8.dp), maxLines = Int.MAX_VALUE)
            }
            Box(Modifier.weight(1f)) { control() }
        }
    }
    }
}

/** A long job in words and a figure (NEUE-UI §6.15): `Downloading  48%` while it moves, `Downloaded  48%` while it waits. */
@Composable
private fun Bar(figure: String, running: Boolean = true) {
    Working(if (running) "Downloading" else "Downloaded", figure)
}

/** A provider's word for how hard a model thinks, in sentence case; "" is the model's own default. */
private fun effortWords(e: String): String = when (e) {
    "" -> "Default"
    "none" -> "None"
    "minimal" -> "Minimal"
    "low" -> "Low"
    "medium" -> "Medium"
    "high" -> "High"
    "xhigh" -> "Extra high"
    "max" -> "Max"
    else -> e
}

/** When a check was made, as this device's clock reads it: `12:04`. */
private fun checkedClock(epochMs: Long): String =
    java.time.Instant.ofEpochMilli(epochMs).atZone(java.time.ZoneId.systemDefault()).toLocalTime()
        .format(java.time.format.DateTimeFormatter.ofPattern("HH:mm"))

/** A chord as this machine writes it, for the settings' own sentences. */
private fun chord(action: DeskAction): String =
    DeskShortcuts.chordFor(action)
        ?.let(DeskShortcuts::kbd).orEmpty()

/**
 * One kind of agent's route, by hand (the routes editor, 2026-12; O.3c's later slice): its connection (the panel's, or one
 * of the person's), its model — the connection's own, the newest of a family, or one pinned by id — and how hard it thinks.
 * What it resolves to is said when a run starts, never guessed here.
 */
/** Seminars (kai, 2026-12), the desk's: the list, their language, the speech model they are written out with, and the sound. */
@Composable
private fun SeminarSettings(ai: AiState, neue: NeueState) {
    val prefs = neue.prefs.ai.seminar
    val record = chord(DeskAction.SEMINAR_RECORD).ifEmpty { "the palette" }
    val mark = chord(DeskAction.SEMINAR_MARK).ifEmpty { "Mark on its bar" }
    SettingRow(
        "Seminars",
        "Talk through a deck and play it while the app records what you do and say, for ${ai.name} to learn from. $record records or " +
            "stops; $mark marks a moment that matters. The text travels with your decks; the sound stays on this computer.",
    ) {
        Action("Your seminars", { ai.h.seminars.listOpen = true }, goes = true)
    }
    SettingRow("Seminar speech model", "What writes your seminars out, on this computer: the same model as ${ai.name}'s voice.") {
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) { VoiceModelChoice(ai) }
    }
    val anyLanguage = ai.voiceModel == VoiceModel.BASE
    SettingRow(
        "Seminar language",
        if (anyLanguage) "The language you speak in your seminars. Auto lets the model tell." else "The English models hear English; choose Any language above for another.",
    ) {
        Choice.menu(
            if (anyLanguage) prefs.language else "en",
            SEMINAR_LANGUAGES.keys.toList(),
            { SEMINAR_LANGUAGES[it] ?: it },
            { v -> if (anyLanguage) neue.update { it.copy(ai = it.ai.copy(seminar = it.ai.seminar.copy(language = v))) } },
        )
    }
    SettingRow(
        "Keep a seminar's sound",
        "On, the sound stays on this computer after it is written out, so it can be written out again. Off, it is deleted once written out. Either way it never leaves this computer.",
        onToggle = { neue.update { it.copy(ai = it.ai.copy(seminar = it.ai.seminar.copy(keepAudio = !it.ai.seminar.keepAudio))) } },
    ) {
        Toggle(prefs.keepAudio, { on -> neue.update { it.copy(ai = it.ai.copy(seminar = it.ai.seminar.copy(keepAudio = on))) } })
    }
}

/** The languages a seminar may be spoken in, by Whisper's code; "" lets the model tell. */
private val SEMINAR_LANGUAGES = linkedMapOf(
    "" to "Auto", "en" to "English", "ja" to "Japanese", "es" to "Spanish", "fr" to "French", "de" to "German", "it" to "Italian",
    "pt" to "Portuguese", "ko" to "Korean", "zh" to "Chinese", "nl" to "Dutch", "pl" to "Polish",
)

package com.kaiharimoto.neue.world.desk

import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.world.desk.Anchor
import com.kaiharimoto.mastertool.core.world.desk.AppRef
import com.kaiharimoto.mastertool.core.world.desk.DeskRect
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Glyph
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.holdOver
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.theme.NuGrid
import kotlin.math.abs
import kotlin.math.roundToInt

/*
 * The World on a phone (`docs/world/DESKTOP.md` §2.5): no windows. One app fills the page; above Neue's tabs a 48 dp
 * dock — Apps (the launcher, full screen), Switch with the count of open apps, and the status (Stop while something runs,
 * or the notices' count). A swipe up on the dock opens the launcher, a sideways swipe steps through the open apps. The
 * switcher lists them in words, never live pictures. Neue's `PhoneBar` carries the app's name, and its face is the
 * avatar's home (§5.6). Measured to 360 dp: the dock is three cells of words, Medium for the one that is open (NEUE-UI
 * §6.5), on the page's own ground with no rule.
 */

/** The phone's dock. */
private val DOCK = 48.dp

/** The app on screen, if any: the one in front, else none (the launcher stands in). */
internal fun phoneApp(h: NeueHolders): AppRef? {
    val d = h.world.desk.desk
    return d.front?.let { f -> d.window(f)?.takeIf { !it.minimised }?.ref }
}

@Composable
internal fun WorldPhone(h: NeueHolders) {
    val desk = h.world.desk
    val density = LocalDensity.current.density
    val app = phoneApp(h)
    Box(
        Modifier
            .fillMaxSize()
            .onGloballyPositioned {
                desk.origin = it.positionInWindow()
                desk.density = density
                desk.avatar.bounds = com.kaiharimoto.mastertool.core.world.desk.DeskRect(0.0, 0.0, (it.size.width / density).toDouble(), (it.size.height / density).toDouble())
                // Home is the face in Neue's bar, just over the page's right end (§5.6).
                val w = it.size.width / density
                desk.avatar.report(null, Anchor.HOME, DeskRect(w - 78.0, -38.0, 28.0, 28.0))
            },
    ) {
        Column(Modifier.fillMaxSize()) {
            Box(Modifier.weight(1f).fillMaxWidth()) {
                when {
                    desk.phoneSwitcher -> PhoneSwitcher(h)
                    desk.launcherOpen || app == null -> LauncherContent(h, phone = true) { desk.launcherOpen = false }
                    else -> key(app.key) {
                        // The app off screen leaves no targets behind: the avatar finds it on the Switch cell.
                        androidx.compose.runtime.DisposableEffect(app.key) { onDispose { desk.avatar.forget(app.key) } }
                        Box(
                            Modifier
                                .fillMaxSize()
                                .onAnyPress(app.key) { desk.touched() }
                                .deskTarget(h, app.key, Anchor.BODY),
                        ) {
                            // The app's title is Neue's bar; its top strip stands for it to the avatar.
                            Box(Modifier.fillMaxWidth().height(32.dp).deskTarget(h, app.key, Anchor.TITLE))
                            DeskApps.Content(h, app, Modifier.fillMaxSize(), phone = true)
                        }
                    }
                }
            }
            Dock(h)
        }
        desk.notices.toast?.let { t ->
            PhoneToast(h, t)
        }
        if (desk.trayOpen) Tray(h, DOCK)
        DeskDialogs(h)
        DeskAvatarLayer(h, desk.avatar, DeskAvatarState.PHONE_SIZE.dp)
    }
}

/** The bar's title on a phone (§2.5): the app's name where `08 World` stood, or the world's on the launcher. */
@Composable
fun RowScope.WorldPhoneTitle(h: NeueHolders) {
    val desk = h.world.desk
    val app = phoneApp(h)?.takeIf { !desk.launcherOpen && !desk.phoneSwitcher }
    if (app != null) {
        Title(desk.title(app.key))
    } else {
        Label("08", quiet = true)
        Title(if (desk.phoneSwitcher) "Open apps" else h.world.open?.title ?: "World")
    }
}

/** Whether the bar's face is home now: not while the avatar is down in the app on screen (§5.6). */
fun worldFaceHome(h: NeueHolders): Boolean {
    val a = h.world.desk.avatar
    return a.asleep || !h.neue.prefs.world.avatar || a.at == null || a.at != phoneApp(h)?.key
}

@Composable
private fun Dock(h: NeueHolders) {
    val desk = h.world.desk
    val open = desk.desk.windows.size
    val app = phoneApp(h)
    val aiElsewhere = desk.desk.working && desk.avatar.at != null && desk.avatar.at != app?.key && !desk.avatar.asleep
    Row(
        Modifier
            .fillMaxWidth()
            .height(DOCK)
            .dockSwipes(h),
    ) {
        DockCell(caption = "Apps", active = desk.launcherOpen, onClick = {
            desk.touched()
            desk.phoneSwitcher = false
            desk.launcherOpen = !desk.launcherOpen
        }) { on ->
            Words("Apps", medium = on, maxLines = 1)
        }
        DockCell(
            caption = "Switch",
            active = desk.phoneSwitcher,
            modifier = Modifier.onGloballyPositioned { coords ->
                // Ai working in another app sits here (§5.6): every open app's cell is this one.
                desk.desk.windows.forEach { w -> desk.report(w.app, Anchor.CELL, coords) }
            },
            onClick = {
                desk.touched()
                desk.launcherOpen = false
                val at = desk.avatar.at
                if (aiElsewhere && at != null) AppRef.parse(at)?.let(desk::open) else desk.phoneSwitcher = !desk.phoneSwitcher
            },
        ) { on ->
            if (aiElsewhere) {
                Words("Ai · ${desk.title(desk.avatar.at.orEmpty())}", medium = on, maxLines = 1)
            } else {
                // A count to notice is a figure in Medium after its word (NEUE-UI §6.18).
                Words("Switch", medium = on, maxLines = 1)
                Words("$open", medium = true, maxLines = 1)
            }
        }
        val running = h.world.running
        DockCell(caption = if (running != null) "Stop" else "Notices", active = running == null && desk.trayOpen, onClick = {
            if (running != null) h.world.stop() else desk.trayOpen = !desk.trayOpen
        }) { on ->
            if (running != null) {
                Words("Stop", maxLines = 1)
            } else if (desk.notices.unread > 0) {
                Words("Notices", medium = on, maxLines = 1)
                Words("${desk.notices.unread}", medium = true, maxLines = 1)
            }
        }
    }
}

/** The dock's swipes (§9.3): up opens the launcher; sideways steps to the previous or next open app. */
private fun Modifier.dockSwipes(h: NeueHolders): Modifier = pointerInput(h) {
    var total = Offset.Zero
    detectDragGestures(
        onDragStart = { total = Offset.Zero },
        onDragEnd = {
            val desk = h.world.desk
            val far = 48.dp.toPx()
            when {
                -total.y > far && abs(total.y) > abs(total.x) -> {
                    desk.phoneSwitcher = false
                    desk.launcherOpen = true
                }
                abs(total.x) > far -> {
                    val order = desk.desk.windows.map { it.app }
                    if (order.isNotEmpty()) {
                        val now = order.indexOf(desk.desk.front).coerceAtLeast(0)
                        val next = order[((now + if (total.x < 0) 1 else -1) % order.size + order.size) % order.size]
                        AppRef.parse(next)?.let(desk::open)
                        desk.launcherOpen = false
                        desk.phoneSwitcher = false
                    }
                }
            }
        },
    ) { change, amount ->
        change.consume()
        total += amount
    }
}

/** A third of the dock: its words centred, the whole cell the press; [active] while what it opens is open. */
@Composable
private fun RowScope.DockCell(
    caption: String,
    active: Boolean = false,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
    content: @Composable RowScope.(on: Boolean) -> Unit,
) {
    Row(
        modifier
            .weight(1f)
            .fillMaxHeight()
            .cursorPointer(caption = caption)
            .muClickable(role = Role.Button, onClick = onClick),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
    ) { content(active) }
}

/** Every open app as a row in words, most recent first; a tap shows it, a swipe left or its ✕ closes it (§2.5). */
@Composable
private fun PhoneSwitcher(h: NeueHolders) {
    val desk = h.world.desk
    val rows = desk.desk.recent
    if (rows.isEmpty()) {
        Words("Nothing is open. Apps opens one.", Modifier.padding(16.dp), quiet = true)
    } else {
        LazyColumn(Modifier.fillMaxSize()) {
            items(rows, key = { it.app }) { w ->
                val ref = w.ref
                if (ref != null) SwitchRow(h, ref)
            }
            item { Words("Swipe a row left to close it.", Modifier.padding(16.dp), quiet = true) }
        }
    }
}

@Composable
private fun SwitchRow(h: NeueHolders, ref: AppRef) {
    val desk = h.world.desk
    var dx by remember { mutableFloatStateOf(0f) }
    // A row follows the finger as it swipes; rows stand apart by their own height, where a rule did (NEUE-UI §6.13).
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 72.dp)
            .offset { IntOffset(dx.coerceAtMost(0f).roundToInt(), 0) }
            .pointerInput(ref) {
                detectHorizontalDragGestures(
                    onDragEnd = {
                        if (dx < -96.dp.toPx()) desk.close(ref.key)
                        dx = 0f
                    },
                    onDragCancel = { dx = 0f },
                ) { change, amount ->
                    change.consume()
                    dx += amount
                }
            }
            .cursorPointer(caption = "Show")
            .muClickable {
                desk.phoneSwitcher = false
                desk.open(ref)
            }
            .padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(Modifier.weight(1f)) {
            Words(desk.title(ref.key), maxLines = 1)
            Words(DeskApps.summary(h, ref), quiet = true, maxLines = 1)
        }
        Glyph("×", { desk.close(ref.key) }, label = "Close")
    }
}

@Composable
private fun androidx.compose.foundation.layout.BoxScope.PhoneToast(h: NeueHolders, n: com.kaiharimoto.mastertool.core.world.desk.Notice) {
    val desk = h.world.desk
    androidx.compose.runtime.LaunchedEffect(n.id) {
        kotlinx.coroutines.delay(com.kaiharimoto.mastertool.core.world.desk.WorldNotices.TOAST_MS)
        desk.noticesNow { it.tick(WorldDeskState.now()) }
    }
    // A note on the ground (NEUE-UI §6.9), no edge: its kind in Label, its words, and its action in Medium.
    Row(
        Modifier
            .align(Alignment.BottomCenter)
            .padding(start = 12.dp, end = 12.dp, bottom = DOCK + 12.dp)
            .fillMaxWidth()
            .holdOver()
            .cursorPointer(caption = n.action)
            .muClickable { actOn(h, n) }
            .padding(horizontal = NuGrid.gutter, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(Modifier.weight(1f)) {
            if (n.text.isNotBlank()) {
                Label(n.title)
                Words(n.text, maxLines = 2)
            } else {
                Words(n.title, maxLines = 2)
            }
        }
        Words(n.action, medium = true, maxLines = 1)
    }
}

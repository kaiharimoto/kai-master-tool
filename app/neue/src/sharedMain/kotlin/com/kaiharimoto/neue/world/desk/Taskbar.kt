package com.kaiharimoto.neue.world.desk

import androidx.compose.ui.layout.boundsInParent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.world.WorldEvent
import com.kaiharimoto.mastertool.core.world.desk.Anchor
import com.kaiharimoto.mastertool.core.world.desk.AppRef
import com.kaiharimoto.mastertool.core.world.desk.AvatarStatus
import com.kaiharimoto.mastertool.core.world.desk.BuiltInApp
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.avatar.AiMark
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.MenuEntry
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.kit.onContextMenu
import com.kaiharimoto.neue.theme.LocalMuFonts
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.theme.widthOf
import com.kaiharimoto.neue.world.toggleFollow
import kotlinx.coroutines.delay
import java.text.SimpleDateFormat
import java.util.Date

/*
 * The taskbar (`docs/world/DESKTOP.md` §2.2; NEUE-UI §12: chrome, so Neue UI's): 44 dp on the desk (48 to a finger), on
 * the page's own ground with no rule over it — space parts it from the desktop. Left to right: Apps (the launcher), the
 * pinned apps and every open one by name, a space, the run under way with Stop, Notices, the clock, and Ai's cell — the
 * avatar's home, its line of status, and Follow and Skip while it works. An app's name is Medium in front, ink while it is
 * open and quiet when it is only pinned (§6.5); the icons stay the desktop's own.
 */

/** How tall the taskbar is. */
internal fun taskbarHeight(finger: Boolean): Dp = if (finger) 48.dp else 44.dp

internal fun kbd(action: DeskAction): String? = DeskShortcuts.chordFor(action)?.let(DeskShortcuts::kbd)

/** The `Alt` key of a built-in app, for its tips. */
private fun altKey(ref: AppRef): DeskAction? = when ((ref as? AppRef.BuiltIn)?.kind) {
    BuiltInApp.FILES -> DeskAction.WORLD_APP_FILES
    BuiltInApp.EDITOR -> DeskAction.WORLD_APP_EDITOR
    BuiltInApp.TERMINAL -> DeskAction.WORLD_APP_TERMINAL
    BuiltInApp.BROWSER -> DeskAction.WORLD_APP_BROWSER
    BuiltInApp.THOUGHTS -> DeskAction.WORLD_APP_THOUGHTS
    BuiltInApp.INSTRUMENTS -> DeskAction.WORLD_APP_INSTRUMENTS
    BuiltInApp.LIBRARY -> DeskAction.WORLD_APP_LIBRARY
    BuiltInApp.EFFECTS -> DeskAction.WORLD_APP_EFFECTS
    null -> null
}

@Composable
internal fun Taskbar(h: NeueHolders, finger: Boolean) {
    val desk = h.world.desk
    val d = desk.desk
    val tall = taskbarHeight(finger)
    // The pinned apps, then every open app that is not pinned, in the order opened (§2.2).
    val pins = desk.pinned()
    val open = d.windows.map { it.app }
    val cells = remember(pins, desk.opening, open) {
        (pins + desk.opening.filter { it in open } + open.filter { it !in desk.opening }).distinct()
    }
    Row(
        Modifier
            .fillMaxWidth()
            .height(tall)
            .padding(start = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // The launcher: it opens over the desktop, so it asks first (…).
        Tip("Apps and worlds", kbd = kbd(DeskAction.WORLD_LAUNCHER), above = true) {
            Action("Apps", { desk.touched(); desk.launcherOpen = !desk.launcherOpen }, opens = true, caption = if (desk.launcherOpen) "Close the launcher" else "Open the launcher")
        }
        Spacer(Modifier.size(16.dp))
        cells.forEach { key ->
            val ref = AppRef.parse(key)
            if (ref != null) androidx.compose.runtime.key(key) { AppCell(h, ref, tall) }
        }
        Spacer(Modifier.weight(1f))
        h.world.running?.let { RunStatus(h, it) }
        if (desk.notices.tray.isNotEmpty()) NoticesPart(h)
        Part { Clock(h) }
        if (h.neue.prefs.ai.enabled) AiCell(h)
    }
}

/**
 * An app on the taskbar, by name (§2.2): Medium in front, ink while its window is open (shown or minimised), quiet when it
 * is only pinned. Each name keeps its Medium width, so the bar never shifts as the front window changes.
 */
@Composable
private fun AppCell(h: NeueHolders, ref: AppRef, tall: Dp) {
    val desk = h.world.desk
    val d = desk.desk
    val key = ref.key
    val w = d.window(key)
    val front = d.front == key && w != null && !w.minimised
    val at = remember { arrayOf(Offset.Zero) }
    val context = DeskApps.context(h, ref)
    val title = desk.title(key)
    val tip = title + (context?.let { " · $it" }.orEmpty())
    val f = LocalMuFonts.current
    Tip(tip, kbd = altKey(ref)?.let(::kbd), above = true) {
        Box(
            Modifier
                .height(tall)
                .onGloballyPositioned { at[0] = it.positionInWindow() }
                .deskTarget(h, key, Anchor.CELL)
                .onContextMenu { local -> h.neue.menu = MenuSpec(at[0] + local, cellMenu(h, ref)) }
                .deskPointer(key, onMiddle = { desk.close(key) })
                .cursorPointer(caption = if (front) "Minimise" else "Open", label = title, showsWords = true)
                .muClickable(role = Role.Button) { desk.toggle(ref) }
                .padding(horizontal = 8.dp),
            contentAlignment = Alignment.Center,
        ) {
            Words(
                title,
                Modifier.widthIn(min = NuType.widthOf(title, NuType.textMedium(f)).coerceAtMost(NAME_MAX), max = NAME_MAX),
                medium = front,
                quiet = w == null,
                maxLines = 1,
            )
        }
    }
}

/** The widest an app's name stands on the taskbar; a longer one ends in `…` and is whole in its tip. */
private val NAME_MAX = 160.dp

private fun cellMenu(h: NeueHolders, ref: AppRef): List<MenuEntry> {
    val desk = h.world.desk
    val key = ref.key
    val pinned = key in desk.pinned()
    val aiOpened = desk.desk.windows.filter { it.by == WorldEvent.AI && !it.kept }
    return listOf(
        MenuEntry(if (desk.desk.isOpen(key)) "Bring forward" else "Open") { desk.open(ref) },
        MenuEntry(if (pinned) "Unpin" else "Pin", hint = "To the taskbar") { pin(h, key, !pinned) },
        MenuEntry("Close", enabled = desk.desk.isOpen(key), reason = "Not open", separatorBefore = true) { desk.close(key) },
        MenuEntry("Close Ai's windows", enabled = aiOpened.isNotEmpty(), reason = "Ai has none open") { aiOpened.forEach { desk.close(it.app) } },
    )
}

/** Pins [key] to this device's taskbar, or unpins it (`WorldPrefs.pinned`). */
internal fun pin(h: NeueHolders, key: String, on: Boolean) {
    h.neue.update { p ->
        val now = p.world.pinned
        p.copy(world = p.world.copy(pinned = if (on) (now + key).distinct() else now - key))
    }
}

/** A part of the taskbar's right end: a gutter of space before it, where a hairline stood. */
@Composable
private fun RowScope.Part(modifier: Modifier = Modifier, content: @Composable RowScope.() -> Unit) {
    Row(
        modifier
            .fillMaxHeight()
            .padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        content = content,
    )
}

/** What runs, and for how long, with Stop (§2.2). A click on the name opens the Terminal. */
@Composable
private fun RowScope.RunStatus(h: NeueHolders, label: String) {
    val world = h.world
    var since by remember(label) { mutableLongStateOf(System.currentTimeMillis()) }
    var now by remember(label) { mutableLongStateOf(since) }
    LaunchedEffect(label) {
        // not ambient: a World run's time in tenths of a second, real content, while the run is shown
        while (true) {
            delay(100)
            now = System.currentTimeMillis()
        }
    }
    Part {
        // Busy in words and a figure (NEUE-UI §6.15): the file running and its seconds.
        Row(
            Modifier
                .cursorPointer(caption = "Terminal")
                .muClickable { world.desk.open(BuiltInApp.TERMINAL.ref) },
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Label(label.substringAfterLast('/'), Modifier.widthIn(max = 180.dp))
            Words("${(now - since) / 1000}.${((now - since) % 1000) / 100} s", maxLines = 1)
        }
        Tip("Stop the run", kbd = kbd(DeskAction.WORLD_STOP), above = true) {
            Action("Stop", { world.stop() })
        }
    }
}

@Composable
private fun RowScope.NoticesPart(h: NeueHolders) {
    val desk = h.world.desk
    val unread = desk.notices.unread
    Part(
        Modifier
            .onGloballyPositioned { c ->
                val bar = c.parentLayoutCoordinates ?: return@onGloballyPositioned
                desk.trayEdge.floatValue = bar.size.width - c.boundsInParent().right
            }
            .cursorPointer(caption = if (desk.trayOpen) "Close the notices" else "Notices")
            .muClickable(role = Role.Button) {
                desk.trayOpen = !desk.trayOpen
                if (desk.trayOpen) desk.noticesNow { it.readAll() }
            },
    ) {
        // A count to notice is a figure in Medium after its word (NEUE-UI §6.18).
        Words("Notices", quiet = unread == 0, maxLines = 1)
        if (unread > 0) Words("$unread", medium = true, maxLines = 1)
    }
}

private val CLOCK = SimpleDateFormat("HH:mm")

/**
 * The taskbar's clock: [write] the time as each minute turns, or each second while a turn's time is shown ([perSecond]). Real
 * content, and kept at rest: rest begins when the window loses focus, and World is watched from beside it while Ai works, so
 * a clock that held would stop in front of the person. One frame a minute at rest, allowed by name for the World pages in
 * tools/budgets.json (`restFramesPerMinute`; world-waiting read one on 70381bbf's run 48007263378 when a minute turned in its
 * window). TaskbarClockTest.
 */
internal suspend fun taskbarClock(
    perSecond: Boolean,
    now: () -> Long = System::currentTimeMillis,
    sleep: suspend (Long) -> Unit = { delay(it) },
    write: (Long) -> Unit,
) {
    // not ambient: the taskbar's clock, real content, a step a minute (budgeted by name in tools/budgets.json)
    while (true) {
        val t = now()
        sleep(if (perSecond) 1_000 - t % 1_000 else 60_000 - t % 60_000)
        write(now())
    }
}

/** The time, and while Ai works, the turn's own: `07:48 · 0:42`. */
@Composable
private fun Clock(h: NeueHolders) {
    val desk = h.world.desk
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    val since = desk.turnSince
    LaunchedEffect(since) { taskbarClock(perSecond = since > 0) { now = it } }
    val turn = if (since > 0) ((now - since).coerceAtLeast(0) / 1000).let { s -> " · ${s / 60}:${(s % 60).toString().padStart(2, '0')}" } else ""
    Label(CLOCK.format(Date(now)) + turn, quiet = true)
}

/** Ai's cell (§2.2): its home, its line, and while it works Follow and Skip. */
@Composable
private fun RowScope.AiCell(h: NeueHolders) {
    val desk = h.world.desk
    val avatar = desk.avatar
    val at = remember { arrayOf(Offset.Zero) }
    val working = desk.desk.working
    val follow = h.neue.prefs.world.follow
    val shown = h.neue.prefs.world.avatar
    Part(
        Modifier
            .widthIn(min = 236.dp)
            .onGloballyPositioned { at[0] = it.positionInWindow() }
            .cursorPointer(caption = "Thoughts")
            .onContextMenu { local -> h.neue.menu = MenuSpec(at[0] + local, aiMenu(h)) }
            .muClickable { desk.open(BuiltInApp.THOUGHTS.ref) },
    ) {
        // Awake, the line says what the avatar's plate says (§5.7) — thinking, a run's end, a question — in the same words;
        // with the avatar kept home it is the only place that says it, and the face at home wears the work's face.
        val said = if (avatar.asleep) null else avatarStatus(h, avatar)
        Box(Modifier.size(28.dp).deskTarget(h, null, Anchor.HOME), contentAlignment = Alignment.Center) {
            // Home: the still mark asleep (no frame loop), or — the avatar off — the live face working at home.
            when {
                avatar.asleep -> AiMark(28.dp, name = h.ai.name)
                !shown -> com.kaiharimoto.neue.ai.avatar.AiAvatar(if (h.ai.handLine != null) h.ai.face else said?.expression ?: h.ai.face, 28.dp, pointer = { h.cursor.position }, name = h.ai.name)
                else -> Unit
            }
        }
        Words(said?.words(AvatarStatus.CAPTION_DESK)?.text ?: avatar.status, Modifier.widthIn(max = 240.dp), quiet = true, maxLines = 1)
        if (working) {
            Tip(if (follow) "Ai's window comes forward as it arrives" else "Nothing is raised for Ai; its cell carries it", kbd = kbd(DeskAction.WORLD_FOLLOW), above = true) {
                Action("Follow", { toggleFollow(h) }, toggled = follow)
            }
            Tip("Skip ahead: the typing and the hop finish at once", kbd = kbd(DeskAction.WORLD_SKIP), above = true) {
                Action("Skip", { h.world.skip() })
            }
        }
    }
}

private fun aiMenu(h: NeueHolders): List<MenuEntry> {
    val world = h.world
    val follow = h.neue.prefs.world.follow
    val shown = h.neue.prefs.world.avatar
    return listOf(
        MenuEntry("Thoughts", hint = "What it did and said") { world.desk.open(BuiltInApp.THOUGHTS.ref) },
        MenuEntry(if (follow) "Stop following" else "Follow", hint = "F") { toggleFollow(h) },
        MenuEntry("Skip ahead", hint = "Shift F", enabled = world.desk.desk.working, reason = "Ai is not working") { world.skip() },
        MenuEntry("Stop Ai", enabled = h.ai.running, reason = "Ai is not working") {
            world.stop()
            h.ai.stop()
        },
        MenuEntry(if (shown) "Keep Ai at home" else "Show Ai on the desktop", separatorBefore = true) {
            h.neue.update { it.copy(world = it.world.copy(avatar = !shown)) }
        },
    )
}

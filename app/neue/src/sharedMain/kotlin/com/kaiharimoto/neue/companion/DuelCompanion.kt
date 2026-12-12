package com.kaiharimoto.neue.companion

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.areAnyPressed
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.cursor.CursorIconBox
import com.kaiharimoto.neue.cursor.CursorLayer
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Ambient
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.OverlayLayer
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.byFinger
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.hold
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.kit.reportsTextFocus
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.theme.LocalMaterialGround
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.MaterialGround
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.theme.materialPointer
import com.kaiharimoto.neue.theme.rememberMaterialGround

internal enum class CompanionPage { MATCH, CARDS, NOTES, STANDBY }

/** The table and its notes are private to this device. The builder is never modified. */
@Composable
fun DuelCompanion(h: NeueHolders, modifier: Modifier = Modifier, close: () -> Unit) {
    var page by remember { mutableStateOf(CompanionPage.MATCH) }
    val reader = remember { CompanionCardReader() }
    val home: () -> Unit = { reader.minimize(); page = CompanionPage.MATCH }
    DisposableEffect(h) {
        h.neue.companionBack = {
            when {
                reader.minimize() -> true
                page == CompanionPage.MATCH -> false
                else -> { home(); true }
            }
        }
        onDispose {
            h.neue.companionBack = null
            h.neue.companionLook = null
            h.cursor.moved(null, false)
        }
    }

    val match = CompanionStore.match.collectAsState().value
    val standby = page == CompanionPage.STANDBY
    val look = if (standby) NuLook.DARK else match?.session?.look?.let { NuLook.of(it) } ?: Nu.colors.look
    androidx.compose.runtime.SideEffect { h.neue.companionLook = look }
    val material = look == NuLook.MATERIAL
    val ground = rememberMaterialGround()
    val focused = LocalWindowInfo.current.isWindowFocused
    NuTheme(look, high = Nu.colors.high) {
        CompositionLocalProvider(LocalMaterialGround provides if (material) ground else null) {
            CursorIconBox(
                h.cursor, modifier.fillMaxSize().hold().let { if (material) it.materialPointer(ground) else it }
                    .pointerInput(h) {
                        // Keep the family cursor, with no deck gestures or idle transitions on this screen.
                        awaitPointerEventScope {
                            while (true) {
                                val event = awaitPointerEvent(PointerEventPass.Initial)
                                Ambient.input()
                                val mouse = !h.neue.touchFirst && event.changes.none { it.byFinger }
                                val at = if (mouse && event.type != PointerEventType.Exit) event.changes.firstOrNull()?.position else null
                                h.cursor.moved(at, mouse && event.buttons.areAnyPressed)
                            }
                        }
                    },
            ) {
                if (material) MaterialGround(
                    ground, h.neue.prefs.material, h.neue.prefs.materialMotion && focused && !reader.showing,
                    Modifier.fillMaxSize(), shaderAllowed = Platform.groundShader, tilt = h.neue.phone,
                )
                if (match == null) {
                    Words("Opening match…", Modifier.align(Alignment.Center))
                } else {
                    when (page) {
                        CompanionPage.MATCH -> MatchBoard(match, { page = it }, close)
                        CompanionPage.CARDS -> CompanionDeck(h, match, reader, home)
                        CompanionPage.NOTES -> MatchNotes(match, home)
                        CompanionPage.STANDBY -> Standby(match.session.totals, home)
                    }
                }
                OverlayLayer(h.overlays)
                CursorLayer(h.cursor)
            }
        }
    }
}

/** No timer collector, feedback animation, sensor, or background service. A tap recalculates the clock. */
@Composable
private fun Standby(totals: LifeTotals, wake: () -> Unit) {
    Column(
        Modifier.fillMaxSize().cursorPointer(caption = "Return to match", label = "Return to match")
            .muClickable(role = Role.Button, onClick = wake),
        verticalArrangement = Arrangement.spacedBy(NuGrid.line, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(NuGrid.line * 2)) {
            for (who in Player.entries) Column {
                Label(who.label, quiet = true)
                Title(totals[who].toString(), quiet = true)
            }
        }
        Label("Tap to return", quiet = true)
    }
}

@Composable
private fun MatchNotes(match: MatchState, back: () -> Unit) {
    val notes = match.session.notes
    var clearing by remember { mutableStateOf(false) }
    var focused by remember { mutableStateOf(false) }
    Box(Modifier.fillMaxSize().imePadding(), contentAlignment = Alignment.TopCenter) {
        Column(Modifier.widthIn(max = NuGrid.span(6)).fillMaxSize().padding(horizontal = 16.dp)) {
            Row(Modifier.fillMaxWidth().heightIn(min = NuGrid.bar), verticalAlignment = Alignment.CenterVertically) {
                Action("Back", back, Modifier.flushStart())
                Words("Match notes", Modifier.weight(1f), medium = true)
                Action("Clear", { clearing = true }, opens = true, enabled = notes.isNotEmpty())
            }
            Words(match.problem ?: "Saved on this device. Notes stay between matches.", quiet = true)
            BasicTextField(
                value = notes,
                onValueChange = { words -> match.edit { it.copy(notes = words) } },
                modifier = Modifier.padding(vertical = 24.dp).weight(1f).fillMaxWidth()
                    .semantics { contentDescription = "Match notes" }
                    .cursor(CursorMode.TEXT, singleLine = false, focused = focused)
                    .reportsTextFocus().onFocusChanged { focused = it.isFocused },
                textStyle = NuType.text(LocalNuFonts.current).copy(color = Nu.colors.ink),
                cursorBrush = SolidColor(Nu.colors.caret),
                keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
                decorationBox = { inner ->
                    Box(Modifier.fillMaxSize()) {
                        if (notes.isEmpty()) Words("Write a note…", quiet = true)
                        inner()
                    }
                },
            )
        }
        if (clearing) NuDialog(
            "Clear match notes?", { clearing = false },
            description = "This removes all notes from this device. Your timer and life points stay as they are.",
            footer = {
                Action("Cancel", { clearing = false })
                Action("Clear notes", {
                    match.edit { it.copy(notes = "") }
                    clearing = false
                }, primary = true)
            },
        ) {}
    }
}

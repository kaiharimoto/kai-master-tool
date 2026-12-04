package com.kaiharimoto.neue.operator

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.ai.avatar.AiMark
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.MenuEntry
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.kit.Micro
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.theme.Mu
import kotlinx.coroutines.delay

/**
 * The bar's **Claude** (`K.md` §2 law 6): while a call came in the last two minutes, the word and the Ai mark beside it, so
 * kai always sees that Claude is at the desk. Its menu: the last calls, and Disconnect, which turns the switch off. Nothing
 * ticks while it is away: one wait for the two minutes to pass.
 */
@Composable
fun OperatorBadge(h: NeueHolders) {
    if (!OperatorPlatform.available) return
    val op = h.operator
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(op.lastAt) {
        now = System.currentTimeMillis()
        val left = op.lastAt + OperatorCenter.CONNECTED_MS - now
        if (left > 0) {
            delay(left + 50)
            now = System.currentTimeMillis()
        }
    }
    if (!op.prefs.on || !op.connected(now)) return
    var at by remember { mutableStateOf(Offset.Zero) }
    val c = Mu.colors
    Row(
        Modifier
            .height(28.dp)
            .onGloballyPositioned { at = it.positionInWindow() + Offset(0f, it.size.height.toFloat()) }
            .cursorPointer(caption = "What Claude did", label = "Claude is at your desk")
            .muClickable { h.neue.menu = MenuSpec(at, menu(h)) }
            .padding(horizontal = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        AiMark(16.dp, name = "Claude")
        Micro("Claude", color = c.ink)
    }
}

private fun menu(h: NeueHolders): List<MenuEntry> {
    val op = h.operator
    return buildList {
        add(MenuEntry("Claude at your desk"))
        op.calls.take(6).forEach { call -> add(MenuEntry(callLine(call).take(72), onClick = { h.neue.go(Page.SETTINGS) })) }
        add(MenuEntry("Everything Claude did", separatorBefore = true, onClick = { h.neue.go(Page.SETTINGS) }))
        add(MenuEntry("Disconnect", hint = "Turns it off", danger = true, onClick = { op.disconnect() }))
    }
}

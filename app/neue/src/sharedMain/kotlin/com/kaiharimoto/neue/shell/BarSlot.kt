package com.kaiharimoto.neue.shell

import androidx.compose.foundation.layout.RowScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInWindow

/**
 * What a page puts in the window's one bar (NEUE-UI §7): its subject, in Title, from the deck's pane edge, and its actions
 * on the right. A page says them where it is written ([PageHeader][com.kaiharimoto.neue.pages.PageHeader] does), and the
 * bar draws them, so the page's first line starts directly under the bar.
 *
 * Two pages are composed at once while one fades into the other, so every claim is kept by its order of arrival and the
 * newest one alive is drawn: the page arriving wins, and the page leaving never takes the bar back by recomposing.
 */
class BarSlot {
    /**
     * The page's [subject] in Title, a [detail] in Label after it (`Stored on this computer · v1.2`), what stands [after] it
     * (Prep's tabs, board `08-prep`), and its [actions] on the right.
     */
    class Claim(
        val subject: String?,
        val actions: (@Composable RowScope.() -> Unit)?,
        val detail: String? = null,
        val after: (@Composable RowScope.() -> Unit)? = null,
    )

    private val claims = mutableStateMapOf<Int, Claim>()
    private var serial = 0

    /** Where the page's subject starts, in the window's pixels; 0 when the page says nothing (the default edge). */
    var edgePx by mutableFloatStateOf(0f)

    internal fun next(): Int = ++serial

    internal fun put(id: Int, claim: Claim) {
        claims[id] = claim
    }

    internal fun drop(id: Int) {
        claims.remove(id)
    }

    /** The newest claim alive, or null: then the page has its own bar items, or none. */
    val shown: Claim? get() = claims.keys.maxOrNull()?.let { claims[it] }
}

/** The bar's slot, provided by the shell; null where no shell draws a bar (a page drawn alone, the studio's kit). */
val LocalBarSlot = staticCompositionLocalOf<BarSlot?> { null }

/**
 * Puts [subject] and [actions] in the window's bar while this is composed. False when there is no bar to put them in, and
 * the caller draws them itself.
 */
@Composable
fun barClaim(
    subject: String?,
    actions: (@Composable RowScope.() -> Unit)?,
    detail: String? = null,
    after: (@Composable RowScope.() -> Unit)? = null,
): Boolean {
    val slot = LocalBarSlot.current ?: return false
    val id = remember(slot) { slot.next() }
    SideEffect { slot.put(id, BarSlot.Claim(subject, actions, detail, after)) }
    DisposableEffect(slot, id) { onDispose { slot.drop(id) } }
    return true
}

/**
 * The left edge the page's subject stands on in the bar: the deck's pane on the builder. Read in the bar's layout, never in
 * composition, so the pane moving lays the bar out again and composes nothing; let go when the pane leaves.
 */
@Composable
fun Modifier.barEdge(): Modifier {
    val slot = LocalBarSlot.current ?: return this
    DisposableEffect(slot) { onDispose { slot.edgePx = 0f } }
    return onPlaced { slot.edgePx = it.positionInWindow().x }
}

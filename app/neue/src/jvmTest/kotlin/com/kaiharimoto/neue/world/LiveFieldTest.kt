package com.kaiharimoto.neue.world

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.world.WorldEvent
import com.kaiharimoto.mastertool.core.world.apps.AppManifest
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import com.kaiharimoto.neue.world.apps.AppWindow
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** A field of an app of Ai's that tells its app as it is typed in (`live`): every letter stays, and the app hears the last (B339). */
@OptIn(ExperimentalTestApi::class)
class LiveFieldTest {
    /** An app a moment slow to draw, with one such field; [makes] is what it makes of what it is told. */
    private fun app(makes: String) = """
        function init() { return { told: '' }; }
        function view(s) {
          // Long calls, not many: a loop that only looks at the clock is past an app's steps on a fast machine.
          var long = new Array(200001).join('x'), t = Date.now(); while (Date.now() - t < 60) JSON.stringify(long);
          return ui.col([ui.input({ id: 'told', label: 'Told', value: s.told, live: true })]);
        }
        function on(s, e) { s.told = $makes; return s; }
    """.trimIndent()

    private fun typed(words: String, makes: String): Pair<String, String> {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
        var said = ""
        var told = ""
        try {
            val h: NeueHolders = TestHolders.make(scope)
            val apps = h.world.apps
            runBlocking {
                withContext(Dispatchers.Main) {
                    h.world.create("Apps", null)
                    apps.make(AppManifest("live", name = "Live", kind = "tracker"), app(makes), WorldEvent.AI).getOrThrow()
                }
            }
            runComposeUiTest {
                setContent { NuTheme(NuLook.LIGHT) { Box(Modifier.size(600.dp, 400.dp)) { AppWindow(h, "live") } } }
                val host = apps.host("live")
                waitUntil(timeoutMillis = 20_000) { host.tree != null }
                val field = onNode(hasSetTextAction())
                for (letter in words) {
                    field.performTextInput(letter.toString())
                    // As fast as a person types; the app answers in the middle of it.
                    val on = System.currentTimeMillis() + 40
                    waitUntil(timeoutMillis = 5_000) { System.currentTimeMillis() >= on }
                }
                waitUntil(timeoutMillis = 20_000) { host.idle }
                Thread.sleep(300)
                waitUntil(timeoutMillis = 20_000) { host.idle }
                waitForIdle()
                said = field.fetchSemanticsNode().config.getOrNull(SemanticsProperties.EditableText)?.text.orEmpty()
                told = host.state
            }
        } finally {
            scope.cancel()
        }
        return said to told
    }

    @Test
    fun quickTypingKeepsEveryLetterAndTheAppHearsTheLast() {
        val (said, told) = typed("reed pond", "e.value")
        assertEquals("reed pond", said)
        assertTrue("\"reed pond\"" in told, told)
    }

    /** What the app makes of it is the field's once it has heard it all; and a field its app sets nothing of is left alone. */
    @Test
    fun theAppStillHasTheLastWordOnItsField() {
        assertEquals("REED", typed("reed", "e.value.toUpperCase()").first)
        assertEquals("reed", typed("reed", "''").first)
    }
}

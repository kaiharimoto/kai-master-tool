package com.kaiharimoto.neue

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.focus.FocusManager
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.runComposeUiTest
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.LocalTextFocus
import com.kaiharimoto.neue.kit.TextFocus
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * A text field's focus taken and let go is told to [TextFocus.trace], with the app's own frames that moved it (the tablet
 * walk of d396821, 2026-12-09: the pool's search let go by itself and nothing said who). The registry's count is unchanged.
 */
@OptIn(ExperimentalTestApi::class)
class TextFocusTraceTest {
    private fun whoLetsGo(focus: FocusManager) = focus.clearFocus()

    @Test
    fun aFocusLetGoNamesWhoLetItGo() = runComposeUiTest {
        val lines = mutableListOf<String>()
        val registry = TextFocus().also { it.trace = { line -> lines += line } }
        val field = FocusRequester()
        var manager: FocusManager? = null
        setContent {
            CompositionLocalProvider(LocalTextFocus provides registry) {
                manager = LocalFocusManager.current
                Field("", {}, focusRequester = field)
            }
        }
        runOnIdle { field.requestFocus() }
        waitForIdle()
        assertEquals(1, registry.count, "the field's focus was not counted")
        runOnIdle { whoLetsGo(manager!!) }
        waitForIdle()
        assertEquals(0, registry.count)
        assertTrue(lines.first().startsWith("text focus taken (focus moved), now 1"), lines.toString())
        val letGo = lines.last()
        assertTrue(letGo.startsWith("text focus let go (focus moved), now 0"), letGo)
        assertTrue("TextFocusTraceTest.whoLetsGo" in letGo, "the line did not name who let go: $letGo")
    }

    @Test
    fun noTraceBuildsNothing() {
        // The registry with no trace counts as before (the desk, the browser): nothing to tell, nothing built.
        val registry = TextFocus()
        assertEquals(null, registry.trace)
        assertEquals(false, registry.any)
    }
}

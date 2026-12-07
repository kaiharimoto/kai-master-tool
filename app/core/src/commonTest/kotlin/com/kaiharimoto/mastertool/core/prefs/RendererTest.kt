package com.kaiharimoto.mastertool.core.prefs

import com.kaiharimoto.mastertool.core.update.DesktopOs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class RendererTest {
    @Test
    fun automaticSetsNothingSoSkikoChooses() {
        DesktopOs.entries.forEach { assertTrue(Renderer.properties(Renderer.AUTO, it).isEmpty()) }
        assertEquals(Renderer.AUTO, NeuePreferences().renderer)
    }

    @Test
    fun eachChoiceIsSkikosRenderApi() {
        assertEquals(mapOf("skiko.renderApi" to "DIRECT3D"), Renderer.properties("direct3d", DesktopOs.WINDOWS))
        assertEquals(mapOf("skiko.renderApi" to "OPENGL"), Renderer.properties("opengl", DesktopOs.WINDOWS))
        assertEquals(mapOf("skiko.renderApi" to "SOFTWARE"), Renderer.properties(" Software ", DesktopOs.LINUX))
    }

    @Test
    fun aChoiceTheSystemCannotHaveIsLeftToSkiko() {
        // Direct3D outside Windows would make Skiko throw before the first window: it is never set there.
        assertTrue(Renderer.properties("direct3d", DesktopOs.MAC).isEmpty())
        assertTrue(Renderer.properties("direct3d", DesktopOs.LINUX).isEmpty())
        assertTrue(Renderer.properties("opengl", DesktopOs.MAC).isEmpty())
        assertTrue(Renderer.properties("vulkan", DesktopOs.WINDOWS).isEmpty())
        assertTrue(Renderer.properties("", DesktopOs.WINDOWS).isEmpty())
    }
}

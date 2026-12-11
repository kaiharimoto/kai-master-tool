package com.kaiharimoto.neue.pages

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.settings.SettingsTopic
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals

@OptIn(ExperimentalTestApi::class)
class SettingsNavigatorTest {
    @Test
    fun recoverySearchFocusesTheBackupRowWithoutRestoringAndBackReturnsToTheResult() = runComposeUiTest {
        var back: (() -> Unit)? = null
        var restores = 0
        val topics = setOf(SettingsTopic.DISPLAY, SettingsTopic.BACKUPS)
        setContent {
            NuTheme(NuLook.LIGHT) {
                SettingsNavigator(topics, registerBack = { back = it }) { topic ->
                    if (topic == SettingsTopic.BACKUPS) {
                        Column(Modifier.settingsRowAnchor("Backups")) {
                            Label("Backups")
                            Action("Restore", { restores++ })
                        }
                    }
                }
            }
        }

        val search = onNode(hasSetTextAction())
        search.performTextInput("recover")
        val result = onNode(hasText("Restore") and hasClickAction())
        result.performClick()
        waitForIdle()
        onNodeWithContentDescription("Backups", useUnmergedTree = true).assertIsFocused()
        runOnIdle {
            assertEquals(0, restores, "Opening a search result must not start a restore.")
            requireNotNull(back).invoke()
        }
        onNodeWithText("Search results").assertExists()
        assertEquals("recover", search.fetchSemanticsNode().config[SemanticsProperties.EditableText].text)
        result.assertIsFocused()
    }

    @Test
    fun compactTopicsOpenTheChosenDetailAndSearchOmitsAnUnavailableControl() = runComposeUiTest {
        val topics = setOf(SettingsTopic.DISPLAY, SettingsTopic.OFFLINE)
        setContent {
            NuTheme(NuLook.LIGHT) {
                CompositionLocalProvider(LocalPhone provides true, LocalTouchFirst provides true) {
                    Box(Modifier.size(390.dp, 640.dp)) {
                        SettingsNavigator(topics, rowAvailable = { _, row -> row != "High-resolution art" }) { topic ->
                            if (topic == SettingsTopic.OFFLINE) Label("Card database status")
                        }
                    }
                }
            }
        }

        onNodeWithText("Topics").performClick()
        onNodeWithText("Data & offline").performClick()
        onNodeWithText("Offline cards & art").performClick()
        onNodeWithText("Card database status").assertExists()
        onNodeWithText("Topics").assertExists()
        onNode(hasSetTextAction()).performTextInput("preload")
        onNodeWithText("No settings match “preload”.").assertExists()
    }
}

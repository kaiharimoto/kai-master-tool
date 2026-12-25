package com.kaiharimoto.neue.ai.reader

import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.runComposeUiTest
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test

@OptIn(ExperimentalTestApi::class)
class PassedOverTest {
    /** Somebody rested the pointer on the paragraph and saw no way to note anything (B989). */
    @Test
    fun aBlocksMarksComeOutOverItsOwnWords() = runComposeUiTest {
        setContent {
            NuTheme(NuLook.LIGHT) {
                PassedOver { passed ->
                    Words("The paragraph")
                    if (passed) Words("Note")
                }
            }
        }
        onNodeWithText("Note").assertDoesNotExist()
        onNodeWithText("The paragraph").performMouseInput { moveTo(center) }
        onNodeWithText("Note").assertIsDisplayed()
        onNodeWithText("The paragraph").performMouseInput { exit() }
        onNodeWithText("Note").assertDoesNotExist()
    }
}

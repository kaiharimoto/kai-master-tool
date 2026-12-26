package com.kaiharimoto.neue

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.reportIssue
import java.awt.Toolkit
import java.awt.datatransfer.StringSelection
import java.io.File

/*
 * The crash report shown on the launch after a crash, named (the lead's ruling, 2026-12-08). It is drawn before the theme
 * and without it (CLAUDE.md: it must render when the theme cannot), so it keeps its own plain look: a white ground, black
 * words at 20, 14 and 12 sp, and the trace in the platform's monospace. Nothing here may use the kit or the theme.
 */

/** English, on every system: one in Arabic or Hebrew would mirror it, as the theme keeps the rest of the app from being (B578). */
@Composable
private fun FromTheLeft(content: @Composable () -> Unit) =
    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr, content = content)

/**
 * Drawn before and without the theme, so it renders when the theme cannot: plain Compose, black on white, the trace in the
 * platform's monospace (it is code). In Neue UI's sizes and with no frames, but never through the kit.
 */
@Composable
internal fun CrashReport(trace: String, onContinue: () -> Unit) = FromTheLeft {
    val mono = TextStyle(fontFamily = FontFamily.Monospace, fontSize = 12.sp, color = Color.Black)
    val sans = TextStyle(fontSize = 14.sp, color = Color.Black)
    Column(Modifier.fillMaxSize().background(Color.White).padding(32.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        BasicText("Neue Master Tool closed unexpectedly last time.", style = sans.copy(fontSize = 20.sp))
        BasicText("This is what it was doing. Copy it, or report it with the version already filled in.", style = sans)
        Box(Modifier.weight(1f).fillMaxWidth().padding(vertical = 12.dp)) {
            SelectionContainer {
                BasicText(trace, Modifier.verticalScroll(rememberScrollState()), style = mono)
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            PlainButton("Copy", sans) {
                runCatching { Toolkit.getDefaultToolkit().systemClipboard.setContents(StringSelection(trace), null) }
            }
            PlainButton("Report →", sans) { Platform.reportIssue("Neue crash", trace) }
            PlainButton("Continue →", sans, onContinue)
        }
    }
}

/**
 * What stands in the window's place while another program holds the library's file (B156): the app opens by itself once it
 * lets go. Nothing of the app is up behind it, or what a person changed there would be written over what was never read.
 */
@Composable
internal fun LibraryHeld(folder: String) = FromTheLeft {
    val sans = TextStyle(fontSize = 14.sp, color = Color.Black)
    Column(Modifier.fillMaxSize().background(Color.White).padding(32.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        BasicText("Another program is using your library.", style = sans.copy(fontSize = 20.sp))
        BasicText(
            "Neue Master Tool opens by itself as soon as it lets go. It may be a backup, a cloud folder or a virus scanner " +
                "reading the file, or a program somebody opened it in. Nothing of yours is lost, and nothing is changed while you wait.",
            style = sans,
        )
        SelectionContainer { BasicText(folder, style = TextStyle(fontFamily = FontFamily.Monospace, fontSize = 12.sp, color = Color.Black)) }
    }
}

/**
 * What stands in the window's place where the library [file] could not be opened at all (B1087). [why] is the error's own words.
 * Only a [damaged] one is told to be moved, by the person: any other is whole, and an app opened without it would look like every deck
 * lost. The app does nothing to the file, and this window stays until they close it. [backed] is whether a backup lies in [backups].
 */
@Composable
internal fun LibraryUnopened(file: File, backups: String, backed: Boolean, damaged: Boolean, why: String) = FromTheLeft {
    val sans = TextStyle(fontSize = 14.sp, color = Color.Black)
    val mono = TextStyle(fontFamily = FontFamily.Monospace, fontSize = 12.sp, color = Color.Black)
    SelectionContainer {
        Column(
            Modifier.fillMaxSize().background(Color.White).verticalScroll(rememberScrollState()).padding(32.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            BasicText("Your library could not be opened.", style = sans.copy(fontSize = 20.sp))
            BasicText(LibraryWords.about(folder = file.isDirectory, damaged), style = sans)
            BasicText(file.absolutePath, style = mono)
            BasicText(LibraryWords.wayOn(damaged, backed), style = sans)
            if (damaged) {
                BasicText(if (backed) "Your backups are in this folder." else "Backups are kept in this folder. None was found there.", style = sans)
                BasicText(backups, style = mono)
            }
            BasicText(why, style = mono)
        }
    }
}

/** What [LibraryUnopened] says. */
internal object LibraryWords {
    fun about(folder: Boolean, damaged: Boolean): String =
        when {
            folder -> "A folder stands where the file with your decks and settings should be. Neue Master Tool changed nothing."
            damaged -> "Your decks and settings are in this file, and it is damaged. Nothing in it was changed."
            else -> "Your decks and settings are in this file. Nothing in it was changed, and nothing says that it is damaged."
        }

    fun wayOn(damaged: Boolean, backed: Boolean): String =
        if (damaged) {
            "First close this window and open Neue Master Tool once more. If this comes back, move the file somewhere else, with any " +
                "beside it whose name begins the same. Do not delete it. Then open Neue Master Tool again. It starts with an empty library" +
                if (backed) ", and Settings › Backups brings the newest backup back." else "."
        } else {
            "Close this window and open Neue Master Tool once more. If this comes back, restart the computer, and see that you may read " +
                "and write what is named here. What the system said is below."
        }
}

/** A verb in words, as the kit's actions are, with no frame. */
@Composable
internal fun PlainButton(label: String, style: TextStyle, onClick: () -> Unit) {
    Box(Modifier.clickable(onClick = onClick).padding(vertical = 10.dp)) {
        BasicText(label, style = style)
    }
}

package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideHome
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.ai.AiDocs
import com.kaiharimoto.neue.ai.AiFiles
import com.kaiharimoto.neue.ai.BookLocks
import com.kaiharimoto.neue.ai.GuideArtwork
import com.kaiharimoto.neue.ai.bookChanged
import com.kaiharimoto.neue.ai.swarmWritesOnDesk
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.deliverFile
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuType
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject

/** Prose can change while the editor is open. Merge only this field and reject a competing design. */
internal fun saveGuideHome(files: AiFiles, deckId: String, original: GuideHome, next: GuideHome) {
    next.problem()?.let { throw IllegalArgumentException(it) }
    BookLocks.with(deckId) {
        val path = GuideBook.path(deckId)
        val text = checkNotNull(files.read(path)) { "The guide could not be read. Reopen it to try again." }
        val current = checkNotNull(GuideBook.read(text)) { "The saved guide could not be read. Reopen it to try again." }
        if (current.home != next) {
            check(current.home == original) { "The design has changed. Copy your design and reopen this guide before editing." }
            val format = GuideBook.json
            val fields = format.parseToJsonElement(text).jsonObject.toMutableMap()
            // Retain any fields a newer build understands, including fields nested under home.
            val previous = (fields["home"] as? JsonObject).orEmpty()
            fields["home"] = JsonObject(previous + format.parseToJsonElement(GuideHome.write(next)).jsonObject)
            fields["updatedAt"] = JsonPrimitive(maxOf(System.currentTimeMillis(), current.updatedAt + 1))
            val result = Json(format) { prettyPrint = true }.encodeToString(JsonObject.serializer(), JsonObject(fields))
            check(GuideBook.read(result)?.home == next) { "The design could not be verified." }
            files.write(path, result)
        }
    }
}

/** Accept a tuner's named picks and a plain object. Leave the component's own JSON keys intact. */
internal fun GuideHome.withPicks(text: String): GuideHome {
    val raw = text.trim()
    if (raw.isEmpty()) return copy(finish = null)
    val first = raw.substringBefore('\n').trim()
    val json = if (first.endsWith(" picks v2", ignoreCase = true)) raw.substringAfter('\n').trim() else raw
    val value = runCatching { Json.parseToJsonElement(json).jsonObject }.getOrNull()
        ?: throw IllegalArgumentException("Paste the settings from Copy picks or a JSON object.")
    return copy(finish = value)
}

@Composable
internal fun GuideHomeEditor(
    h: NeueHolders,
    deckId: String,
    book: GuideBook,
    deck: List<String>?,
    original: GuideHome,
    saved: (GuideHome) -> Unit,
    close: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    var design by remember { mutableStateOf(original) }
    var picks by remember { mutableStateOf(original.finish?.toString().orEmpty()) }
    var importing by remember { mutableStateOf(false) }
    var imported by remember { mutableStateOf("") }
    var feedback by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf<String?>(null) }
    var confirm by remember { mutableStateOf(false) }
    val customArt = design.enabled && design.artwork == "custom"
    val assetId = design.assetId
    var importVersion by remember { mutableStateOf(0) }
    var installed by remember(customArt, assetId, importVersion) { mutableStateOf<Boolean?>(null) }
    var hasTuner by remember(customArt, assetId, importVersion) { mutableStateOf(false) }
    var packMessage by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(customArt, assetId, importVersion, h.ai.bookVersion) {
        if (customArt && assetId.isNotBlank()) {
            val (available, tuner) = withContext(Dispatchers.IO) {
                val available = GuideArtwork.installed(assetId)
                available to (available && GuideArtwork.hasTuner(assetId))
            }
            installed = available
            hasTuner = tuner
        }
    }
    val draft = remember(design, picks) { runCatching { design.withPicks(picks) } }
    val problem = draft.exceptionOrNull()?.message ?: draft.getOrNull()?.problem()
    val previewProblem = when {
        customArt && assetId.isNotBlank() && installed == null -> "Checking for artwork…"
        customArt && installed == false -> "Import the missing artwork or detach it to use code alone."
        else -> problem
    }
    val candidate = draft.getOrNull()
    fun change(home: GuideHome) {
        if (design.assetId != home.assetId || design.artwork != home.artwork) packMessage = null
        design = home
        feedback = null
    }
    fun cancel() {
        if (busy != null) return
        if (design != original || picks != original.finish?.toString().orEmpty() || imported.isNotBlank()) confirm = true else close()
    }
    fun preview(tuner: Boolean) {
        val home = candidate ?: return
        busy = if (tuner) "Opening tuner…" else "Opening guide…"
        scope.launch {
            val opened = runCatching { AiDocs.openGuideHome(h, deckId, book.copy(home = home), deck, tuner) }
            busy = null
            feedback = opened.exceptionOrNull()?.message
        }
    }
    fun importPack() {
        busy = "Choosing artwork…"
        scope.launch {
            val result = runCatching {
                val picked = Platform.pick("Choose artwork, HTML or an art pack", setOf("png", "webp", "jpg", "jpeg", "html", "zip"))
                if (picked != null) {
                    // Packs are immutable. Only the draft points at this file until Save.
                    val id = withContext(Dispatchers.IO) { GuideArtwork.install(picked.bytes, picked.name) }
                    change(design.copy(assetId = id))
                    importVersion++
                    packMessage = "Using ${picked.name} in this draft."
                }
            }
            result.onFailure {
                packMessage = it.message ?: "The artwork could not be imported."
            }
            busy = null
        }
    }
    fun copyPack() {
        busy = "Preparing art pack…"
        scope.launch {
            packMessage = runCatching {
                val bytes = withContext(Dispatchers.IO) { GuideArtwork.export(assetId) }
                deliverFile("guide-art.zip", "application/zip", bytes)
            }.getOrElse { it.message ?: "The art pack could not be copied." }
            busy = null
        }
    }

    NuDialog(
        title = "Guide design",
        onDismiss = ::cancel,
        width = NuGrid.span(6),
        footer = {
            if (confirm) {
                Action("Discard draft", close)
                Action("Keep editing", { confirm = false }, primary = true)
            } else {
                Action("Cancel", ::cancel, enabled = busy == null)
                if (design.enabled) {
                    Action("Preview", { preview(false) }, enabled = busy == null && previewProblem == null, reason = previewProblem)
                }
                Action("Save", {
                    if (candidate != null) {
                        busy = "Saving…"
                        scope.launch {
                            val result = withContext(Dispatchers.IO) {
                                runCatching {
                                    check(!swarmWritesOnDesk(h.ai, deckId)) { "Your desk is updating this guide. Pause the campaign or edit on the desk." }
                                    saveGuideHome(h.ai.files, deckId, original, candidate)
                                }
                            }
                            busy = null
                            result.fold(
                                onSuccess = { h.ai.bookChanged(); saved(candidate); close() },
                                onFailure = { feedback = it.message ?: "The design could not be saved." },
                            )
                        }
                    }
                }, primary = true, enabled = busy == null && problem == null, reason = problem)
            }
        },
    ) {
        if (busy != null) {
            Words(busy.orEmpty())
        } else if (confirm) {
            Words("Discard your unsaved changes?")
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(NuGrid.line)) {
                Column {
                    Label("Home page")
                    Row {
                        Action("Standard", { change(design.copy(enabled = false)) }, Modifier.flushStart(), toggled = !design.enabled)
                        Action("Custom", { change(design.copy(enabled = true)) }, toggled = design.enabled)
                    }
                    if (design.enabled) {
                        Words("The app reader uses a native preview. Open guide shows the interactive page with your code and CSS.", quiet = true)
                    }
                }
                if (design.enabled) {
                    Choices("Artwork", design.artwork, listOf("cover" to "Deck art", "custom" to "Custom art", "none" to "None")) {
                        change(design.copy(artwork = it))
                    }
                    if (customArt) {
                        Column {
                            Label(when {
                                assetId.isBlank() -> "Import a file or write code below"
                                installed == true -> "On this device · " + assetId.take(10)
                                installed == false -> "Missing on this device · " + assetId.take(10)
                                else -> "Checking for artwork…"
                            })
                            Words("Choose a PNG, WebP, JPEG, HTML file or ZIP. Imported files stay on this device. Shared interactive HTML includes them.", quiet = true)
                            Row {
                                Action(if (assetId.isBlank()) "Import file" else "Change file", { importPack() }, Modifier.flushStart(), opens = true)
                                if (installed == true) Action("Copy pack", { copyPack() }, opens = true)
                                if (assetId.isNotBlank()) Action("Detach", { change(design.copy(assetId = "")) }, caption = "Keep the file on this device and use code alone")
                            }
                            packMessage?.let { Words(it) }
                        }
                        Column {
                            Label("Artwork code")
                            Words("Write HTML, CSS and JavaScript for the sandbox. This code overrides index.html. Reference pack files with src=\"image.png\" or asset('image.png').", quiet = true)
                            CodeField("Artwork code", design.component, "Add HTML or a canvas") { change(design.copy(component = it)) }
                            Words("A ZIP can include index.html, tuner.html and a static poster.png or poster.webp for the app reader.", quiet = true)
                        }
                    }
                    if (design.artwork != "none") {
                        val sizes = listOf("small" to "Small", "medium" to "Medium", "large" to "Large")
                        Choices("Desktop", design.desktopSize, sizes) { change(design.copy(desktopSize = it)) }
                        Choices("Phone", design.mobileSize, sizes) { change(design.copy(mobileSize = it)) }
                    }
                    if (customArt) {
                        Column {
                            Label("Artwork settings")
                            Row {
                                if (hasTuner) Action("Open tuner", { preview(true) }, Modifier.flushStart(), enabled = previewProblem == null, reason = previewProblem)
                                if (picks.isNotBlank()) Action("Use defaults", { picks = ""; feedback = null })
                            }
                            CodeField("Artwork settings", picks, if (hasTuner) "Paste tuner picks or JSON" else "Optional JSON object") { picks = it; feedback = null }
                        }
                    }
                    Column {
                        Label("Home elements")
                        Words("Static HTML inside .home-extras. For example, <p class=\"caption\">Tournament notes</p>.", quiet = true)
                        CodeField("Home elements", design.elements, "Add HTML") { change(design.copy(elements = it)) }
                    }
                    Column {
                        Label("Custom CSS")
                        Words("Style .intro, #cover-title, .illustration, .tagline or #cover-contents on the home page. Try .home-extras .caption { font-weight: 500 }", quiet = true)
                        CodeField("Custom CSS", design.css, "Add CSS") { change(design.copy(css = it)) }
                    }
                }
                Column {
                    Label("Reuse this design")
                    Row {
                        Action("Copy design", {
                            if (candidate != null) {
                                Platform.copy(GuideHome.write(candidate))
                                feedback = if (customArt && assetId.isNotBlank()) "Design copied. Use Copy pack if the other device does not sync this guide." else "Design copied."
                            }
                        }, Modifier.flushStart(), enabled = problem == null, reason = problem)
                        Action("Import design", { importing = !importing }, toggled = importing)
                    }
                    if (importing) {
                        Words("Paste a copied design. Apply it to this draft, then preview or save.", quiet = true)
                        CodeField("Design JSON", imported, "Paste design JSON") { imported = it; feedback = null }
                        Action("Apply to draft", {
                            val next = GuideHome.parse(imported.trim())
                            when {
                                next == null -> feedback = "Paste the JSON from Copy design."
                                next.problem() != null -> feedback = next.problem()
                                else -> {
                                    change(next)
                                    picks = next.finish?.toString().orEmpty()
                                    importing = false
                                    imported = ""
                                    feedback = "Design loaded. Save to keep it."
                                }
                            }
                        }, Modifier.flushStart(), enabled = imported.isNotBlank())
                    }
                }
                problem?.let { Words(it) }
                feedback?.let { Words(it) }
            }
        }
    }
}

@Composable
private fun Choices(label: String, value: String, options: List<Pair<String, String>>, select: (String) -> Unit) {
    Column {
        Label(label)
        Row {
            options.forEachIndexed { i, (id, name) ->
                Action(name, { select(id) }, if (i == 0) Modifier.flushStart() else Modifier, toggled = value == id)
            }
        }
    }
}

@Composable
private fun CodeField(label: String, text: String, hint: String, change: (String) -> Unit) {
    val ink = Nu.colors.ink
    BasicTextField(
        text, change,
        Modifier.fillMaxWidth().heightIn(min = 48.dp, max = 192.dp).semantics { contentDescription = label },
        textStyle = NuType.text(LocalNuFonts.current).copy(color = ink),
        cursorBrush = SolidColor(ink),
        keyboardOptions = KeyboardOptions(autoCorrectEnabled = false),
        decorationBox = { input ->
            Box(Modifier.fillMaxWidth()) {
                if (text.isEmpty()) Words(hint, quiet = true)
                input()
            }
        },
    )
}

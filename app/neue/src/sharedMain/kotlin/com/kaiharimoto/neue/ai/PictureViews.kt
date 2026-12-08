package com.kaiharimoto.neue.ai

import kotlinx.coroutines.launch
import androidx.compose.foundation.Image
import androidx.compose.foundation.draganddrop.dragAndDropTarget
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.draganddrop.DragAndDropEvent
import androidx.compose.ui.draganddrop.DragAndDropTarget
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.vision.Vision
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Glyph
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.platform.PICTURE_EXTENSIONS
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.platform.decodePicture
import com.kaiharimoto.neue.platform.droppedPicture
import com.kaiharimoto.neue.platform.mayBePicture
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/*
 * Pictures in the chat (1.0.55, kai: "enable … image input"): what waits in the composer, what was
 * sent in the transcript, and one opened large. A picture is content, so it keeps its colour, like
 * card art; everything around it is paper and ink.
 */

/** A picture the conversation holds, read from its file off the main thread. */
@Composable
private fun rememberPicture(ai: AiState, image: Part.Image): ImageBitmap? {
    var bitmap by remember(image.file) { mutableStateOf<ImageBitmap?>(null) }
    LaunchedEffect(image.file) {
        bitmap = withContext(Dispatchers.IO) { ai.files.imageBytes(image.file)?.let(::decodePicture) }
    }
    return bitmap
}

/** One picture as a clickable thumbnail [tall] high; a click opens it large. The picture is its own edge: no frame. */
@Composable
private fun Thumb(bitmap: ImageBitmap?, tall: androidx.compose.ui.unit.Dp, onOpen: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val ratio = bitmap?.let { it.width.toFloat() / it.height.coerceAtLeast(1) }?.coerceIn(0.4f, 2.5f) ?: 1f
    Box(
        Modifier
            .height(tall)
            .width(tall * ratio)
            .cursorPointer(caption = "Open")
            .muClickable(interactionSource = source, onClick = onOpen),
    ) {
        if (bitmap != null) Image(bitmap, contentDescription = null, modifier = Modifier.matchParentSize(), contentScale = ContentScale.Crop)
    }
}

/** The pictures of a message the person sent, on the right above their words. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun SentPictures(ai: AiState, images: List<Part.Image>) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.End), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        images.forEach { image ->
            val bitmap = rememberPicture(ai, image)
            Thumb(bitmap, if (images.size == 1) 160.dp else 96.dp) { ai.pictureOpen = bitmap }
        }
    }
}

/** The pictures waiting to go with the next message, each with a way to take it back out. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun AttachedRow(ai: AiState) {
    if (ai.attached.isEmpty() && !ai.attaching) return
    androidx.compose.foundation.layout.Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            ai.attached.forEach { a ->
                // The way to take it back out stands beside it, a glyph of the family's (no badge over the picture).
                Row(verticalAlignment = Alignment.Top) {
                    Thumb(a.preview, 56.dp) { ai.pictureOpen = a.preview }
                    Glyph("×", { ai.detach(a) }, label = "Remove the picture")
                }
            }
            if (ai.attaching) Box(Modifier.size(56.dp), contentAlignment = Alignment.Center) { Label("Reading", quiet = true) }
        }
        if (ai.attached.isNotEmpty() && ai.sight == Vision.Sight.NO) {
            Words("This model may not see pictures. Pick one that can in quick settings.", medium = true)
        }
    }
}

/** Opens the file dialog for pictures, and adds what was chosen. */
internal suspend fun choosePicture(ai: AiState) {
    Platform.pick("Choose a picture for ${ai.name}", PICTURE_EXTENSIONS)?.let(ai::attach)
}

/**
 * The whole panel takes a dropped picture (1.0.55), as the art crop does. While one is carried over it, [carried] is on and the
 * panel says so in its head (NEUE-UI §6.17: a drop target says it in words, never a frame).
 */
@OptIn(ExperimentalComposeUiApi::class, androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
internal fun Modifier.takesPictures(ai: AiState, carried: MutableState<Boolean>): Modifier {
    var over by carried
    val fetching = androidx.compose.runtime.rememberCoroutineScope()
    val target = remember(ai) {
        object : DragAndDropTarget {
            override fun onDrop(event: DragAndDropEvent): Boolean {
                over = false
                val file = droppedPicture(event)
                if (file != null) {
                    ai.attach(file)
                    return true
                }
                // A browser's image is its address: fetched, then attached (1.0.89).
                val link = com.kaiharimoto.neue.platform.droppedLink(event) ?: return false
                fetching.launch { com.kaiharimoto.neue.platform.fetchPicture(link)?.let(ai::attach) }
                return true
            }

            override fun onEntered(event: DragAndDropEvent) {
                over = true
            }

            override fun onExited(event: DragAndDropEvent) {
                over = false
            }

            override fun onEnded(event: DragAndDropEvent) {
                over = false
            }
        }
    }
    return this.dragAndDropTarget(shouldStartDragAndDrop = { mayBePicture(it) }, target = target)
}

/** A picture of the chat opened large, over the page. */
@Composable
fun PictureDialog(ai: AiState) {
    val picture = ai.pictureOpen ?: return
    NuDialog(
        title = "Picture",
        onDismiss = { ai.pictureOpen = null },
        width = 960.dp,
        footer = { Action("Close", { ai.pictureOpen = null }, primary = true) },
    ) {
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            val ratio = picture.width.toFloat() / picture.height.coerceAtLeast(1)
            Image(
                picture,
                contentDescription = null,
                modifier = Modifier.fillMaxWidth().heightIn(max = 640.dp).height(maxWidth / ratio),
                contentScale = ContentScale.Fit,
            )
        }
    }
}

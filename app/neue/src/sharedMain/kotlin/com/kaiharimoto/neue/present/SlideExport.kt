package com.kaiharimoto.neue.present

import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.pdf.PdfDocument
import com.kaiharimoto.mastertool.core.pdf.PdfImage
import com.kaiharimoto.mastertool.core.present.play.CompiledShow
import com.kaiharimoto.mastertool.core.present.play.Cursor
import com.kaiharimoto.mastertool.core.ydk.JvmZlib
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.platform.deliverFile
import com.kaiharimoto.neue.platform.encodeJpeg
import com.kaiharimoto.neue.platform.encodePng
import com.kaiharimoto.neue.present.paint.SlidePreview
import com.kaiharimoto.neue.present.paint.SlideRender
import com.kaiharimoto.neue.present.paint.rememberSlideShot
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.ByteArrayOutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.recede

/**
 * What is being exported: a PDF of the slides, pictures of them, or a YouTube thumbnail of one. [sink]
 * takes the finished file instead of the save dialog (the headless studio writes it to disk).
 */
class ExportJob(
    val kind: String,
    val slides: List<Int>,
    val sink: (suspend (name: String, mime: String, bytes: ByteArray) -> String?)? = null,
) {
    companion object {
        const val HTML = "HTML"
        const val PDF = "PDF"
        const val PNG = "PNG"
        const val THUMBNAIL = "THUMBNAIL"
    }

    fun frames(show: CompiledShow): List<Cursor> = slides.flatMap { index ->
        val row = show.slides.getOrNull(index)
        if (row == null || row.hidden && kind == HTML) return@flatMap emptyList()
        val last = show.builds[index].count - 1
        if (kind == HTML) (0..last).map { Cursor(index, it) } else listOf(Cursor(index, last))
    }

    val width: Int get() = if (kind == THUMBNAIL) 1280 else 1920
    val height: Int get() = if (kind == THUMBNAIL) 720 else 1080
}

/**
 * Exporting slides (1.0.71): each drawn offscreen by [SlideRender] at full size with every build done, as a
 * finished picture — no empty camera panel, no end-card guides (1.1.x, the audit's I2) — caught once its art
 * and pictures have arrived rather than after a fixed wait, then put in a PDF (a page a slide, 16:9), a
 * picture or a zip of pictures, or a 1280 × 720 YouTube thumbnail. The window shows a preview fitted to it.
 */
@Composable
internal fun ExportOverlay(h: NeueHolders) {
    val present = h.present
    val job = present.exporting ?: return
    val p = present.open ?: run { present.exporting = null; return }
    val ctx = rememberSlideContext(h, p)
    val show = remember(p) { CompiledShow(p) }
    val shot = rememberSlideShot()
    var at by remember(job) { mutableIntStateOf(0) }
    val frames = remember(job, show) { job.frames(show) }
    val frame = frames.getOrNull(at)
    if (frame == null) {
        LaunchedEffect(job) {
            h.neue.note = Note("Choose at least one visible slide.")
            present.exporting = null
        }
        return
    }
    val file = remember(job, show) { SlideFile(job, show) }

    LaunchedEffect(job) { wantArt(h, p) }
    LaunchedEffect(job, at) {
        try {
            val picture = shot.capture(settleMs = if (p.cardMedia.isEmpty()) 300 else 120, requireReady = true)
            withContext(Dispatchers.Default) { file.add(frame, picture) }
            if (at + 1 < frames.size) {
                at++
                return@LaunchedEffect
            }
            val bytes = withContext(Dispatchers.Default) { file.finish() }
            val (name, mime) = when {
                job.kind == ExportJob.HTML -> "${p.name}.html" to "text/html"
                job.kind == ExportJob.PDF -> "${p.name}.pdf" to "application/pdf"
                frames.size == 1 -> "${p.name}${if (job.kind == ExportJob.THUMBNAIL) " thumbnail" else " slide ${frame.slide + 1}"}.png" to "image/png"
                else -> "${p.name} slides.zip" to "application/zip"
            }
            val filename = ProfileService.safeName(name.substringBeforeLast('.')) + "." + name.substringAfterLast('.')
            val sink = job.sink
            (if (sink != null) sink(filename, mime, bytes) else deliverFile(filename, mime, bytes))?.let { h.neue.note = Note(it) }
            present.exporting = null
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            present.exporting = null
            present.transferError = "Slide ${frame.slide + 1}. " + (error.message ?: "The export could not be completed.")
        }
    }

    // Words on the veil, as a dialog is (§6.10): the page recedes, and the preview, how far and Stop are the only ink.
    Box(Modifier.fillMaxSize().recede(), contentAlignment = Alignment.Center) {
        // The slide at its full size, offscreen; what shows is a preview of it fitted to the window.
        SlideRender(shot, ctx, show, frame, job.width, job.height)
        Column(
            // Fits a phone lying down: as wide as it may be, up to 360, and scrolling, so Stop is never off the screen.
            Modifier.padding(12.dp).widthIn(max = 360.dp).verticalScroll(rememberScrollState()).padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            SlidePreview(shot, job.width, job.height, Modifier.fillMaxWidth().aspectRatio(job.width / job.height.toFloat()).slideEdge())
            Title(when (job.kind) {
                ExportJob.PDF -> "Writing the PDF"
                ExportJob.HTML -> "Saving an offline slideshow"
                else -> "Saving pictures"
            })
            // How far, a figure in words (§6.15), and what it waits on.
            Working(if (job.kind == ExportJob.HTML) "Frame" else "Slide", "${at + 1} of ${frames.size}")
            Words("The audience copy leaves out notes and the camera feed.", quiet = true)
            Action("Stop", { present.exporting = null }, Modifier.flushStart())
        }
    }
}

/** Compress each frame before requesting the next one. A long talk never retains a stack of 1080p bitmaps. */
internal class SlideFile(private val job: ExportJob, show: CompiledShow) {
    private val pdf = if (job.kind == ExportJob.PDF) PdfDocument(JvmZlib, show.presentation.name, "Neue Master Tool") else null
    private val html = if (job.kind == ExportJob.HTML) OfflineShow(show) else null
    private val out = ByteArrayOutputStream()
    private val zip = if (job.kind == ExportJob.PNG && job.slides.size > 1) ZipOutputStream(out) else null
    private var counter = 0

    fun add(at: Cursor, image: ImageBitmap) {
        counter++
        when {
            pdf != null -> {
                val data = requireNotNull(encodeJpeg(image, 95)) { "Could not encode this page." }
                pdf.page(960f, 540f).image(PdfImage.jpeg(image.width, image.height, data), 0f, 0f, 960f, 540f)
            }
            html != null -> html.frame(at, requireNotNull(encodeJpeg(image, 95)) { "Could not encode this frame." })
            else -> {
                val data = requireNotNull(encodePng(image)) { "Could not encode this picture." }
                if (zip == null) out.write(data)
                else {
                    zip.putNextEntry(ZipEntry("slide %02d.png".format(counter)))
                    zip.write(data)
                    zip.closeEntry()
                }
            }
        }
    }

    fun finish(): ByteArray {
        check(counter > 0) { "Nothing to export." }
        zip?.close()
        return pdf?.write() ?: html?.finish() ?: out.toByteArray()
    }
}

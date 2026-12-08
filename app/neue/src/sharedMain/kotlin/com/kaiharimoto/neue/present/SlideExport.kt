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
        const val PDF = "PDF"
        const val PNG = "PNG"
        const val THUMBNAIL = "THUMBNAIL"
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
    val shots = remember(job) { ArrayList<ImageBitmap>() }
    val index = job.slides.getOrNull(at) ?: return
    if (show.slides.getOrNull(index) == null) return
    val last = (show.builds.getOrNull(index)?.count ?: 1) - 1

    // The originals of every card first (R3): a slide caught before its original arrives shows the small render.
    LaunchedEffect(job) { wantArt(h, p) }
    LaunchedEffect(job, at) {
        shots += shot.capture()
        if (at + 1 < job.slides.size) {
            at++
        } else {
            val bytes = withContext(Dispatchers.Default) { build(job, shots, p.name) }
            present.exporting = null
            if (bytes == null) {
                h.neue.note = Note("The export could not be written")
                return@LaunchedEffect
            }
            val (name, mime) = when {
                job.kind == ExportJob.PDF -> "${p.name}.pdf" to "application/pdf"
                job.slides.size == 1 -> "${p.name}${if (job.kind == ExportJob.THUMBNAIL) " thumbnail" else " slide ${index + 1}"}.png" to "image/png"
                else -> "${p.name} slides.zip" to "application/zip"
            }
            val file = name.replace(Regex("[\\\\/:*?\"<>|]"), " ")
            val sink = job.sink
            (if (sink != null) sink(file, mime, bytes) else deliverFile(file, mime, bytes))?.let { h.neue.note = Note(it) }
        }
    }

    // Words on the veil, as a dialog is (§6.10): the page recedes, and the preview, how far and Stop are the only ink.
    Box(Modifier.fillMaxSize().recede(), contentAlignment = Alignment.Center) {
        // The slide at its full size, offscreen; what shows is a preview of it fitted to the window.
        SlideRender(shot, ctx, show, Cursor(index, last), job.width, job.height)
        Column(
            // Fits a phone lying down: as wide as it may be, up to 360, and scrolling, so Stop is never off the screen.
            Modifier.padding(12.dp).widthIn(max = 360.dp).verticalScroll(rememberScrollState()).padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            SlidePreview(shot, job.width, job.height, Modifier.fillMaxWidth().aspectRatio(job.width / job.height.toFloat()).slideEdge())
            Title(if (job.kind == ExportJob.PDF) "Writing the PDF" else "Saving pictures")
            // How far, a figure in words (§6.15), and what it waits on.
            Working("Slide", "${at + 1} of ${job.slides.size}")
            Words("Each waits for its art, then is caught.", quiet = true)
            Action("Stop", { present.exporting = null }, Modifier.flushStart())
        }
    }
}

private fun build(job: ExportJob, shots: List<ImageBitmap>, title: String): ByteArray? {
    if (shots.isEmpty()) return null
    return when (job.kind) {
        ExportJob.PDF -> {
            val doc = PdfDocument(JvmZlib, title, "Neue Master Tool")
            for (img in shots) {
                val jpeg = encodeJpeg(img, 90) ?: return null
                val page = doc.page(960f, 540f)
                page.image(PdfImage.jpeg(img.width, img.height, jpeg), 0f, 0f, 960f, 540f)
            }
            doc.write()
        }
        else -> if (shots.size == 1) {
            encodePng(shots[0])
        } else {
            val out = ByteArrayOutputStream()
            ZipOutputStream(out).use { zip ->
                shots.forEachIndexed { i, img ->
                    zip.putNextEntry(ZipEntry("slide %02d.png".format(i + 1)))
                    zip.write(encodePng(img) ?: return null)
                    zip.closeEntry()
                }
            }
            out.toByteArray()
        }
    }
}

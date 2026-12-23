package com.kaiharimoto.neue.present

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.toComposeImageBitmap
import androidx.compose.ui.text.rememberTextMeasurer
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.present.DeckSnapshot
import com.kaiharimoto.mastertool.core.present.GuideProfile
import com.kaiharimoto.mastertool.core.present.PresentCodec
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.ProfileInputs
import com.kaiharimoto.mastertool.core.present.ProfileBrief
import com.kaiharimoto.mastertool.core.present.ProfilePlan
import com.kaiharimoto.mastertool.core.present.ProfileReview
import com.kaiharimoto.mastertool.core.present.pictureCards
import com.kaiharimoto.mastertool.core.present.play.CompiledShow
import com.kaiharimoto.mastertool.core.present.play.Cursor
import com.kaiharimoto.neue.platform.decodePicture
import com.kaiharimoto.neue.present.paint.SlideContext
import com.kaiharimoto.neue.present.paint.SlideTypeCheck
import com.kaiharimoto.neue.present.paint.SlideView
import com.kaiharimoto.neue.present.paint.rememberSlideFonts
import java.io.File
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/** Offline proof and review. Test source set only. Does not start the app or access a player database. */
object ProfileProof {
    @JvmStatic
    fun main(args: Array<String>) {
        require(args.size in 2..4) { "proofPresent input.neuepresent output-directory [fixture-directory] [pages]" }
        val (file, out) = args.map(::File)
        val fixture = args.getOrNull(2)?.takeUnless { it == "-" }?.let(::File)
        require(out.isDirectory || out.mkdirs()) { "Select a directory for the proof." }
        val media = mutableMapOf<String, ByteArray>()
        val cards = fixture?.let { source ->
            Json.decodeFromString(ListSerializer(Card.serializer()), File(source, "cards.json").readText()).associateBy { it.id.value }
        }.orEmpty()
        val data = fixture?.let { source ->
            val deck = Json.decodeFromString(DeckSnapshot.serializer(), File(source, "deck.json").readText())
            val guide = File(source, "guide.json").takeIf { it.isFile }?.let { requireNotNull(GuideBook.read(it.readText())) }
            ProfileInputs(deck, guide) { cards[it] }
        }
        val prepared = if (args[0] == "template") {
            val source = requireNotNull(data)
            val plan = GuideProfile.outline(source, source.deck.name, chapterIds = source.chapters.keys.toList())
            File(out, "outline.profile.json").writeText(ProfilePlan.write(plan))
            ProfileArchive.Input(plan = plan)
        } else ProfileArchive.read(file.readBytes())
        val keys = prepared.keys()
        prepared.assets.forEach { (key, bytes) -> media[keys.getValue(key)] = bytes }
        val p = prepared.document ?: run {
            val doc = requireNotNull(data) { "Profile recipes require a fixture directory." }
                .compile(requireNotNull(prepared.plan).also { it.requireEvidence() }, "proof", 1, keys)
            val pins = doc.pictureCards().associateWith { id ->
                val path = File(fixture, "prints/$id.jpg")
                require(path.isFile) { "Missing $path." }
                val face = path.readBytes()
                PresentFiles.mediaName(face, "jpg").also { media[it] = face }
            }
            doc.copy(cardMedia = pins)
        }
        // Exercise the same path as a second computer without writing to the live library.
        val portable = ProfileArchive.pack(p) { key -> media.getValue(key) }
        val travel = ProfileArchive.read(portable)
        check(travel.document == p && travel.assets.keys == media.keys &&
            media.all { (key, bytes) -> bytes.contentEquals(travel.assets[key]) }) { "The travel copy changed in transit." }
        File(out, "proof.neuepresent").writeBytes(portable)
        File(out, "speaker.txt").writeText(ProfileBrief.cues(p))
        File(out, "snapshot.json").writeText(PresentCodec.encode(p))
        val checks = ProfileReview.check(p, data, measuredText = true) { it in media }
        val audience = p.slides.indices.filter { !p.slides[it].hidden }
        val selected = args.getOrNull(3)?.split(",")?.map { it.toInt() - 1 } ?: audience
        require(selected.isNotEmpty() && selected.all { it in audience }) { "Choose visible slides." }
        val type = mutableListOf<String>()
        val results = checks.toMutableList()
        val bitmaps = mutableMapOf<String, ImageBitmap>()
        val show = CompiledShow(p)
        val html = ExportJob(ExportJob.HTML, selected)
        val pdf = ExportJob(ExportJob.PDF, selected)
        val deckFile = SlideFile(html, show)
        val pdfFile = SlideFile(pdf, show)
        val scene = ImageComposeScene(1920, 1080)
        var at by mutableStateOf(Cursor(selected.first()))
        var measures: List<SlideTypeCheck.Measure> = emptyList()
        try {
            scene.setContent {
                val ctx = SlideContext(p, rememberSlideFonts(), { cards[it] }, { key ->
                    key?.let { bitmaps.getOrPut(it) { requireNotNull(decodePicture(media.getValue(it))) } }
                })
                val slide = show.slides[at.slide]
                val measurer = rememberTextMeasurer(64)
                measures = SlideTypeCheck.measure(measurer, ctx, show, at.slide)
                SlideView(ctx, slide, show.zone(at.slide), show.stage(at.slide), Modifier.fillMaxSize(),
                    deck = if (slide.deck != null) ({ show.deckFrame(at.slide) }) else null,
                    deckKeys = show.deckFrame(at.slide)?.cards?.map { it.key }.orEmpty(),
                    state = { show.state(at, it, Long.MAX_VALUE / 4) }, final = true)
            }
            var t = 0L
            repeat(6) { scene.render(t).close(); t += 16_666_667 }
            for (cursor in html.frames(show)) {
                at = cursor
                scene.render(t).close()
                t += 16_666_667
                scene.render(t).use { shot ->
                    val image = shot.toComposeImageBitmap()
                    val page = (cursor.slide + 1).toString().padStart(3, '0')
                    val last = cursor.step + 1 == show.builds[cursor.slide].count
                    val suffix = if (last) "" else "-step-${cursor.step + 1}"
                    val png = requireNotNull(shot.encodeToData()).use { it.bytes }
                    File(out, "slide-$page$suffix.png").writeBytes(png)
                    deckFile.add(cursor, image)
                    if (last) {
                        pdfFile.add(cursor, image)
                        results += SlideTypeCheck.findings(measures, cursor.slide)
                        for (measure in measures) with(measure) {
                            type += listOf(page, item.name, fit, size, overflows, lines.joinToString(" / ")).joinToString("\t")
                        }
                    }
                }
                t += 16_666_667
            }
        } finally {
            scene.close()
        }
        File(out, "typography.tsv").writeText(type.joinToString("\n"))
        File(out, "checks.txt").writeText(results.joinToString("\n") { "${it.slide?.plus(1) ?: "All"}    ${it.message}" })
        File(out, "audience.html").writeBytes(deckFile.finish())
        File(out, "audience.pdf").writeBytes(pdfFile.finish())
        println("${selected.size} slides, ${html.frames(show).size} frames, ${results.size} items to check.")
    }
}

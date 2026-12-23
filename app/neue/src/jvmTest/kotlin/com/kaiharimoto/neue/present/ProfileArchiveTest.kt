package com.kaiharimoto.neue.present

import com.kaiharimoto.mastertool.core.present.DeckSnapshot
import com.kaiharimoto.mastertool.core.present.Element
import com.kaiharimoto.mastertool.core.present.Fill
import com.kaiharimoto.mastertool.core.present.PresentCodec
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.ProfilePage
import com.kaiharimoto.mastertool.core.present.ProfilePlan
import com.kaiharimoto.mastertool.core.present.Slide
import com.kaiharimoto.mastertool.core.present.play.CompiledShow
import com.kaiharimoto.mastertool.core.present.play.Cursor
import com.kaiharimoto.neue.platform.decodePicture
import java.awt.image.BufferedImage
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.file.Files
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import javax.imageio.ImageIO
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFails
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

class ProfileArchiveTest {
    @Test fun activePicturesStayAvailableWhenThePreviewShelfFills() {
        val cache = SlidePictures(100)
        val full = androidx.compose.ui.graphics.ImageBitmap(10, 10)
        val next = androidx.compose.ui.graphics.ImageBitmap(5, 5)
        cache["a"] = full
        cache["b"] = next
        assertEquals(25L, cache.heldPixels)
        assertTrue(cache["a"] === full)
        assertEquals(100L, cache.heldPixels)
        cache["a"] = next
        assertEquals(25L, cache.heldPixels)
        assertTrue(cache["b"] === next)
        assertTrue(cache["missing"] == null)
    }

    private fun picture(color: Int): ByteArray = ByteArrayOutputStream().also { out ->
        val image = BufferedImage(4, 6, BufferedImage.TYPE_INT_RGB)
        image.setRGB(0, 0, color)
        ImageIO.write(image, "png", out)
    }.toByteArray()

    private val art = picture(0xff1010)
    private val artName = PresentFiles.mediaName(art, "png")
    private val page = picture(0x010011)
    private val pageName = PresentFiles.mediaName(page, "png")
    private val doc = Presentation(
        "desk", "A private talk </script>", deck = DeckSnapshot(deckId = "desk-deck", main = listOf(1)),
        slides = listOf(Slide("s1", title = "Open </script><script>ignored()", notes = "Private cue", background = Fill(media = pageName),
            elements = listOf(Element("e", Element.CARD, cards = listOf(1)))),
            Slide("s2", title = "Unpublished", hidden = true)),
        cardMedia = mapOf(1 to artName),
    )

    @Test fun choosingThePrintedArtOnlyChangesTheSelectedPictureInThePresentation() {
        val list = requireNotNull(doc.deck).copy(main = listOf(1, 1, 2, 4), arts = mapOf(1 to -1, 2 to -2, 4 to 5))
        val before = doc.copy(deck = list, cardMedia = mapOf(1 to artName, 2 to pageName, 4 to pageName))
        val next = before.forDefaultPrint(1)
        assertEquals(mapOf(2 to -2, 4 to 5), next.deck?.arts)
        assertEquals(mapOf(2 to pageName, 4 to pageName), next.cardMedia)
        assertEquals(list.main, next.deck?.main)
        assertEquals(before.slides, next.slides)
        assertEquals(-1, before.deck?.arts?.get(1))
        assertEquals(artName, before.cardMedia[1])
        kotlin.test.assertFailsWith<IllegalArgumentException> { before.forDefaultPrint(4) }
        kotlin.test.assertFailsWith<IllegalArgumentException> { before.forDefaultPrint(3) }
    }

    private fun archive(vararg items: Pair<String, ByteArray>): ByteArray = ByteArrayOutputStream().also { out ->
        ZipOutputStream(out).use { zip ->
            items.forEach { (name, bytes) ->
                zip.putNextEntry(ZipEntry(name))
                zip.write(bytes)
                zip.closeEntry()
            }
        }
    }.toByteArray()

    @Test fun exactTravelCopyOpensWithoutDeckOrCacheAndIncludesTheBackground() {
        val media = mapOf(artName to art, pageName to page, "unused" to picture(1))
        val result = ProfileArchive.read(ProfileArchive.pack(doc) { media.getValue(it) })
        assertEquals(doc, result.document)
        assertEquals(setOf(artName, pageName), result.assets.keys)
        assertContentEquals(art, result.assets[artName])
        assertContentEquals(page, result.assets[pageName])
        assertEquals(result.assets.keys, result.keys().values.toSet())
        assertEquals(6, decodePicture(result.assets.getValue(artName))?.height)
    }

    @Test fun keepsTheLastDocumentIntactAndWritesOnlyOpaqueNames() {
        val dir = Files.createTempDirectory("present-test-").toFile()
        try {
            val file = File(dir, "deck.json")
            PresentFiles.replace(file, "v1".encodeToByteArray())
            PresentFiles.replace(file, PresentCodec.encode(doc).encodeToByteArray())
            assertEquals(doc, PresentCodec.decode(file.readText()))
            assertEquals(listOf("deck.json"), dir.list()?.toList())
            assertFalse(PresentFiles.validMedia("../$artName"))
            val print = File(dir, artName)
            PresentFiles.replace(print, art)
            assertTrue(PresentFiles.intact(dir, artName))
            PresentFiles.replace(print, ByteArray(art.size))
            assertFalse(PresentFiles.intact(dir, artName))
            assertFalse(PresentFiles.intact(dir, "../$artName"))
            assertFalse(PresentFiles.validId("../foreign"))
            assertTrue(PresentFiles.validId("pxy12dM8"))
            assertEquals(artName, PresentFiles.mediaName(art, "PNG"))
        } finally {
            File(dir, "deck.json").delete()
            dir.delete()
        }
    }

    @Test fun corruptPartialOrUnreferencedFilesAreRefusedInsteadOfSalvaged() {
        val saved = "presentation.json" to PresentCodec.encode(doc).encodeToByteArray()
        val main = "media/$artName" to art
        val background = "media/$pageName" to page
        assertFails { ProfileArchive.pack(doc.copy(cardMedia = emptyMap())) { art } }
        assertFails { ProfileArchive.read(archive(saved, main)) }
        assertFails { ProfileArchive.read(archive(saved, main, background.first to art)) }
        assertFails { ProfileArchive.read(archive(saved, main, background, "../outside" to art)) }
        assertFails { ProfileArchive.read(archive(saved, main, background, "media/0123456789abcdfe.png" to art)) }
        assertFails { ProfileArchive.read(archive(saved.first to """{"name":"lost","id":"p","slides":[3]}""".encodeToByteArray())) }
        assertFails { ProfileArchive.read(archive("profile.json" to ByteArray(8 * 1024 * 1024 + 1))) }
    }

    @Test fun strictAuthoringOutlineAndNamedArtworkWorkWithoutCode() {
        val plan = ProfilePlan(deckId = "desk", name = "Tour", pages = listOf(ProfilePage("picture", "Guide", image = "reading.png")))
        val json = ProfilePlan.write(plan).encodeToByteArray()
        val extracted = ProfileArchive.read(archive("profile.json" to json, "artwork/reading.png" to art))
        assertEquals(plan, extracted.plan)
        assertEquals(artName, extracted.keys()["reading.png"])
        assertEquals(plan, ProfileArchive.read(json).plan)
        val longPicture = ByteArrayOutputStream().also { out ->
            ImageIO.write(BufferedImage(8193, 1, BufferedImage.TYPE_INT_RGB), "png", out)
        }.toByteArray()
        assertTrue("8192" in assertFails {
            ProfileArchive.read(archive("profile.json" to json, "artwork/reading.png" to longPicture))
        }.message.orEmpty())
        assertFails { ProfileArchive.read(archive("profile.json" to json, "artwork/reading.png" to byteArrayOf(0))) }
        assertFails { ProfileArchive.read(archive("profile.json" to json, "artwork/reading.png" to art, "other.txt" to page)) }
    }

    @Test fun offlineSlideshowOmitsNotesAndHiddenSlidesAndCannotBreakOutOfJson() {
        val show = CompiledShow(doc)
        val job = ExportJob(ExportJob.HTML, listOf(0, 1))
        assertEquals(listOf(Cursor(0)), job.frames(show))
        val file = SlideFile(job, show)
        file.add(Cursor(0), assertNotNull(decodePicture(art)))
        val content = file.finish().decodeToString()
        assertTrue("application/json" in content)
        assertFalse("</script><script>ignored" in content)
        assertFalse("Unpublished" in content)
        assertFalse("Private cue" in content)
        assertFalse("desk-deck" in content)
        assertTrue("data:image/jpeg;base64" in content)
    }
}

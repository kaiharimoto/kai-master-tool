package com.kaiharimoto.neue.ai

import java.awt.image.BufferedImage
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.file.Files
import java.security.MessageDigest
import java.util.Base64
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import javax.imageio.ImageIO
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFails
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class GuideArtworkTest {
    private fun temporary(test: (GuideArtworkStore, File) -> Unit) {
        val folder = Files.createTempDirectory("guide-art-test").toFile()
        try {
            test(GuideArtworkStore(folder), folder)
        } finally {
            folder.deleteRecursively()
        }
    }

    private fun pack(vararg entries: Pair<String, ByteArray>): ByteArray {
        val out = ByteArrayOutputStream()
        ZipOutputStream(out).use { zip ->
            for ((name, bytes) in entries) {
                zip.putNextEntry(ZipEntry(name))
                zip.write(bytes)
                zip.closeEntry()
            }
        }
        return out.toByteArray()
    }

    private fun raster(format: String) = ByteArrayOutputStream().apply {
        check(ImageIO.write(BufferedImage(2, 3, BufferedImage.TYPE_INT_RGB), format, this))
    }.toByteArray()

    private val html = "<p>A cover</p>".encodeToByteArray()

    @Test fun wrappedComponentReopensOnAnotherDeviceWithItsOriginalZipAndNestedAssets() = temporary { store, root ->
        val png = raster("png")
        val archive = pack(
            "Example/" to byteArrayOf(), "Example/index.html" to html, "Example/tuner.html" to html,
            "Example/static/modules/paint.mjs" to "export default 1".encodeToByteArray(),
            "Example/static/styles/main.css" to "p {color:black}".encodeToByteArray(),
            "Example/poster.png" to png, "Example/depth.png" to png,
        )
        val id = store.install(archive, "component.zip")
        assertEquals(MessageDigest.getInstance("SHA-256").digest(archive).joinToString("") { "%02x".format(it) }, id)
        assertEquals(id, store.install(archive, "other-name.ZIP"))
        assertEquals(listOf("$id.zip"), root.list()!!.toList())
        val reopened = GuideArtworkStore(root)
        assertTrue(reopened.installed(id))
        assertTrue(reopened.hasTuner(id))
        assertContentEquals(archive, reopened.export(id))
        assertContentEquals(png, reopened.poster(id))
        assertContentEquals(png, reopened.depth(id))
        assertContentEquals(html, reopened.files(id).getValue("index.html"))
        assertEquals("export default 1", reopened.files(id).getValue("static/modules/paint.mjs").decodeToString())
        temporary { second, _ ->
            assertFalse(second.installed(id))
            assertEquals(id, second.install(reopened.export(id), "restored.zip"))
            assertTrue(second.hasTuner(id))
        }
    }

    @Test fun inlineImagesUseTheSameCheckedPackAndDoNotReplaceTheCover() = temporary { store, _ ->
        val photo = raster("jpeg")
        val cover = raster("png")
        val id = store.install(pack("poster.png" to cover, "sample.jpg" to photo,
            "bad.png" to html, "large.png" to raster("png").apply { this[17] = 1 },
            "nested/photo.jpg" to photo, "index.html" to html), "art.zip")
        val files = store.files(id)
        assertContentEquals(cover, store.poster(id))
        assertContentEquals(photo, store.illustration(id, "sample.jpg"))
        assertContentEquals(photo, store.illustration(files, "sample.jpg"))
        for (name in listOf("bad.png", "large.png", "missing.png", "index.html", "nested/photo.jpg")) {
            assertNull(store.illustration(id, name))
            assertNull(store.illustration(files, name))
        }
    }

    @Test fun standaloneCodeAndLooseFilesNeedNoSpecialFilenames() = temporary { store, _ ->
        assertTrue(store.files("").isEmpty())
        assertNull(store.depth(""))
        val id = store.install(html, "Component.HTML")
        assertEquals(id, store.install(html, "Other.htm"))
        assertTrue(id != store.install("revised".encodeToByteArray(), "Component.HTML"))
        assertContentEquals(html, store.files(id).getValue("index.html"))
        assertFalse(store.hasTuner(id))
        assertNull(store.depth(id))
        assertFails { store.poster(id) }
        val webp = Base64.getDecoder().decode("UklGRiIAAABXRUJQVlA4IBYAAAAwAQCdASoBAAEADsD+JaQAA3AAAAAA")
        for ((ext, bytes) in listOf("png" to raster("png"), "jpg" to raster("jpeg"), "jpeg" to raster("jpeg"), "webp" to webp)) {
            val one = store.install(bytes, "Image.$ext")
            assertContentEquals(bytes, store.poster(one))
            assertEquals(setOf("poster.$ext"), store.files(one).keys)
            assertEquals(one, store.install(store.export(one), "restored.zip"))
        }
        val assets = store.install(pack("fonts/guide.woff2" to byteArrayOf(1)), "assets.zip")
        assertEquals(setOf("fonts/guide.woff2"), store.files(assets).keys)
    }

    @Test fun rejectUnsafePathsMalformedPacksAndOversizedTexturesBeforePublishing() = temporary { store, root ->
        for (path in listOf("../a.js", "source/../b.css", "./c.mjs", "a//b.png", "/absolute.txt", "c:\\art.png", "%2e%2e/a.txt", "bad.exe")) {
            assertFails(path) { store.install(pack(path to html), "test.zip") }
        }
        assertFails { store.install(pack("index.html" to html, "INDEX.HTML" to html), "test.zip") }
        assertFails { store.install(pack("nested/index.html" to html).dropLast(8).toByteArray(), "broken.zip") }
        assertFails { store.install(pack("depth.png" to html), "bad.zip") }
        assertFails { store.install(raster("png").apply { this[17] = 1 }, "too-wide.png") }
        assertFails { store.install(raster("png"), "unknown.bin") }
        assertFails { store.install(byteArrayOf(), "empty.html") }
        assertTrue(root.list()!!.isEmpty())
    }

    @Test fun capCountAndActualDecodedBytesIncludingFilesThePosterSkips() = temporary { store, root ->
        assertFails { store.install(ByteArray(24 * 1024 * 1024 + 1), "large.zip") }
        assertFails { store.install(pack(*Array(129) { "$it.js" to html }), "many.zip") }
        val chunk = ByteArray(1024 * 1024)
        val large = pack(*Array(41) { "$it.bin" to chunk })
        assertTrue(large.size < chunk.size)
        assertFails { store.install(large, "expanded.zip") }
        assertTrue(root.list()!!.isEmpty())
    }

    @Test fun invalidOrDamagedIdentifiersAreNeverInterpretedAsPaths() = temporary { store, root ->
        for (id in listOf("../elsewhere", "file:///file.zip", "f".repeat(64), "A".repeat(64))) {
            assertFalse(store.installed(id))
            assertFalse(store.hasTuner(id))
            assertFails { store.export(id) }
            assertFails { store.files(id) }
        }
        val id = store.install(html, "cover.html")
        val saved = File(root, "$id.zip")
        saved.writeBytes(byteArrayOf(1, 2))
        assertFalse(store.installed(id))
        assertFails { store.files(id) }
        assertFails { store.install(html, "cover.html") }
        assertContentEquals(byteArrayOf(1, 2), saved.readBytes())
    }
}

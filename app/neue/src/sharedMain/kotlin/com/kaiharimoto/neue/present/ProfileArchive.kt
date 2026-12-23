package com.kaiharimoto.neue.present

import com.kaiharimoto.mastertool.core.present.Geometry
import com.kaiharimoto.mastertool.core.present.PresentCodec
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.ProfileInputs
import com.kaiharimoto.mastertool.core.present.ProfilePlan
import com.kaiharimoto.mastertool.core.present.pictureCards
import com.kaiharimoto.mastertool.core.present.pictureNames
import com.kaiharimoto.mastertool.core.present.stage.SlideCamera
import com.kaiharimoto.neue.platform.PICTURE_EXTENSIONS
import com.kaiharimoto.neue.platform.decodePicture
import com.kaiharimoto.neue.platform.encodedPictureSize
import java.io.ByteArrayOutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipInputStream
import java.util.zip.ZipOutputStream
import kotlinx.serialization.json.Json

/**
 * The authoring exchange (profile.json + named artwork) and the editable, offline travel file
 * (presentation.json + its own content-addressed media) share a bounded ZIP reader. No extraction,
 * external URLs, absolute paths, archive-supplied output names, or recursive packages.
 */
internal object ProfileArchive {
    const val EXT = "neuepresent"
    private const val PROFILE = "profile.json"
    private const val DOCUMENT = "presentation.json"
    private const val JSON_MAX = 8 * 1024 * 1024
    private const val IMAGE_MAX = 16 * 1024 * 1024
    private const val LIMIT = 96 * 1024 * 1024
    private const val FILES = 512

    data class Input(
        val plan: ProfilePlan? = null,
        val document: Presentation? = null,
        val assets: Map<String, ByteArray> = emptyMap(),
    ) {
        fun keys(): Map<String, String> = if (plan == null) assets.keys.associateWith { it }
        else assets.mapValues { (key, bytes) -> PresentFiles.mediaName(bytes, key.substringAfterLast('.')) }
    }

    private val strict = Json { explicitNulls = false }

    private fun validate(p: Presentation) {
        require(p.version == 1) { "This presentation needs a different version of Present." }
        require(p.name.isNotBlank() && p.slides.size in 1..500) { "Choose a named presentation with 1 to 500 slides." }
        require(p.slides.map { it.id }.distinct().size == p.slides.size) { "Two slides have the same ID." }
        p.slides.forEachIndexed { i, slide ->
            require(slide.id.isNotBlank() && slide.elements.size <= 500 &&
                slide.elements.all { it.id.isNotBlank() && it.cards.size <= 500 } &&
                slide.elements.map { it.id }.distinct().size == slide.elements.size) { "Check the items on slide ${i + 1}." }
        }
        val cards = p.pictureCards()
        require(cards.size <= FILES && p.cardMedia.keys == cards) { "Some prints are missing. Attach all card pictures and export again." }
        require(p.pictureNames().all { PresentFiles.validMedia(it) && it.substringAfterLast('.') in PICTURE_EXTENSIONS }) {
            "A picture name is invalid."
        }
    }

    fun read(bytes: ByteArray): Input {
        require(bytes.isNotEmpty() && bytes.size <= LIMIT) { "Choose a profile or travel file up to 96 MB." }
        if (bytes[0] != 80.toByte() || bytes.getOrNull(1) != 75.toByte()) {
            require(bytes.size <= JSON_MAX) { "Choose a profile outline up to 8 MB." }
            val raw = bytes.decodeToString(throwOnInvalidSequence = true)
            require(!raw.take(160).contains("neue-brief/1")) { "This is an assistant brief. Import the edited startingPlan as a .profile.json file." }
            return Input(plan = ProfilePlan.read(raw))
        }
        val entries = linkedMapOf<String, ByteArray>()
        var total = 0
        var count = 0
        val block = ByteArray(16_384)
        ZipInputStream(bytes.inputStream()).use { stream ->
            while (true) {
                val entry = stream.nextEntry ?: break
                require(++count <= FILES + 2) { "Too many pictures." }
                val path = entry.name
                if (entry.isDirectory && path in setOf("media/", "artwork/")) {
                    require(stream.read() == -1) { "Unexpected directory data." }
                    continue
                }
                val json = path == PROFILE || path == DOCUMENT
                require(json || (path.startsWith("artwork/") && ProfileInputs.IMAGE_KEY.matches(path.removePrefix("artwork/"))) ||
                    (path.startsWith("media/") && PresentFiles.validMedia(path.removePrefix("media/")))) {
                    "Choose a file with profile.json and artwork, or an exported travel copy."
                }
                require(path !in entries) { "Duplicate entry $path." }
                val buffer = ByteArrayOutputStream()
                val max = if (json) JSON_MAX else IMAGE_MAX
                while (true) {
                    val n = stream.read(block)
                    if (n < 0) break
                    total += n
                    require(total <= LIMIT && buffer.size() + n <= max) { "The archive exceeds the file limit at $path." }
                    buffer.write(block, 0, n)
                }
                entries[path] = buffer.toByteArray()
            }
        }
        val plan = entries.remove(PROFILE)?.let { ProfilePlan.read(it.decodeToString(throwOnInvalidSequence = true)) }
        val doc = entries.remove(DOCUMENT)?.let {
            // A travel copy must be exact. The editor's crash-recovery decoder may discard a broken slide.
            strict.decodeFromString(Presentation.serializer(), it.decodeToString(throwOnInvalidSequence = true))
        }
        require((plan == null) != (doc == null)) { "Use one profile outline or one travel copy." }
        val prefix = if (plan != null) "artwork/" else "media/"
        val expected = plan?.pages?.flatMap { it.pictures() }?.toSet()
            ?: requireNotNull(doc).also(::validate).pictureNames()
        val needed = expected.mapTo(mutableSetOf()) { prefix + it }
        require(entries.keys == needed) {
            val missing = needed - entries.keys
            if (missing.isNotEmpty()) "Missing ${missing.first()}." else "Unused file ${(entries.keys - needed).first()}."
        }
        for ((path, data) in entries) {
            if (doc != null) require(path == prefix + PresentFiles.mediaName(data, path.substringAfterLast('.'))) {
                "Damaged picture $path. Export the travel copy again."
            }
            checkPicture(data, path)
        }
        return Input(plan, doc?.let(Geometry::sane)?.let(SlideCamera::fold), entries.mapKeys { it.key.removePrefix(prefix) })
    }

    private fun checkPicture(bytes: ByteArray, name: String) {
        require(bytes.size in 1..IMAGE_MAX) { "Use a picture up to 16 MB for $name." }
        val (width, height) = requireNotNull(encodedPictureSize(bytes)) { "Could not read $name." }
        require(width in 1..8192 && height in 1..8192 && width.toLong() * height <= 24_000_000L) {
            "Resize $name to at most 8192 pixels per side and 24 megapixels."
        }
        requireNotNull(decodePicture(bytes)) { "Could not decode $name." }
    }

    /** Only the referenced files travel. Never copy the whole library, a guide, recording, or local paths. */
    fun pack(p: Presentation, load: (String) -> ByteArray): ByteArray {
        validate(p)
        val pictures = p.pictureNames().sorted()
        require(pictures.size <= FILES) { "Too many pictures for one travel file." }
        val out = ByteArrayOutputStream()
        val json = PresentCodec.encode(p).encodeToByteArray()
        var total = json.size
        require(total <= JSON_MAX) { "The presentation exceeds 8 MB of text." }
        ZipOutputStream(out).use { stream ->
            fun add(path: String, data: ByteArray) {
                stream.putNextEntry(ZipEntry(path).apply { time = 0 })
                stream.write(data)
                stream.closeEntry()
            }
            add(DOCUMENT, json)
            for (key in pictures) {
                val data = load(key)
                total += data.size
                require(total <= LIMIT) { "Reduce picture sizes to fit 96 MB." }
                require(PresentFiles.mediaName(data, key.substringAfterLast('.')) == key) { "Damaged picture $key." }
                checkPicture(data, key)
                add("media/$key", data)
            }
        }
        require(out.size() <= LIMIT) { "The travel file exceeds 96 MB." }
        return out.toByteArray()
    }
}

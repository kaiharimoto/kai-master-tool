package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.files.WholeFiles
import com.kaiharimoto.neue.platform.Platform
import java.io.ByteArrayOutputStream
import java.io.DataInputStream
import java.io.File
import java.nio.file.Files
import java.nio.file.LinkOption.NOFOLLOW_LINKS
import java.nio.file.Path
import java.nio.file.StandardCopyOption.ATOMIC_MOVE
import java.security.MessageDigest
import java.util.zip.ZipEntry
import java.util.zip.ZipFile
import java.util.zip.ZipInputStream
import java.util.zip.ZipOutputStream

/** A book references private artwork by digest. No package entry ever becomes a filesystem path.
 * Call from an IO dispatcher. A synced book can carry a reference to one immutable archive. */
internal object GuideArtwork {
    internal val store by lazy { GuideArtworkStore(File(Platform.dataDir, "guide-art")) }

    fun installed(id: String) = store.installed(id)
    fun hasTuner(id: String) = store.hasTuner(id)
    fun install(bytes: ByteArray, name: String) = store.install(bytes, name)
    fun export(id: String) = store.export(id)
    fun depth(id: String) = store.depth(id)
    fun poster(id: String) = store.poster(id)
    fun files(id: String) = store.files(id)
}

internal class GuideArtworkStore(private val directory: File) {
    private val root = directory.toPath()

    private fun archive(id: String): Path {
        require(ID.matches(id)) { "Choose an imported art pack." }
        require(!Files.isSymbolicLink(root)) { "The artwork folder must be local." }
        return root.resolve("$id.zip")
    }

    fun installed(id: String): Boolean = ID.matches(id) && runCatching { export(id) }.isSuccess
    fun hasTuner(id: String): Boolean = ID.matches(id) && runCatching {
        "tuner.html" in unpack(export(id), emptySet())
    }.getOrDefault(false)

    fun depth(id: String): ByteArray? = if (id.isBlank()) null else unpack(export(id), setOf("depth.png"))["depth.png"]

    fun poster(id: String): ByteArray {
        val images = unpack(export(id), POSTERS)
        return POSTERS.firstNotNullOfOrNull { images[it] } ?: error("This art pack has no still cover.")
    }

    fun files(id: String): Map<String, ByteArray> = if (id.isBlank()) emptyMap() else unpack(export(id))

    /** Native readers load only the requested raster. HTML export reuses the already unpacked cover. */
    fun illustration(id: String, name: String): ByteArray? =
        illustration(unpack(export(id), setOf(name.lowercase())), name)

    fun illustration(bundle: Map<String, ByteArray>, name: String): ByteArray? {
        if ('/' in name || '\\' in name || name.substringAfterLast('.').lowercase() !in setOf("png", "jpg", "jpeg", "webp")) return null
        val bytes = bundle[name] ?: return null
        return runCatching { validateImage(name.lowercase(), bytes); bytes }.getOrNull()
    }

    /** Read the exact content that we hash, including for the native poster and depth map. */
    fun export(id: String): ByteArray {
        val file = archive(id)
        require(Files.isRegularFile(file, NOFOLLOW_LINKS)) { "Import this guide’s art pack on this device." }
        val size = Files.size(file)
        require(size in 1L..PACK_LIMIT.toLong()) { "The saved art pack has an invalid size." }
        val bytes = ByteArray(size.toInt())
        DataInputStream(Files.newInputStream(file, NOFOLLOW_LINKS)).use { input ->
            input.readFully(bytes)
            require(input.read() == -1 && digest(bytes) == id) { "The saved art pack has changed." }
        }
        return bytes
    }

    @Synchronized
    fun install(bytes: ByteArray, name: String): String = importPack(bytes, name, null)

    /** A remote blob must match the book's exact digest before it can enter the local library. */
    @Synchronized
    fun installSynced(id: String, bytes: ByteArray) {
        require(ID.matches(id)) { "Invalid guide artwork reference." }
        importPack(bytes, "art.zip", id)
    }

    /** Check even a manually copied archive before sharing it. Never enumerate the art folder. */
    fun exportSynced(id: String): ByteArray = export(id).also { validatePack(archive(id), it) }

    private fun importPack(bytes: ByteArray, name: String, expected: String?): String {
        require(bytes.size in 1..PACK_LIMIT) { "Choose a nonempty file up to 24 MiB." }
        val pack = when (val ext = name.substringAfterLast('.', "").lowercase()) {
            "zip" -> bytes.copyOf()
            "html", "htm" -> wrap("index.html", bytes)
            "png", "webp", "jpg", "jpeg" -> wrap("poster.$ext", bytes)
            else -> throw IllegalArgumentException("Choose a ZIP, HTML, PNG, WebP or JPEG file.")
        }
        require(pack.size <= PACK_LIMIT) { "The art pack must fit in 24 MiB." }
        val id = digest(pack)
        require(expected == null || expected == id) { "Guide artwork did not match the book." }
        val file = archive(id)
        if (Files.exists(file, NOFOLLOW_LINKS)) {
            export(id) // Never replace a different file, even if the name matches.
            return id
        }
        Files.createDirectories(root)
        val temporary = Files.createTempFile(root, ".pack-", ".tmp")
        try {
            temporary.toFile().outputStream().use {
                it.write(pack)
                WholeFiles.flush(it, file.toFile())
            }
            validatePack(temporary, pack)
            Files.move(temporary, file, ATOMIC_MOVE)
        } finally {
            Files.deleteIfExists(temporary)
        }
        return id
    }

    // Check the central directory as well as the streamed entries, including truncated archives.
    private fun validatePack(file: Path, pack: ByteArray) {
        ZipFile(file.toFile()).use { zip ->
            require(zip.size() in 1..ENTRY_LIMIT) { "An art pack holds up to 128 entries." }
            val entries = zip.entries().asSequence().associateBy { it.name }
            require(entries.size == zip.size()) { "Keep just one copy of each file in the art pack." }
            unpack(pack, POSTERS + "depth.png", entries)
        }
    }

    /** Only keep the requested bytes in memory. Count actual decoded bytes, even for discarded entries. */
    private fun unpack(
        bytes: ByteArray,
        wanted: Set<String>? = null,
        index: Map<String, ZipEntry>? = null,
    ): Map<String, ByteArray> {
        val files = linkedMapOf<String, ByteArray>()
        val names = mutableSetOf<String>()
        var remaining = DECODED_LIMIT
        val buffer = ByteArray(16 * 1024)
        ZipInputStream(bytes.inputStream()).use { input ->
            while (true) {
                val entry = input.nextEntry ?: break
                val name = entry.name.removeSuffix("/")
                require(names.size < ENTRY_LIMIT && names.add(name.lowercase())) { "Too many files or repeated names in the art pack." }
                require(name.length in 1..512 && name.split('/').all { validSegment(it) }) { "Use relative asset names without dot segments." }
                val leaf = name.substringAfterLast('/')
                val skip = entry.isDirectory || name.startsWith("__MACOSX/") || leaf == ".DS_Store" || leaf == "Thumbs.db"
                require(skip || leaf.substringAfterLast('.', "").lowercase() in TYPES) { "Unsupported file in the art pack." }
                val keep = !skip && (wanted == null || leaf.lowercase() in wanted)
                val out = if (keep) ByteArrayOutputStream() else null
                require(entry.size <= remaining) { "Expanded artwork exceeds 40 MiB." }
                while (true) {
                    val count = input.read(buffer)
                    if (count < 0) break
                    remaining -= count
                    require(remaining >= 0) { "Expanded artwork exceeds 40 MiB." }
                    out?.write(buffer, 0, count)
                }
                if (index != null) {
                    val indexed = index[entry.name]
                    require(indexed != null && indexed.crc == entry.crc && indexed.size == entry.size) { "The art pack is incomplete." }
                }
                if (!skip) files[name] = out?.toByteArray() ?: EMPTY
            }
        }
        require(files.isNotEmpty() && (index == null || names.size == index.size)) { "Choose a complete art pack with at least one file." }
        // Strip the wrapper created by compressing a folder. Keep paths inside the component intact.
        val folder = files.keys.first().substringBefore('/') + "/"
        val strip = files.keys.all { it.startsWith(folder) } && files.keys.any { it.removePrefix(folder).lowercase() in ROOT_FILES }
        val normalized = files.mapKeys { (name, _) ->
            val path = if (strip) name.removePrefix(folder) else name
            path.lowercase().takeIf { it in ROOT_FILES } ?: path
        }
        for (file in POSTERS + "depth.png") {
            if (wanted == null || file in wanted) normalized[file]?.let { validateImage(file, it) }
        }
        return normalized
    }

    private fun validSegment(segment: String): Boolean =
        segment.isNotBlank() && !segment.endsWith('.') && !segment.endsWith(' ') &&
            segment.none { it.isISOControl() || it in "\\:?#%<>\"|*" }

    private fun wrap(name: String, bytes: ByteArray): ByteArray {
        val out = ByteArrayOutputStream()
        ZipOutputStream(out).use { zip ->
            zip.putNextEntry(ZipEntry(name).apply { time = 0L })
            zip.write(bytes)
            zip.closeEntry()
        }
        return out.toByteArray()
    }

    private fun digest(bytes: ByteArray) = MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }

    /** Bound native texture allocations before either platform tries to decode a poster. */
    private fun validateImage(name: String, bytes: ByteArray) {
        fun at(i: Int) = bytes[i].toInt() and 255
        fun big(i: Int) = at(i) * 256 + at(i + 1)
        fun little(i: Int) = at(i) + at(i + 1) * 256
        fun tag(i: Int) = bytes.decodeToString(i, i + 4)
        val invalid = "Choose a valid PNG, WebP or JPEG image."
        require(bytes.size >= 24) { invalid }
        val (w, h) = when (name.substringAfterLast('.')) {
            "png" -> {
                require(at(0) == 137 && tag(1) == "PNG\r" && big(5) == 0x0a1a && at(7) == 10 && tag(12) == "IHDR") { invalid }
                (big(16) * 65536 + big(18)) to (big(20) * 65536 + big(22))
            }
            "webp" -> {
                require(bytes.size >= 30 && tag(0) == "RIFF" && tag(8) == "WEBP") { invalid }
                when (tag(12)) {
                    "VP8 " -> (little(26) and 16383) to (little(28) and 16383)
                    "VP8L" -> (1 + (little(21) and 16383)) to (1 + ((little(22) shr 6) or ((at(24) and 15) shl 10)))
                    "VP8X" -> (1 + little(24) + at(26) * 65536) to (1 + little(27) + at(29) * 65536)
                    else -> throw IllegalArgumentException(invalid)
                }
            }
            else -> {
                require(big(0) == 0xffd8) { invalid }
                var i = 2
                while (i + 9 <= bytes.size && at(i) == 255) {
                    val code = at(i + 1)
                    if (code == 255) { i++; continue }
                    if (code in 0xc0..0xcf && code !in listOf(0xc4, 0xc8, 0xcc)) break
                    val length = big(i + 2)
                    require(length >= 2 && code != 0xda && code != 0xd9) { invalid }
                    i += length + 2
                }
                require(i + 9 <= bytes.size && at(i) == 255) { invalid }
                big(i + 7) to big(i + 5)
            }
        }
        require(w in 1..8192 && h in 1..8192 && w.toLong() * h <= 16_777_216L) {
            "Keep each poster or depth map within 8192 pixels per side and 16 megapixels."
        }
    }

    private companion object {
        const val PACK_LIMIT = 24 * 1024 * 1024
        const val DECODED_LIMIT = 40 * 1024 * 1024
        const val ENTRY_LIMIT = 128
        val ID = Regex("[0-9a-f]{64}")
        val EMPTY = ByteArray(0)
        val POSTERS = linkedSetOf("poster.webp", "poster.png", "poster.jpg", "poster.jpeg")
        val ROOT_FILES = POSTERS + setOf("index.html", "tuner.html", "depth.png")
        val TYPES = ("html htm css js mjs json glsl vert frag wgsl wasm bin glb gltf obj mtl " +
            "png webp jpeg jpg svg gif avif ico woff woff2 ttf otf webm mp4 m4v mp3 ogg oga wav m4a aac flac opus txt vtt").split(' ').toSet()
    }
}

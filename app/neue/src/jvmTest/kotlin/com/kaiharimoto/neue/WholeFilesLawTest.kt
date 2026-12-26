package com.kaiharimoto.neue

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * A file takes another's place through `core/files/WholeFiles.kt` and nowhere else (B1082). On Windows a rename never goes over a file
 * that is there, so a way of one's own ends in deleting the old file first; it is gone then if the app ends, or while another program
 * still holds it. What moves a file by itself is listed, with how often and why it may.
 */
class WholeFilesLawTest {
    private val may = mapOf(
        // To a name nothing has.
        "ClassArchiveCare.kt" to 1, "DamagedDatabase.kt" to 2, "Worlds.kt" to 1,
        // A folder of pictures, kept beside itself until the new one is whole.
        "CourseStudies.kt" to 6,
        // A folder with nothing in it, given the capitals it is asked for by (B1064).
        "FolderNames.kt" to 1,
        // Already in one step: a picture that can be fetched again, a guide's file under its own lock, and the pack a guide names.
        "ArtLibrary.kt" to 1, "GuideSyncFiles.kt" to 1, "GuideArtwork.kt" to 1,
        // Android's keys, where a rename goes over the old file; and the keys' folder moved once.
        "SealedKeys.kt" to 3, "PrivateFolders.kt" to 2,
        // A log turned over, whose older half is given up.
        "DiagnosticLog.kt" to 1, "OperatorCenter.kt" to 1, "Main.kt" to 1,
    )

    @Test
    fun aFileTakesAnothersPlaceInOneWayAlone() {
        val roots = listOf("src/sharedMain", "src/jvmMain", "src/commonMain", "../core/src/jvmMain", "../builder/src", "../table/src").map(::File).filter { it.isDirectory }
        val moves = Regex("""\.renameTo\(|\bFiles\.move\(""")
        val found = roots.flatMap { it.walkTopDown().filter { f -> f.extension == "kt" && f.name != "WholeFiles.kt" && "Test" !in f.path } }
            .associate { f -> f.name to f.readLines().map { it.substringBefore("//").trim() }.filterNot { it.startsWith("import ") || it.startsWith("*") }.sumOf { moves.findAll(it).count() } }
            .filterValues { it > 0 }
        assertEquals(may.toSortedMap(), found.toSortedMap(), "a file put in another's place is written with writeWhole, or by WholeFiles.place")
    }
}

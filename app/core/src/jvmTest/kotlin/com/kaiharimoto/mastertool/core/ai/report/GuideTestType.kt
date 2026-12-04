package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.BookType
import com.kaiharimoto.mastertool.core.ai.report.book.Faces
import com.kaiharimoto.mastertool.core.ai.report.book.Weight
import com.kaiharimoto.mastertool.core.pdf.TrueType
import java.io.File

/** The guide's family as the app ships it (FORMAT.md §10): Instrument Sans from `:neue`, Inter from `:table` for what it lacks. */
object GuideTestType {
    private fun file(module: String, name: String) = File("../$module/src/commonMain/composeResources/font/$name.ttf").readBytes()

    val regularBytes = file("neue", "guide_instrumentsans_regular")
    val mediumBytes = file("neue", "guide_instrumentsans_medium")
    val interRegular = file("table", "inter_regular")
    val interMedium = file("table", "inter_medium")

    val type = BookType(
        TrueType(regularBytes), TrueType(mediumBytes),
        fallbackRegular = TrueType(interRegular), fallbackMedium = TrueType(interMedium),
    )
    val faces = Faces.of(type)

    /** What the HTML embeds: the family, and the fallback when the page needs it. */
    val raw = mapOf(Weight.REGULAR to regularBytes, Weight.MEDIUM to mediumBytes)
    val fallback = mapOf(Weight.REGULAR to interRegular, Weight.MEDIUM to interMedium)
}

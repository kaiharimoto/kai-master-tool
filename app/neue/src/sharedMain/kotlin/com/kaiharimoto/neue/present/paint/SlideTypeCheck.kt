package com.kaiharimoto.neue.present.paint

import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.unit.Density
import com.kaiharimoto.mastertool.core.present.Element
import com.kaiharimoto.mastertool.core.present.Geometry
import com.kaiharimoto.mastertool.core.present.ProfileReview
import com.kaiharimoto.mastertool.core.present.ai.PresentReport
import com.kaiharimoto.mastertool.core.present.play.CompiledShow
import kotlin.math.roundToInt

/** Inspect the type that reaches a 1080p audience using the painter's actual font, tracking, wrap and fit. */
internal object SlideTypeCheck {
    data class Measure(
        val item: Element, val fit: Float, val size: Float, val overflows: Boolean, val lines: List<String>,
    ) {
        fun issue(): String? {
            val subject = item.name.ifBlank { item.plainText.lineSequence().firstOrNull().orEmpty().take(40) }.ifBlank { "Text" }
            return when {
                overflows -> "$subject does not fit. Widen the text box or split the explanation."
                size < PresentReport.SMALLEST -> "$subject reads at ${size.roundToInt()} px. Give it more room."
                fit < 0.76f -> "$subject shrinks to ${(fit * 100).roundToInt()}%. Check the line breaks."
                else -> null
            }
        }
    }

    fun measure(measurer: TextMeasurer, ctx: SlideContext, show: CompiledShow, i: Int, density: Density = Density(1f)): List<Measure> {
        val stage = show.stage(i)
        return show.slides[i].elements.filter { it.type == Element.TEXT && it.plainText.isNotBlank() }.map { e ->
            val box = Geometry.box(e, stage)
            val w = (box.w - 2 * e.padding).roundToInt().coerceIn(1, MAX_MEASURE)
            val h = (box.h - 2 * e.padding).roundToInt().coerceIn(0, MAX_MEASURE)
            val (ratio, result) = fitOf(measurer, { fit -> styledText(ctx, e.paras, e.role, 1f, fit, density) },
                w, h, e.fit == Element.FIT_SHRINK)
            val look = roleLook(e.role, ctx.theme)
            val smallest = e.paras.flatMap { it.runs }.minOfOrNull { it.style.size ?: look.size } ?: look.size
            val text = result.layoutInput.text.text
            val lines = List(result.lineCount) {
                text.substring(result.getLineStart(it), result.getLineEnd(it, visibleEnd = true))
            }
            Measure(e, ratio, smallest * ratio, result.size.height > h || result.hasVisualOverflow, lines)
        }
    }

    fun findings(measures: List<Measure>, i: Int) = measures.mapNotNull { it.issue()?.let { text -> ProfileReview.Finding(i, text) } }
}

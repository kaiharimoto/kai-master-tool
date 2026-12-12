package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.findRootCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideCardIndex
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.neue.NeueState
import com.kaiharimoto.neue.Viewing
import com.kaiharimoto.neue.builder.CardHeading
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.holdOver
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.theme.NuGrid
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.delay

internal val LocalGuideReferences = staticCompositionLocalOf<GuideReferences?> { null }

internal data class GuideTopic(val id: Int, val name: String, val description: String, val card: Card? = null)
internal class GuidePreview(val topic: GuideTopic, val onLeft: Boolean)

/** One set of names and destinations per book. Artwork and typeset words open the same viewer. */
internal class GuideReferences(
    private val book: GuideBook,
    val index: GuideCardIndex,
    private val cards: CardIndex,
    private val neue: NeueState,
    private val jump: (GuidePassage, Int) -> Unit,
) {
    var preview by mutableStateOf<GuidePreview?>(null)
    var archetype by mutableStateOf<GuideTopic?>(null)

    fun topic(tag: String): GuideTopic? {
        val id = when {
            tag.startsWith("entry:") -> tag.substringAfter(':').toIntOrNull()
            tag.startsWith("card:") -> tag.substringAfter(':').let { index.id(it) ?: cards.byName(it)?.id?.value }
            tag.startsWith("deck:") -> index.id(tag.substringAfter(':'))?.takeIf { it < 0 }
            else -> null
        } ?: return null
        if (id < 0) {
            val name = index.archetypes[id] ?: return null
            return GuideTopic(id, name, book.archetypes[name].orEmpty())
        }
        val card = cards.byId(CardId(id)) ?: return null
        return GuideTopic(id, card.name, card.description.ifBlank { "No card text." }, card)
    }

    fun open(topic: GuideTopic) {
        preview = null
        if (topic.card == null) archetype = topic
        else neue.viewing = Viewing(topic.card, null, 0) { Passages(topic) }
    }

    @Composable
    fun Passages(topic: GuideTopic) {
        val passages = remember(topic.id) { guidePassages(book, index, topic.id) }
        if (passages.isEmpty()) return
        Column(Modifier.fillMaxWidth()) {
            Label("In this guide", quiet = true)
            var previous = ""
            for (p in passages) {
                if (previous != p.group) Words(p.heading, Modifier.padding(top = 16.dp), medium = true)
                previous = p.group
                Row(
                    Modifier.fillMaxWidth().heightIn(min = if (LocalTouchFirst.current) 48.dp else NuGrid.line)
                        .cursorPointer(caption = "Go to passage", label = p.excerpt, showsWords = true)
                        .muClickable {
                            archetype = null
                            neue.viewing = null
                            jump(p, topic.id)
                        }
                        .padding(vertical = 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Words(p.excerpt, Modifier.weight(1f), maxLines = 3)
                    Words("→")
                }
            }
        }
    }
}

internal data class GuidePassage(val group: String, val heading: String, val destination: String, val excerpt: String)

/** A multi-row block (card notes, a sequence of steps) should land on its row for this card. */
internal fun Drawing.mentions(index: GuideCardIndex, id: Int): Boolean {
    val text = StringBuilder()
    for (op in flat()) {
        when (op) {
            is Drawing.Text -> text.append(op.text).append(' ')
            is Drawing.Artwork -> if (index.id(op.name) == id) return true
            is Drawing.Card -> if (index.id(op.name) == id) return true
            else -> Unit
        }
    }
    return index.matches(text.toString()).any { it.cardId == id }
}

/** A passage is one landing. Repeated names in one paragraph share it. A heading has its own landing. */
internal fun guidePassages(book: GuideBook, index: GuideCardIndex, id: Int): List<GuidePassage> {
    val chapters = book.chapters.associateBy { it.id }
    return index.mentions.asSequence().filter { it.cardId == id }.map { m ->
        val chapter = chapters[m.chapterId]
        val section = chapter?.sections?.firstOrNull { it.id == m.sectionId }
        val group = section?.id ?: chapter?.id ?: "cover"
        val heading = listOfNotNull(chapter?.title, section?.title).filter { it.isNotBlank() }.joinToString(" · ")
        GuidePassage(group, heading.ifBlank { book.title }, m.blockId.ifBlank { group }, m.excerpt.ifBlank { m.name })
    }.distinctBy { it.destination }.toList()
}

/** Keep the hit area on the original drawing. The desktop preview has no input layer of its own. */
@Composable
internal fun GuideTarget(modifier: Modifier, refs: GuideReferences, topic: GuideTopic) {
    val source = remember { MutableInteractionSource() }
    val hovered by source.collectIsHoveredAsState()
    val show = hovered && !LocalTouchFirst.current
    var onLeft by remember { mutableStateOf(false) }
    if (show) {
        LaunchedEffect(refs, topic) {
            delay(300)
            val shown = GuidePreview(topic, onLeft)
            refs.preview = shown
            try {
                awaitCancellation()
            } finally {
                if (refs.preview === shown) refs.preview = null
            }
        }
    }
    Box(
        modifier.then(
            if (show) Modifier.onGloballyPositioned {
                onLeft = it.positionInRoot().x + it.size.width / 2 > it.findRootCoordinates().size.width / 2
            } else Modifier,
        ).cursorPointer(caption = "Open", label = topic.name)
            .muClickable(interactionSource = source) { refs.open(topic) },
    )
}

@Composable
internal fun GuideReferenceOverlay(refs: GuideReferences) {
    refs.archetype?.let { topic ->
        NuDialog(topic.name, onDismiss = { refs.archetype = null }) {
            if (topic.description.isNotBlank()) Words(topic.description)
            refs.Passages(topic)
        }
    }
    refs.preview?.takeIf { refs.archetype == null }?.let { shown ->
        val topic = shown.topic
        BoxWithConstraints(
            Modifier.fillMaxSize(),
            contentAlignment = if (shown.onLeft) Alignment.CenterStart else Alignment.CenterEnd,
        ) {
            Column(
                Modifier.width(minOf(NuGrid.span(4), maxWidth * 0.46f)).holdOver().padding(24.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                if (topic.card != null) CardHeading(topic.card) else Title(topic.name, maxLines = 3)
                if (topic.description.isNotBlank()) Words(topic.description)
            }
        }
    }
}

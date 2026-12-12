package com.kaiharimoto.neue.companion

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.model.Attribute
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardCategory
import com.kaiharimoto.mastertool.core.motion.LeanPose
import com.kaiharimoto.mastertool.core.motion.Tilt
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.cards.CARD_RATIO
import com.kaiharimoto.neue.cards.Foils
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.hold
import com.kaiharimoto.neue.kit.muClickable

// NeueCard derives the foil's light from this pose as well as tilting the printed surface.
// A fixed lamp catches the opposite edge when the hand dips one edge away.
internal fun Tilt.companionPose() = LeanPose(rotationX = y * 8f, rotationY = -x * 8f)

/** One card only. The detail takes the whole area previously occupied by both gallery and chooser. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun CompanionCardFace(
    h: NeueHolders,
    card: Card,
    modifier: Modifier,
    foil: Boolean,
    setFoil: (Boolean) -> Unit,
    minimize: () -> Unit,
    close: () -> Unit,
) {
    var unavailable by remember(card.id) {
        mutableStateOf(card.imageUrlSmall.isNullOrBlank() && card.imageUrl.isNullOrBlank() && h.art.fileFor(card.id.value) == null)
    }
    var text by remember(card.id) { mutableStateOf(unavailable) }
    LaunchedEffect(card.id) { if (!card.imageUrl.isNullOrBlank()) h.art.want(card) }
    val minimizeOnTap = Modifier.cursorPointer(caption = "Back to cards", label = card.name, emphasis = true)
        .muClickable(role = Role.Button, onClick = minimize)
    Column(modifier.hold()) {
        FlowRow(Modifier.fillMaxWidth().padding(horizontal = 8.dp), horizontalArrangement = Arrangement.SpaceBetween) {
            Action("Cards", minimize, caption = "Back to cards")
            if (!text) Toggle(foil, setFoil, name = "Foil", bar = true)
            Action(
                when {
                    unavailable -> "Retry image"
                    text -> "Card"
                    else -> "English text"
                },
                { unavailable = false; text = !text },
            )
            Action("Done", close, primary = true, caption = "Return to companion")
        }
        if (text) {
            EnglishText(card, Modifier.fillMaxSize().then(minimizeOnTap), unavailable)
            return@Column
        }
        // If the display is wide enough to read beside the full-height card, use the spare space.
        BoxWithConstraints(Modifier.fillMaxSize()) {
            val faceWidth = maxHeight * CARD_RATIO
            val beside = maxWidth >= faceWidth + 344.dp
            val width = minOf(maxWidth, faceWidth)
            Row(Modifier.fillMaxSize(), horizontalArrangement = Arrangement.Center) {
                val area = if (beside) Modifier.width(width) else Modifier.fillMaxWidth()
                Box(
                    area.fillMaxHeight().then(minimizeOnTap),
                    contentAlignment = Alignment.Center,
                ) {
                    val tilt = if (foil) rememberCompanionTilt() else null
                    val fit = width * (if (foil) 0.94f else 1f)
                    NeueCard(
                        card, Modifier.size(fit, fit / CARD_RATIO),
                        foil = if (foil) Foils.HOLO else Foils.OFF,
                        motion = tilt?.let { sensor -> { (sensor.value ?: Tilt.LEVEL).companionPose() } },
                        onUnavailable = { unavailable = true; text = true },
                    )
                }
                if (beside) EnglishText(card, Modifier.widthIn(max = 584.dp).fillMaxSize().then(minimizeOnTap))
            }
        }
    }
}

internal fun companionCardStats(card: Card): String {
    if (card.category != CardCategory.MONSTER) return ""
    fun stat(value: Int?) = value?.takeIf { it >= 0 }?.toString() ?: "?"
    return buildList {
        card.level?.let { add((if (card.frameType.contains("xyz", true)) "Rank " else "Level ") + it) }
        card.linkValue?.let { add("Link $it") }
        card.pendulumScale?.let { add("Scale $it") }
        add("ATK " + stat(card.atk))
        if (card.linkValue == null) add("DEF " + stat(card.def))
    }.joinToString(" · ")
}

/** The database text remains readable offline, without zooming a raster face or truncating effects. */
@Composable
private fun EnglishText(card: Card, modifier: Modifier, unavailable: Boolean = false) {
    Box(modifier, contentAlignment = Alignment.TopCenter) {
        Column(
            Modifier.widthIn(max = 584.dp).fillMaxSize().verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 24.dp),
        ) {
            if (unavailable) Label("Card image unavailable", Modifier.padding(bottom = 16.dp), quiet = true)
            Title(card.name, maxLines = Int.MAX_VALUE)
            val type = listOfNotNull(
                card.type, card.race, card.attribute.takeUnless { it == Attribute.UNKNOWN }?.name,
            ).joinToString(" · ")
            Words(type, Modifier.padding(top = 16.dp), medium = true)
            val stats = companionCardStats(card)
            if (stats.isNotEmpty()) Words(stats, Modifier.padding(top = 8.dp))
            if (card.linkMarkers.isNotEmpty()) Words(card.linkMarkers.joinToString(), Modifier.padding(top = 8.dp))
            Title(card.description.ifBlank { "No card text." }, Modifier.padding(top = 24.dp), maxLines = Int.MAX_VALUE)
            Label(card.id.value.toString().padStart(8, '0'), Modifier.padding(top = 24.dp), quiet = true)
        }
    }
}

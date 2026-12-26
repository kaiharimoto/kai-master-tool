package com.kaiharimoto.neue.cards

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.AnimationVector2D
import androidx.compose.animation.core.VectorConverter
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.isSecondaryPressed
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import coil3.compose.AsyncImagePainter
import coil3.compose.LocalPlatformContext
import coil3.memory.MemoryCache
import coil3.request.ImageRequest
import coil3.size.Precision
import com.kaiharimoto.mastertool.core.deck.BanSource
import com.kaiharimoto.mastertool.core.deck.CardMarks
import com.kaiharimoto.mastertool.core.deck.CornerMark
import com.kaiharimoto.mastertool.core.deck.DeckRules
import com.kaiharimoto.mastertool.core.input.DeskTouch
import com.kaiharimoto.mastertool.core.layout.ArtFrame
import com.kaiharimoto.mastertool.core.layout.DecodeSize
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardArt
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.mastertool.core.model.UnknownCard
import com.kaiharimoto.mastertool.core.motion.DeskLean
import com.kaiharimoto.mastertool.core.motion.LeanPose
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalTilt
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.NuText
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.kit.hold
import com.kaiharimoto.neue.kit.onPointer
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuMotion
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.theme.ink06
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** A Yu-Gi-Oh! card is 59 × 86. */
const val CARD_RATIO = 59f / 86f

/** The width of YGOPRODeck's small render. A card drawn wider than this is an upscale of it. */
private const val SMALL_WIDTH = 268

/** The width of the full-size original. */
private const val ORIGINAL_WIDTH = 813

/** How many of its own widths the eye is from a leaning card. */
private const val EYE_WIDTHS = 2.2f

/** How a card's picture is still arriving, arrived, or failed. */
private enum class ArtState { LOADING, READY, FAILED }

/**
 * A card, as Master UI §17 frames a picture.
 *
 * The art is content and keeps its colour; everything the app draws on it is
 * paper and ink. Square corners, no shadow. The foil answers the pointer,
 * because foil is light and light is what a card does when you move over it —
 * and, at kai's request and nowhere but on a card, the card itself may lean and
 * lift ([motion], `DeskLean`). Chrome never moves.
 *
 * - The picture is the full-size original when the art library has it
 *   ([LocalArtSource]), else YGOPRODeck's small render. The small one stays
 *   underneath until the original has decoded, so arriving never flashes.
 * - Each is decoded at the size the card is drawn, and decoded again when the
 *   card grows ([DecodeSize]) — Coil sizes a decode to the box as first
 *   measured and never looks again, so a card laid out small before the window
 *   was maximised stayed blurry until Settings and back rebuilt it. The sharper
 *   decode takes over from the softer one in place (its placeholder is the
 *   softer one), so it never flashes either.
 *
 * - Pending art is the plain ground at the card's own ratio; failed art is that
 *   with the name in a paper block (§17.2).
 * - The ban state is an inverted mono square, `0` `1` `2`; the copy count a
 *   paper block, `×3`, in the corner the card's own copyright line is in.
 * - Selected is the double ring: 2px ink inset 2px, a 1px paper line inside
 *   it, so it reads on light art and dark art alike.
 */
@Composable
fun NeueCard(
    card: Card,
    modifier: Modifier = Modifier,
    format: Format = Format.TCG,
    copies: Int = 0,
    selected: Boolean = false,
    dimmed: Boolean = false,
    foil: String = Foils.HOLO,
    marker: Marker? = null,
    outlined: Boolean = false,
    /** How the card is leaning this frame; read in the draw phase, so leaning never recomposes. */
    motion: (() -> LeanPose)? = null,
    /**
     * Show the artwork chip on hover, for a card printed with more than one
     * picture (1.0.16): `2/9` in the corner, a click the next art, a right-click
     * the one before.
     */
    artChip: Boolean = false,
    /**
     * Where the corner's limit mark comes from: the rules the builder checks against (`DeckBuilderState.limits`, the
     * 1.1.2 design review, finding 1) — none in Genesys, a dated list's status — else the pool's list in [format].
     */
    limits: BanSource? = null,
    /**
     * Every corner mark from the rules in force (`DeckBuilderState.marks`, the 1.1.2 design review, findings 5 and 8):
     * a card's Genesys points while Genesys is on, a failing card's `✕`, else the list's mark. Wins over [limits].
     */
    marks: CardMarks? = null,
    /** Where the card stands in the deck, for a card drawn there: only a card in the deck can wear `✕`. */
    section: DeckSection? = null,
    /** A reader can switch to printed text if neither the small render nor a local original decoded. */
    onUnavailable: (() -> Unit)? = null,
) {
    // A number the card list does not know has no picture to look for: its number, quiet, no grey box and no hatch (NEUE-UI §1).
    if (UnknownCard.holds(card)) {
        Box(modifier.selectedLine(selected).alpha(if (dimmed) 0.35f else 1f), contentAlignment = Alignment.Center) { Label(card.name, quiet = true) }
        return
    }
    // The artwork chosen for this card (1.0.14): the same card with another picture,
    // under that picture's passcode, so the originals and the name masks keep apart.
    val arts = LocalArts.current
    val custom = LocalCustomPictures.current
    val own = custom?.version
    val choice = arts[card.id.value]
    // The pool's artwork (`CardArt`), or one of the person's own pictures (`CustomArt`).
    val drawn = remember(card, choice, own) { custom?.drawn(card, choice) ?: CardArt.show(card, choice?.let(::CardId)) }
    val library = LocalArtSource.current
    if (drawn !== card && drawn.id.value > 0) LaunchedEffect(drawn.id, library) { library?.want(drawn) }
    val step = LocalArtStep.current
    val all = remember(card, own) { custom?.choices(card) ?: CardArt.arts(card).map { it.value } }
    val chip = if (artChip && step != null && all.size > 1) {
        ArtChip(all.indexOf(choice ?: card.id.value).coerceAtLeast(0) + 1, all.size) { by -> step(card, by) }
    } else {
        null
    }
    // The corner's mark, worked out on the card itself (not the artwork drawn), from the marks handed in, else the
    // list [limits] or the pool's in [format] names.
    val limitMarks = LocalLimitMarks.current
    val rules = marks ?: remember(limits, format) { CardMarks(DeckRules(format, limits = limits)) }
    val corner = rules.of(card, section, limitMarks)
    NeueCardFace(drawn, modifier, copies, selected, dimmed, foil, marker, outlined, motion, chip, corner, onUnavailable)
}

/** Steps a card's artwork: provided by the window, which owns the choice (`NeueState.stepArt`). */
val LocalArtStep = compositionLocalOf<((Card, Int) -> Unit)?> { null }

/** Which artwork is showing, [at] of [of], and how to step it. */
class ArtChip(val at: Int, val of: Int, val onStep: (Int) -> Unit)

/** The artwork chosen for each card, by the card's own passcode (`NeuePreferences.arts`). */
val LocalArts = compositionLocalOf<Map<Int, Int>> { emptyMap() }

@OptIn(ExperimentalComposeUiApi::class)
@Composable
private fun NeueCardFace(
    card: Card,
    modifier: Modifier,
    copies: Int,
    selected: Boolean,
    dimmed: Boolean,
    foil: String,
    marker: Marker?,
    outlined: Boolean,
    motion: (() -> LeanPose)?,
    artChip: ArtChip? = null,
    /** What stands in the top-left corner: a failure's `✕`, Genesys points or the list's mark ([CardMarks]). */
    corner: CornerMark? = null,
    onUnavailable: (() -> Unit)? = null,
) {
    val c = Nu.colors
    var art by remember(card.id) { mutableStateOf(ArtState.LOADING) }
    var original by remember(card.id) { mutableStateOf(ArtState.LOADING) }
    val library = LocalArtSource.current
    val names = LocalNameStyle.current
    // The decoded pictures, kept so the name can be read off whichever is showing.
    var smallImage by remember(card.id) { mutableStateOf<coil3.Image?>(null) }
    var hdImage by remember(card.id) { mutableStateOf<coil3.Image?>(null) }
    // The widest this box has been drawn, in DecodeSize's steps: 0 until it is measured,
    // then only up — so a resize redraws the card a handful of times, not every frame. It
    // belongs to the box, not the card, so a box that is handed another card (an artwork
    // stepped, a deck shifting) has its size at once rather than waiting to be measured.
    var reach by remember { mutableStateOf(0) }
    val smallDecode = DecodeSize.width(reach, 0, SMALL_WIDTH)
    val hdDecode = DecodeSize.width(reach, 0, ORIGINAL_WIDTH)
    // The last decode of each, which the next one shows while it loads.
    val shownKeys = remember(card.id) { DecodeKeys() }
    var nameMask by remember(card.id) { mutableStateOf<NameMask?>(null) }
    val nameSource = hdImage ?: smallImage
    LaunchedEffect(nameSource, names, foil) {
        val source = nameSource
        if (source == null || names == NameStyles.PRINTED || foil != Foils.HOLO) return@LaunchedEffect
        val key = "${card.id.value}@${source.width}"
        nameMask = NameMasks.cached(key) ?: withContext(Dispatchers.Default) {
            runCatching {
                NameMasks.read(key, source, card.frameType)
            }.getOrNull()
        }
    }
    val hd by remember(card.id, library) {
        derivedStateOf { library?.let { it.version; it.fileFor(card.id.value) } }
    }
    if (onUnavailable != null && art == ArtState.FAILED && (hd == null || original == ArtState.FAILED)) {
        LaunchedEffect(card.id) { onUnavailable() }
    }
    // A finished picture (an export, Ai's look at a slide) waits on this card's art (1.1.x, ArtWaits): its
    // original when the library has one, else its small render. Nothing is counted where none is provided.
    val waits = LocalArtWaits.current
    if (waits != null) {
        val shown = if (hd == null) art != ArtState.LOADING else original == ArtState.READY || (original == ArtState.FAILED && art != ArtState.LOADING)
        DisposableEffect(waits, shown) {
            if (!shown) waits.hold()
            onDispose { if (!shown) waits.release() }
        }
    }
    // Where the pointer is over the card, -1..1 on each axis; null when it is not.
    val feelState = remember { mutableStateOf<Offset?>(null) }
    var feel by feelState
    var hovered by remember { mutableStateOf(false) }
    // The light follows the pointer and settles back when it leaves, over the
    // family's base duration: light moving, never the card.
    // The frame round the artwork moves with the card's template, so the foil lands on it.
    val artFrame = remember(card.frameType) { ArtFrame.of(card.frameType) }
    // Lazy grids can pause a child composition during prefetch. Own both animation values
    // here so a card can always draw, even before its pointer effect runs. Thumbnails need none.
    val light = if (foil == Foils.HOLO) {
        val value = remember { Animatable(Offset.Zero, Offset.VectorConverter, label = "light") }
        FollowLight(feelState, value)
        value
    } else null
    // A finger's art chip (touch swarm, rec 7): it comes only once the selection has
    // stood past a double-tap, so the second tap lands on the card, and only on a
    // card wide enough for the chip not to be most of what the finger aims at.
    val touch = LocalTouchFirst.current
    var widthDp by remember { mutableStateOf(0f) }
    var chipReady by remember { mutableStateOf(false) }
    if (touch) {
        LaunchedEffect(selected) {
            chipReady = false
            if (selected) {
                kotlinx.coroutines.delay(DeskTouch.CHIP_DELAY_MS)
                chipReady = true
            }
        }
    }
    val density = androidx.compose.ui.platform.LocalDensity.current
    // The phone's tilt (v1.3.6): the light on a card no finger is over follows the hand.
    // Read in the draw below, so a turn redraws the foil and recomposes nothing.
    val tilt = LocalTilt.current
    // The selected card stands up out of the page (1.0.41, kai: "it's a bit hard to tell
    // which card is being selected"): a little larger than its neighbours, and framed.
    // Read in the layer. Only leaving and reaching zero changes whether a layer is needed.
    val raiseState = animateFloatAsState(
        if (selected) SELECT_RAISE else 0f, tween(NuMotion.BASE, easing = NuMotion.ease), label = "raise",
    )
    val raised by remember(raiseState) { derivedStateOf { raiseState.value != 0f } }
    // How the card leans, read in the layer and the draw: through one derived value per card
    // (1.0.92), so the deck's lean moving elsewhere redraws only the cards whose pose it changes.
    val currentMotion = rememberUpdatedState(motion)
    val leanPose = remember { derivedStateOf { currentMotion.value?.invoke() } }
    // The foil's path and brushes, kept between draws for this card's size and frame.
    val holo = if (foil == Foils.OFF) null else remember { HoloCache() }

    Box(
        modifier
            // The hover's listeners on the card's own place, outside the layer that raises it: a layer's scale moves hit
            // testing with the picture, and a selected card raised 5 % above its neighbours took a finger's press 2 px into
            // the next card and spent nothing, so neither heard it (the tablet's drifting double-tap, 2026-12-08,
            // `SelectedCardHitTest`). The light the pointer casts reads the place, not the raised picture.
            .onPointer(PointerEventType.Enter) { hovered = true }
            .onPointer(PointerEventType.Exit) { hovered = false; feel = null }
            .onPointer(PointerEventType.Move) { event ->
                val p = event.changes.first().position
                val w = size.width.coerceAtLeast(1)
                val h = size.height.coerceAtLeast(1)
                feel = Offset((p.x / w) * 2f - 1f, (p.y / h) * 2f - 1f)
            }
            .let { base ->
                if (motion == null && !selected && !raised) base else base.graphicsLayer {
                    val pose = leanPose.value ?: LeanPose.REST
                    val raise = raiseState.value
                    // Compose turns a positive rotationY right-edge-away; the pose
                    // is written the other way round, nearest edge up.
                    rotationX = pose.rotationX
                    rotationY = -pose.rotationY
                    scaleX = 1f + pose.lift + raise
                    scaleY = 1f + pose.lift + raise
                    // Zen's float: a drift in card widths, and a turn in the card's own plane.
                    translationX = pose.dx * size.width
                    translationY = pose.dy * size.width
                    rotationZ = pose.spin
                    // The eye two card-widths off the page, whatever size the card is drawn:
                    // cameraDistance is in 72-pixel inches, so a fixed one flattens a small
                    // card to nothing and throws a large one at the viewer.
                    cameraDistance = (size.width * EYE_WIDTHS / 72f).coerceAtLeast(0.5f)
                }
            }
            .onSizeChanged { px ->
                widthDp = with(density) { px.width.toDp().value }
                val grown = DecodeSize.width(px.width, reach)
                if (grown != reach) reach = grown
                // Drawn wider than the small render: ask for the original now, not in its turn.
                if (px.width > SMALL_WIDTH && hd == null) library?.want(card)
            }
            // The selection's mark, outside the card's edge and over its neighbours (the deck draws a selected card above
            // them): one 2 dp line of ink 4 dp out (NEUE-UI §12, board `22-play-marks`). Drawn before the clip, in the lift.
            .drawWithContent {
                drawContent()
                if (selected) {
                    val line = 2.dp.toPx()
                    val out = 4.dp.toPx() + line / 2
                    drawRect(c.ink, topLeft = Offset(-out, -out), size = Size(size.width + 2 * out, size.height + 2 * out), style = Stroke(line))
                }
            }
            .alpha(if (dimmed) 0.35f else 1f)
            .background(c.ink06)
            .clipToBounds(),
    ) {
        val shown = art == ArtState.READY || original == ArtState.READY
        if (!shown) {
            Spacer(Modifier.fillMaxSize())
        }
        if (art == ArtState.FAILED && !shown) {
            Box(Modifier.fillMaxSize().padding(6.dp), contentAlignment = Alignment.Center) {
                Box(Modifier.background(c.paper).padding(horizontal = 4.dp, vertical = 2.dp)) {
                    NuText(card.name, style = NuType.text(LocalNuFonts.current), color = c.ink, maxLines = 4)
                }
            }
        }
        Box(
            Modifier
                .fillMaxSize()
                .drawWithContent {
                    drawContent()
                    if (holo != null && (art == ArtState.READY || original == ArtState.READY)) {
                        // The pointer's own light on this card, plus the lean it shares with its
                        // neighbours — so a card beside the pointer catches light as it turns.
                        val lean = leanPose.value?.light(DeskLean.MAX_DEGREES)
                        val tipped = if (feel == null) tilt?.value else null
                        val own = when {
                            tipped != null -> Offset(tipped.x, tipped.y)
                            light != null -> light.value
                            else -> feel
                        }
                        val lit = when {
                            lean == null -> own
                            own == null -> Offset(lean.first, lean.second)
                            else -> Offset((own.x + lean.first).coerceIn(-1f, 1f), (own.y + lean.second).coerceIn(-1f, 1f))
                        }
                        drawFoil(foil, lit, artFrame, holo)
                        val mask = nameMask
                        if (mask != null && foil == Foils.HOLO && names != NameStyles.PRINTED) {
                            drawFoilName(mask, lit ?: Offset.Zero, outlined = names == NameStyles.OUTLINE, holo)
                        }
                    }
                },
        ) {
            val file = hd
            val context = LocalPlatformContext.current
            val smallUrl = card.imageUrlSmall ?: card.imageUrl
            val smallRequest = remember(smallUrl, smallDecode) {
                if (smallDecode == 0) null else decodeRequest(context, smallUrl, smallDecode, shownKeys.small)
            }
            if ((file == null || original != ArtState.READY) && smallRequest != null) {
                AsyncImage(
                    model = smallRequest,
                    contentDescription = card.name,
                    contentScale = ContentScale.Fit,
                    modifier = Modifier.fillMaxSize(),
                    onState = { state ->
                        if (state is AsyncImagePainter.State.Success) {
                            smallImage = state.result.image
                            shownKeys.small = state.result.memoryCacheKey
                        }
                        art = when (state) {
                            is AsyncImagePainter.State.Success -> ArtState.READY
                            is AsyncImagePainter.State.Error -> ArtState.FAILED
                            else -> if (art == ArtState.READY) ArtState.READY else ArtState.LOADING
                        }
                    },
                )
            }
            val hdRequest = remember(file, hdDecode) {
                if (file == null || hdDecode == 0) null else decodeRequest(context, file, hdDecode, shownKeys.hd)
            }
            if (hdRequest != null) {
                AsyncImage(
                    model = hdRequest,
                    contentDescription = card.name,
                    contentScale = ContentScale.Fit,
                    filterQuality = FilterQuality.High,
                    modifier = Modifier.fillMaxSize(),
                    onState = { state ->
                        if (state is AsyncImagePainter.State.Success) {
                            hdImage = state.result.image
                            // The original is what the name is read off from now on: the small render is
                            // let go (1.0.92) rather than held for the card's lifetime.
                            smallImage = null
                            shownKeys.hd = state.result.memoryCacheKey
                        }
                        original = when (state) {
                            is AsyncImagePainter.State.Success -> ArtState.READY
                            is AsyncImagePainter.State.Error -> ArtState.FAILED
                            // A sharper decode of a picture already showing: it stays shown meanwhile.
                            else -> if (original == ArtState.READY) ArtState.READY else ArtState.LOADING
                        }
                    },
                )
            }
        }

        // The corner (`CardMarks`): Forbidden always shows, Limited and Semi-Limited only when asked for (kai, 1.0.73);
        // in Genesys the card's points instead, in a paper block like the copy count; a card failing the rules in force
        // an inverted ✕, its tip the issue's words (1.1.8).
        when (corner) {
            // An ink square with the count in paper: the card's limit, turned over (Master UI's Inverted, the same pixels).
            is CornerMark.Limit -> Box(
                Modifier.align(Alignment.TopStart).padding(3.dp).size(16.dp).background(c.ink),
                contentAlignment = Alignment.Center,
            ) {
                CornerText(corner.copies.toString(), c.paper, TextAlign.Center)
            }
            is CornerMark.Points -> Box(
                Modifier.align(Alignment.TopStart).padding(3.dp).heightIn(min = 16.dp).background(c.paper).border(1.dp, c.ink).padding(horizontal = 3.dp),
                contentAlignment = Alignment.Center,
            ) {
                CornerText(corner.points.toString(), c.ink, TextAlign.Center)
            }
            is CornerMark.Fails -> Tip(corner.why, Modifier.align(Alignment.TopStart).padding(3.dp)) {
                Box(Modifier.size(16.dp).background(c.ink), contentAlignment = Alignment.Center) {
                    CornerText("✕", c.paper, TextAlign.Center)
                }
            }
            null -> Unit
        }
        if (copies > 0) {
            Box(
                Modifier.align(Alignment.BottomEnd).padding(3.dp).background(c.paper).border(1.dp, c.ink).padding(horizontal = 3.dp),
            ) {
                CornerText("×$copies", c.ink)
            }
        }
        if (marker != null) {
            MarkerChip(marker, Modifier.align(Alignment.BottomStart).padding(3.dp))
        }
        // The artwork chip, on hover (1.0.16): on the card, where the pointer already is,
        // because the inspector's arrows were a journey across other cards away. Its press
        // is spent here, so it never also selects, drags or opens the card under it.
        // On a touch screen, where nothing hovers, the chip is on the selected card.
        val fingerChip = touch && selected && chipReady && widthDp >= DeskTouch.CHIP_MIN_CARD_DP
        if (artChip != null && (hovered || fingerChip)) {
            // The chip turned over (Master UI's Inverted, the same pixels): an ink block, the artwork's place in paper.
            Box(
                Modifier
                    .align(Alignment.TopEnd)
                    .padding(3.dp)
                    .background(c.ink)
                    .cursorPointer(caption = "Next art")
                    .pointerInput(artChip.at, artChip.of) {
                        awaitEachGesture {
                            // A press, not any event: a hover over the chip is a stream of
                            // moves, and 1.0.16 stepped the artwork on every one of them.
                            var down: androidx.compose.ui.input.pointer.PointerEvent
                            do {
                                down = awaitPointerEvent()
                            } while (down.type != androidx.compose.ui.input.pointer.PointerEventType.Press || down.changes.none { it.pressed })
                            val back = down.buttons.isSecondaryPressed
                            down.changes.forEach { it.consume() }
                            do {
                                val e = awaitPointerEvent()
                                e.changes.forEach { it.consume() }
                            } while (e.changes.any { it.pressed })
                            artChip.onStep(if (back) -1 else 1)
                        }
                    }
                    .padding(horizontal = 4.dp, vertical = 1.dp),
            ) {
                CornerText("${artChip.at}/${artChip.of}", c.paper)
            }
        }

        // Rings are drawn last and inside the card, so they never change its size.
        Box(
            Modifier.fillMaxSize().drawWithContent {
                when {
                    // A selected card is framed outside its edge, above the card (1.0.41).
                    selected -> Unit
                    hovered || outlined -> {
                        val w = 1.dp.toPx()
                        drawRect(c.ink, topLeft = Offset(w / 2, w / 2), size = Size(size.width - w, size.height - w), style = Stroke(w))
                    }
                }
            },
        )
    }
}

/**
 * The light following the pointer over the card ([feel]), settling back when it leaves, over the
 * family's base duration. A scope of its own, so each move recomposes this and nothing else.
 */
@Composable
private fun FollowLight(feel: State<Offset?>, light: Animatable<Offset, AnimationVector2D>) {
    val target = feel.value ?: Offset.Zero
    LaunchedEffect(target) {
        if (light.value != target) light.animateTo(target, tween(NuMotion.BASE, easing = NuMotion.ease))
    }
}

/** The memory-cache keys of the decodes a card last showed: the placeholders for its next, sharper ones. */
private class DecodeKeys {
    var small: MemoryCache.Key? = null
    var hd: MemoryCache.Key? = null
}

/**
 * A request for [data] decoded [width] pixels wide (and the card's height), no
 * larger than its source. [shown] is the decode on screen now, drawn until this
 * one arrives.
 */
private fun decodeRequest(context: coil3.PlatformContext, data: Any?, width: Int, shown: MemoryCache.Key?): ImageRequest =
    ImageRequest.Builder(context)
        .data(artData(data))
        .size(width, DecodeSize.height(width))
        .precision(Precision.INEXACT)
        .placeholderMemoryCacheKey(shown)
        .build()

/**
 * What the image loader is given for a card's picture: a `file:` address (the person's own art, `CustomArt.drawn`) as
 * the [java.io.File] it names, never the text. Coil parses a `file:` string into a path, and on Windows
 * `file:/C:/Users/…` becomes `/C:/Users/…`, a file that is not there — the picture failed and the card showed its
 * stripes and name (kai, 1.0.89: "after adding the card art it just doesnt load the card image at all"). A File keeps
 * its path as the system writes it. Anything else passes through.
 */
fun artData(data: Any?): Any? =
    if (data is String && data.startsWith("file:")) fileArt(data) ?: data else data

/** The file a `file:` address names, for the image loader; null where there are no files (the browser). */
internal expect fun fileArt(address: String): Any?

/** A lens or group mark on a card: the two letters of the key, in the key's colour. */
data class Marker(val mark: String, val color: Color)

@Composable
fun MarkerChip(marker: Marker, modifier: Modifier = Modifier) {
    val light = marker.color.luminanceApprox() > 0.5f
    Box(modifier.background(marker.color).padding(horizontal = 3.dp)) {
        CornerText(marker.mark, if (light) Color.Black else Color.White)
    }
}

private fun Color.luminanceApprox(): Float = 0.2126f * red + 0.7152f * green + 0.0722f * blue

/** How much larger a selected card stands than its neighbours: the hover's lift, and a little more. */
private const val SELECT_RAISE = 0.05f

/** A mark's words on the card's face (a count, points, a marker): the label's type in the colour the mark is drawn in. */
@Composable
private fun CornerText(text: String, color: Color, align: TextAlign? = null) =
    NuText(text, style = NuType.label(LocalNuFonts.current), color = color, maxLines = 1, align = align)

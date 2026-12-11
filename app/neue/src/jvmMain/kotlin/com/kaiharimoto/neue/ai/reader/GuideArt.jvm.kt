package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.Image
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asSkiaBitmap
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalWindowInfo
import com.kaiharimoto.mastertool.core.ai.report.book.GuideHome
import com.kaiharimoto.neue.ai.GuideArtwork
import com.kaiharimoto.neue.kit.Ambient
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.floatOrNull
import org.jetbrains.skia.FilterTileMode
import org.jetbrains.skia.Image as SkImage
import org.jetbrains.skia.Paint
import org.jetbrains.skia.RuntimeEffect
import org.jetbrains.skia.RuntimeShaderBuilder
import org.jetbrains.skia.SamplingMode
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.tan

private fun GuideHome.pick(key: String) = (finish?.get(key) as? JsonPrimitive)?.takeIf { it.isString }?.content
private fun GuideHome.amount(key: String, default: Float) = (finish?.get(key) as? JsonPrimitive)
    ?.takeUnless { it.isString }?.floatOrNull?.takeIf { it.isFinite() } ?: default
private val HEX_COLOR = Regex("#[0-9a-fA-F]{6}")

@Composable
internal actual fun GuideArt(poster: ImageBitmap, home: GuideHome, modifier: Modifier) {
    val motion = when (home.pick("motionMode")) {
        null, "follow" -> "follow"
        "sweep" -> "sweep"
        else -> "still"
    }
    val response = home.amount("response", 92f).coerceIn(20f, 240f)
    val focused = LocalWindowInfo.current.isWindowFocused
    var visible by remember { mutableStateOf(false) }
    val assetId = home.assetId
    // A new asset must never be drawn against the previous asset's depth map, even for a frame.
    val depth by key(assetId, motion) {
        produceState<ByteArray?>(null) {
            if (motion != "still" && !assetId.isNullOrBlank()) value = withContext(Dispatchers.IO) {
                try {
                    GuideArtwork.depth(assetId)?.takeIf { it.isNotEmpty() }
                } catch (cancel: CancellationException) {
                    throw cancel
                } catch (_: Exception) {
                    null
                }
            }
        }
    }
    val shader = remember(poster, depth, home) {
        depth?.let { runCatching { relief(poster, it, home) }.getOrNull() }
    }
    DisposableEffect(shader) { onDispose { shader?.close() } }

    val moving = visible && focused && shader != null
    val sweep = motion == "sweep"
    val targets = remember(moving, motion) { Channel<Offset>(Channel.CONFLATED) }
    var tilt by remember { mutableStateOf(Offset.Zero) }
    LaunchedEffect(targets, response) {
        tilt = Offset.Zero
        if (!moving) return@LaunchedEffect
        var phase = 0.0
        var last = 0L
        var aim = Offset.Zero
        while (true) {
            // Sleep between events. A stationary mouse and an offscreen cover request no frames.
            if (!sweep && aim == tilt) {
                aim = targets.receive()
                last = 0L
            }
            if (Ambient.restUntilAwake() > 0L) last = 0L
            val now = withFrameNanos { it }
            val elapsed = if (last == 0L) 16f else ((now - last) / 1_000_000f).coerceAtMost(80f)
            last = now
            if (sweep) {
                // Advance only by active frame time so resuming keeps the light in place.
                phase += elapsed * 0.00078
                aim = Offset(0.76f * sin(phase).toFloat(), 0.28f * sin(phase * 2).toFloat())
            } else targets.tryReceive().getOrNull()?.let { aim = it }
            val change = aim - tilt
            tilt = if (change.getDistanceSquared() < 0.000001f) aim else tilt + change * (1f - exp(-elapsed / response))
        }
    }

    val follow = if (moving && !sweep) Modifier.pointerInput(targets) {
        awaitPointerEventScope {
            while (true) {
                val event = awaitPointerEvent()
                val p = event.changes.firstOrNull()?.position ?: continue
                targets.trySend(if (event.type == PointerEventType.Exit) Offset.Zero else Offset(
                    (p.x * 2f / size.width.coerceAtLeast(1) - 1f).coerceIn(-1f, 1f),
                    (p.y * 2f / size.height.coerceAtLeast(1) - 1f).coerceIn(-1f, 1f),
                ))
            }
        }
    } else Modifier

    Image(
        poster, GUIDE_ART_DESCRIPTION, contentScale = ContentScale.Fit,
        modifier = modifier.onGloballyPositioned { visible = !it.boundsInWindow().isEmpty }
            .then(follow)
            .drawWithContent {
                if (!moving || shader == null || tilt == Offset.Zero || size.width <= 0f || size.height <= 0f) {
                    drawContent()
                } else {
                    val scale = minOf(size.width / poster.width, size.height / poster.height)
                    val w = (scale * poster.width).roundToInt().toFloat().coerceAtLeast(1f)
                    val h = (scale * poster.height).roundToInt().toFloat().coerceAtLeast(1f)
                    val x = ((size.width - w) / 2f).roundToInt().toFloat()
                    val y = ((size.height - h) / 2f).roundToInt().toFloat()
                    shader.uniform("origin", x, y)
                    shader.uniform("extent", w, h)
                    shader.uniform("tilt", tilt.x, tilt.y)
                    clipRect(x, y, x + w, y + h) {
                        drawIntoCanvas { canvas ->
                            shader.makeShader().use { frame ->
                                Paint().use { paint ->
                                    paint.shader = frame
                                    canvas.nativeCanvas.drawPaint(paint)
                                }
                            }
                        }
                    }
                }
            },
    )
}

/** Attach each texture once. Skia keeps a reference in the builder while the cover is mounted. */
private fun relief(poster: ImageBitmap, depth: ByteArray, home: GuideHome): RuntimeShaderBuilder {
    val builder = RuntimeEffect.makeForShader(GUIDE_RELIEF).use { RuntimeShaderBuilder(it) }
    fun attach(texture: String, extent: String, image: SkImage) = image.use {
        builder.uniform(extent, image.width.toFloat(), image.height.toFloat())
        image.makeShader(FilterTileMode.CLAMP, FilterTileMode.CLAMP, SamplingMode.LINEAR, null).use {
            builder.child(texture, it)
        }
    }
    fun color(key: String, fallback: Int, uniform: String) {
        val value = home.pick(key)?.takeIf { HEX_COLOR.matches(it) }?.drop(1)?.toIntOrNull(16) ?: fallback
        builder.uniform(uniform, (value shr 16 and 255) / 255f, (value shr 8 and 255) / 255f, (value and 255) / 255f)
    }
    try {
        attach("plate", "imageSize", SkImage.makeFromBitmap(poster.asSkiaBitmap()))
        attach("relief", "mapSize", SkImage.makeFromEncoded(depth))
        val azimuth = home.amount("lightingAngle", 27f).coerceIn(-180f, 180f) * PI / 180.0
        val slope = 1.0 / tan(home.amount("lightElevation", 69f).coerceIn(10f, 85f) * PI / 180.0)
        val travel = when (home.pick("lightTravel")) { "fixed" -> 0f; "cursor" -> 1f; else -> -1f }
        val roughness = home.amount("roughness", 71f).coerceIn(5f, 95f) / 100f
        val reflection = if (home.pick("effectStyle") == "none") 0f else home.amount("reflectionStrength", 150f)
        builder.uniform("beam", (slope * cos(azimuth)).toFloat(), (slope * sin(azimuth)).toFloat())
        builder.uniform("lightMotion", 0.65f * travel, 6f + 50f * (1f - roughness))
        builder.uniform("material", home.amount("depth", 160f).coerceIn(0f, 160f) / 100f, reflection.coerceIn(0f, 200f) / 100f)
        color("reflectionColor", 0xffffff, "highlight")
        color("grazingColor", 0xe8e8e8, "grazing")
        return builder
    } catch (e: Throwable) {
        builder.close()
        throw e
    }
}

// The plate already contains the etching, colour and resting reflections. Change only the
// relative illumination. The sample's own alpha travels with the ink on translucent surfaces.
internal const val GUIDE_RELIEF = """
uniform shader plate;
uniform shader relief;
uniform float2 origin;
uniform float2 extent;
uniform float2 imageSize;
uniform float2 mapSize;
uniform float2 tilt;
uniform float2 material;
uniform float2 beam;
uniform float2 lightMotion;
uniform float3 highlight;
uniform float3 grazing;

half4 main(float2 xy) {
    float2 uv = (xy - origin) / extent;
    float2 p = (uv - 0.02) / 0.96;
    float2 q = p * mapSize;
    float2 dx = float2(6.0, 0.0);
    float2 dy = dx.yx;
    float center = relief.eval(q).r;
    float left = relief.eval(q - dx).r;
    float right = relief.eval(q + dx).r;
    float top = relief.eval(q - dy).r;
    float bottom = relief.eval(q + dy).r;
    float depth = 0.4 * center + 0.15 * (left + right + top + bottom);
    float face = 1.0 - smoothstep(0.52, 1.32, length((p - float2(0.49, 0.285)) / float2(0.077, 0.05)));
    float lower = smoothstep(0.47, 0.71, p.y);
    // Keep the focal area coherent and damp differential motion toward the foot of the portrait.
    float displacement = mix(depth - 0.5, 0.29, face);
    displacement = mix(displacement, 0.12 + displacement * 0.20, lower);
    float2 offset = tilt * float2(0.014, 0.009) * material.x * clamp(displacement, -0.45, 0.45);
    half4 ink = plate.eval((uv - offset) * imageSize);
    if (ink.a <= 0.0) return half4(0.0);

    float3 normal = normalize(float3(float2(left - right, top - bottom) * 5.5, 1.0));
    float3 light = normalize(float3(beam + tilt * lightMotion.x, 1.0));
    float3 rest = normalize(float3(beam, 1.0));
    float3 view = normalize(float3(tilt * 0.24, 1.0));
    float rim = 1.0 - max(dot(normal, view), 0.0);
    float spec = max(dot(normal, normalize(light + view)), 0.0);
    float neutral = max(dot(normal, normalize(rest + float3(0.0, 0.0, 1.0))), 0.0);
    float glint = pow(spec, lightMotion.y) - pow(neutral, lightMotion.y);
    float delta = 0.08 * dot(normal, light - rest) + glint * (0.08 + 0.16 * rim);
    float3 tint = mix(highlight, grazing, rim);
    float3 rgb = ink.rgb + tint * (delta * material.y * (1.0 - 0.7 * face) * ink.a);
    return half4(clamp(rgb, float3(0.0), float3(ink.a)), ink.a);
}
"""

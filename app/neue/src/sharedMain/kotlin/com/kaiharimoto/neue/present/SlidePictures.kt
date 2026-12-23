package com.kaiharimoto.neue.present

import androidx.compose.runtime.MutableState
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.graphics.ImageBitmap
import com.kaiharimoto.neue.platform.recentSlidePixelBudget
import java.lang.ref.WeakReference

/**
 * The live painter holds each image while it is visible. Retain a bounded set of recent pictures
 * for Back and the next reveal. Eviction must not invalidate a slide that is still using the image,
 * and finishing a card download must not recompose unrelated slides. Called on the UI thread.
 */
internal class SlidePictures(
    private val pixelBudget: Long = recentSlidePixelBudget(),
) {
    private val slots = HashMap<String, MutableState<WeakReference<ImageBitmap>?>>()
    private val recent = LinkedHashMap<String, ImageBitmap>(16, .75f, true)
    private var pixels = 0L
    private val ImageBitmap.pixels get() = width.toLong() * height
    internal val heldPixels get() = pixels

    private fun slot(key: String) = slots.getOrPut(key) { mutableStateOf(null) }

    operator fun get(key: String): ImageBitmap? {
        // Always observe the slot, even when the strong reference exists.
        val image = slot(key).value?.get() ?: return null
        if (recent[key] !== image) keep(key, image)
        return image
    }

    operator fun set(key: String, image: ImageBitmap) {
        keep(key, image)
        slot(key).value = WeakReference(image)
    }

    private fun keep(key: String, image: ImageBitmap) {
        val removed = recent.put(key, image)
        pixels += image.pixels - (removed?.pixels ?: 0L)
        val entries = recent.entries.iterator()
        while (pixels > pixelBudget && recent.size > 1) {
            pixels -= entries.next().value.pixels
            entries.remove()
        }
    }
}

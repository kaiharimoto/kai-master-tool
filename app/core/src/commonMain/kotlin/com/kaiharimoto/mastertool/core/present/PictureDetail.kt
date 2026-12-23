package com.kaiharimoto.mastertool.core.present

/**
 * A non-destructive crop in source coordinates. A close-up uses two ordinary pictures and
 * two simultaneous builds, so old players, takes and travel copies need no new element type.
 * Reframing the pair preserves its place among subsequent clicks. Editing the builds by hand
 * detaches the pair if they no longer describe a single crossfade.
 */
object PictureDetail {
    fun valid(region: List<Float>): Boolean = region.size == 4 &&
        region.all { it.isFinite() && it in 0f..1f } &&
        region[0] <= .95f && region[1] <= .95f &&
        region[2] - region[0] >= .01f && region[3] - region[1] >= .01f

    data class Pairing(val first: Element, val last: Element)

    fun pair(slide: Slide, e: Element): Pairing? {
        if (e.type != Element.IMAGE || e.group == null) return null
        val mates = slide.elements.filter { it.group == e.group }
        if (mates.size != 2) return null
        val (first, last) = mates
        if (first.type != Element.IMAGE || first.media == null || last.type != Element.IMAGE ||
            last.media != first.media || last.name != "Close-up" || !valid(last.crop) ||
            first.x != last.x || first.y != last.y || first.w != last.w || first.h != last.h ||
            first.anchor != last.anchor || first.rotation != last.rotation) return null
        val a = first.animations.singleOrNull() ?: return null
        val b = last.animations.singleOrNull() ?: return null
        if (a.kind != Anim.EXIT || b.kind != Anim.ENTRANCE || a.trigger != Anim.ON_CLICK ||
            b.trigger != Anim.WITH_PREVIOUS || b.order != a.order + 1) return null
        return Pairing(first, last)
    }

    fun reframe(slide: Slide, id: String, crop: List<Float>, reveal: Boolean): Slide {
        val selected = requireNotNull(slide.element(id))
        require(selected.type == Element.IMAGE && selected.media != null)
        require(valid(crop) || crop.isEmpty() && !reveal) { "Select a rectangle inside the picture." }
        val pair = pair(slide, selected)
        val original = pair?.first ?: selected
        val base = if (pair == null) original else original.copy(group = null, animations = emptyList())
        val layers = if (reveal) {
            require(base.group == null && base.animations.isEmpty()) { "Choose a single picture with no builds." }
            val order = pair?.first?.animations?.first()?.order ?:
                ((slide.elements.flatMap { it.animations }.maxOfOrNull { it.order } ?: -1) + 1)
            require(order in 0 until Int.MAX_VALUE)
            val group = pair?.first?.group ?: PresentIds.next("g")
            val leave = pair?.first?.animations?.first() ?: Anim(PresentIds.next("a"),
                Anim.EXIT, durationMs = 180, order = order)
            val show = pair?.last?.animations?.first() ?: Anim(PresentIds.next("a"),
                trigger = Anim.WITH_PREVIOUS, durationMs = 180, order = order + 1)
            listOf(
                base.copy(crop = emptyList(), group = group, animations = listOf(leave), imageFit = Element.FIT_CONTAIN),
                base.copy(id = pair?.last?.id ?: PresentIds.next("e"), name = "Close-up", crop = crop, group = group,
                    animations = listOf(show), imageFit = Element.FIT_CONTAIN),
            )
        } else listOf(base.copy(crop = crop, imageFit = Element.FIT_CONTAIN))
        return slide.copy(elements = slide.elements.flatMap {
            when (it.id) {
                original.id -> layers
                pair?.last?.id -> emptyList()
                else -> listOf(it)
            }
        })
    }
}

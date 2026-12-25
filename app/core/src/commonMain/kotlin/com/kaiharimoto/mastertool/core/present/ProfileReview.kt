package com.kaiharimoto.mastertool.core.present

import com.kaiharimoto.mastertool.core.present.ai.PresentReport
import com.kaiharimoto.mastertool.core.present.play.CompiledShow

/** A rehearsal check, never an assertion that an opinion, a combo or a ruling is correct. */
object ProfileReview {
    data class Finding(val slide: Int?, val message: String)

    fun uncovered(p: Presentation): List<Pair<String, Int>> {
        val deck = p.deck ?: return emptyList()
        val explained = p.slides.filterNot { it.hidden }.mapNotNull { s ->
            val ref = s.source ?: return@mapNotNull null
            val id = ref.focus ?: return@mapNotNull null
            if (s.elements.none { id in it.cards }) return@mapNotNull null
            ref.zone to id
        }.toSet()
        return ProfileInputs.ZONES.flatMap { z -> deck.section(z).distinct().map { z to it } }.filterNot { it in explained }
    }

    fun check(
        p: Presentation, live: ProfileInputs? = null,
        measuredText: Boolean = false, mediaPresent: (String) -> Boolean = { true },
    ): List<Finding> = buildList {
        val show = CompiledShow(p)
        val saved = p.deck
        val origin = p.profile
        if (show.first == null) add(Finding(null, "No visible slides."))
        if (origin != null) {
            if (saved?.profileStamp() != origin.listStamp) add(Finding(null, "The embedded list changed. Check ratios and Extra Deck examples."))
            if (live != null && live.listStamp != origin.listStamp) {
                add(Finding(null, "The builder has a different Main, Extra or Side Deck. This profile keeps the earlier list."))
            }
            if (origin.expectedCoverage) for ((zone, id) in uncovered(p)) {
                add(Finding(null, "${ProfileInputs.zoneName(zone)} has no visible card slide for ${live?.card?.invoke(id)?.name ?: id}."))
            }
        }
        val disputed = live?.let(GuideProfile::disputedNotes).orEmpty()
        val missing = p.pictureNames().filterNot(mediaPresent).toSet()
        if (missing.isNotEmpty()) add(Finding(null, "${if (missing.size == 1) "1 picture file is" else "${missing.size} picture files are"} missing. Check sync or import the travel copy."))
        for ((i, slide) in p.slides.withIndex()) {
            if (slide.hidden) continue
            fun flag(text: String) { add(Finding(i, text)) }
            PresentReport.check(p, i, show = show, measuredText = measuredText).forEach { message ->
                val item = slide.elements.firstOrNull { it.name.isNotBlank() && message.startsWith(it.id) }
                flag(if (item == null) message else item.name + message.removePrefix(item.id))
            }
            if (slide.elements.any { it.type == Element.IMAGE && it.media in missing }) flag("A picture on this slide has not arrived.")
            val links = slide.elements.mapNotNull { it.link }
            if (links.any { p.slide(it)?.hidden != false }) flag("A linked slide is hidden or missing.")
            val ids = slide.elements.flatMap { it.cards }
            if (live != null && ids.any { live.card(it) == null && it !in p.cardMedia }) flag("A card print is missing from this device.")
            val ref = slide.source ?: continue
            if (ref.factsStamp.isNotEmpty() && ref.factsStamp != slide.elements.profileFacts(ref.kind)) {
                flag(when (ref.kind) {
                    "link" -> "The QR code or its label changed. Scan the code and check both addresses."
                    "side" -> "The side plan changed. Check both piles and recount the swaps."
                    else -> "A generated value or print changed. Verify the figures against the list or rebuild this slide."
                })
            }
            if (ref.focus != null && saved != null) {
                val n = saved.section(ref.zone).count { it == ref.focus }
                if (disputed[ref.zone to ref.focus] == slide.notes) {
                    flag("This guide note came from a different copy count. Review it before speaking.")
                }
                if (ref.focus !in ids) flag("The card on screen has changed since the ratio was set.")
                if (n != ref.copies || n == 0 || slide.elements.firstOrNull { it.name == "Copies" }?.plainText != n.toString()) {
                    flag("The snapshot has $n in the ${ProfileInputs.zoneName(ref.zone)}. Check the copy count.")
                }
            }
            if (live != null && origin != null) {
                for (id in ref.chapters) {
                    if (id !in live.chapters || live.stamps[id] != (ref.chapterStamps[id] ?: origin.chapterStamps[id])) {
                        flag("Check the updated guide source for “${live.chapters[id]?.title ?: id}”.")
                    }
                }
                if (ref.total != null && ref.target != null && live.example(ref.total, ref.target, ref.prior, ref.focus) == null) {
                    flag("The current Extra Deck cannot pay this Cannons example.")
                }
            }
        }
    }
}

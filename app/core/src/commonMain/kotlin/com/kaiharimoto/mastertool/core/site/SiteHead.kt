package com.kaiharimoto.mastertool.core.site

/**
 * The published page's head and the files beside it (NEUE-UI §17; kai, 2026-12-07: "I see the cori nawcq prep thumbnail
 * sometimes for labrynth.info … lets have them be our new styling instead"): Ai's still mark as the page's icon, and what
 * a link previewer reads — the guide's title, a line about it, the mark as its picture. The files are the outside mark's
 * (`docs/neue-ui/mark/`), carried in the app and written beside `index.html` by the same click that writes the page.
 *
 * What this cannot replace is said in NEUE-UI §17: the repository's own social preview (a repository setting) and a
 * previewer's cache.
 */
object SiteHead {
    /** The mark's files, written beside the page; each is a published path and the app's resource of the same name. */
    val ASSETS: List<String> = listOf("favicon.svg", "favicon.ico", "apple-touch-icon.png", "mark-192.png", "mark-512.png")

    /** The picture a link previewer shows: square, so the card is the small one (`twitter:card` summary). */
    const val PICTURE = "mark-512.png"

    /** Where the tags go: straight after the page's charset, which must stay first. */
    private const val AFTER = "<meta charset=\"utf-8\">"

    /** The line that marks the tags as this app's, so they are put in once however often a page passes through. */
    const val MARK = "<meta name=\"neue-site\" content=\"1\">"

    /**
     * The head's tags for a page called [title], said in a line by [description], at [address] (`https://labrynth.info`;
     * empty when not known, and then no absolute picture is named — a previewer needs one).
     */
    fun tags(title: String, description: String, address: String): String = buildString {
        append(MARK)
        append("<link rel=\"icon\" href=\"favicon.svg\" type=\"image/svg+xml\">")
        append("<link rel=\"icon\" href=\"favicon.ico\" sizes=\"16x16 32x32 48x48\">")
        append("<link rel=\"apple-touch-icon\" href=\"apple-touch-icon.png\">")
        append("<meta property=\"og:type\" content=\"article\">")
        append("<meta property=\"og:title\" content=\"").append(attr(title)).append("\">")
        append("<meta property=\"og:description\" content=\"").append(attr(description)).append("\">")
        append("<meta name=\"twitter:card\" content=\"summary\">")
        val at = address.trimEnd('/')
        if (at.startsWith("https://")) {
            append("<meta property=\"og:url\" content=\"").append(attr("$at/")).append("\">")
            append("<meta property=\"og:image\" content=\"").append(attr("$at/$PICTURE")).append("\">")
            append("<meta property=\"og:image:width\" content=\"512\"><meta property=\"og:image:height\" content=\"512\">")
            append("<meta property=\"og:image:alt\" content=\"Ai, the guide's assistant\">")
        }
    }

    /**
     * [page] with the tags put in after its charset, once: a page that has them already, or has no charset line to stand
     * after, comes back as it was.
     */
    fun into(page: String, title: String, description: String, address: String): String {
        if (MARK in page) return page
        val at = page.indexOf(AFTER)
        if (at < 0) return page
        val end = at + AFTER.length
        return page.substring(0, end) + tags(title, description, address) + page.substring(end)
    }

    /** The line a previewer shows under the title: what the page is, in the guide's own words. */
    fun description(title: String, deck: String): String =
        if (deck.isBlank() || deck == title) "A deck guide: how it plays, its lines and its choices, made with Neue Master Tool."
        else "A guide to $deck: how it plays, its lines and its choices, made with Neue Master Tool."

    private fun attr(s: String): String = s.replace("&", "&amp;").replace("\"", "&quot;").replace("<", "&lt;").replace(">", "&gt;")
}

package com.kaiharimoto.mastertool.core.ai.course

import kotlinx.serialization.Serializable

/**
 * One thing on a page the study could press, as the browser reports it: what it is, what it says and where it leads.
 * [ref] is the browser's handle for it, good until the page changes.
 */
@Serializable
data class PageElement(
    val ref: Int,
    val tag: String,
    val text: String = "",
    val href: String = "",
    /** An input's or a button's type: submit, password, checkbox… */
    val type: String = "",
    val role: String = "",
    /** Inside a form: pressing it may send the form. */
    val inForm: Boolean = false,
    /** A link that downloads a file. */
    val download: Boolean = false,
    /** autocomplete, name and aria words, lowercase: how a payment or a login field gives itself away. */
    val hints: String = "",
    /** It says of itself that it opens and shuts a part of the page (`aria-expanded`). */
    val opens: Boolean = false,
    /** What it is called beside its words (`aria-label`, `title`). */
    val label: String = "",
    /**
     * A link that is a button for all that: one with a script of its own, one that leads to the page it stands on, or one whose
     * address is no page's.
     */
    val acts: Boolean = false,
)

/**
 * What the study may do in the browser, decided before it is done (the course study's red lines). The browser is the
 * person's logged-in Metafy session, so a page that tells Ai to buy, post or follow must find nothing that does it:
 * - it stays on the course's hosts, over https — and the DuelingBook replay pages its chapters link to;
 * - it reads and presses links and buttons, and never types — the login is the person's alone;
 * - it presses what is known to show more of the course and nothing else: a link into the guide or to a replay, a part of the
 *   page that opens, a tab, and what says in words the study knows that it shows, opens, plays or turns to something to read.
 *   Whatever says anything else, in any language, or nothing, is left alone;
 * - before any of that, what could buy, pay, post, message, follow, change or end something is refused, by its words and by its
 *   address, and an address the study opens by itself is judged as one it is to press ([openRefusal]);
 * - a link is opened by its address and never pressed ([isLink]): no script of its own runs;
 * - it never sends a form and never downloads.
 */
object BrowseGuard {
    /** The hosts [course] may load from: its own list, and always the start's host. */
    fun hosts(course: Course): Set<String> = (course.hosts + host(course.start)).map { it.lowercase().removePrefix("www.") }.filter { it.isNotBlank() }.toSet()

    /**
     * [url]'s host, lowercase, port aside; empty — refused by every check — when the address could lead the browser
     * somewhere else than it seems to: a scheme that is not letters alone, or a host with anything in it but letters, digits,
     * dots, hyphens and underscores, or a port that is no number. Those alone every reader of an address reads as they stand:
     * a browser takes apart, decodes or maps what else is written there, and may end up at another site than the one judged.
     */
    fun host(url: String): String {
        val u = url.trim()
        val at = u.indexOf("://")
        if (at <= 0) return ""
        if (!u.substring(0, at).all { it in 'a'..'z' || it in 'A'..'Z' }) return ""
        val rest = u.substring(at + 3)
        val authority = rest.indexOfFirst { it in "/?#" }.let { if (it < 0) rest else rest.substring(0, it) }
        val host = authority.substringBefore(':')
        if (!host.all { it in 'a'..'z' || it in 'A'..'Z' || it in '0'..'9' || it in ".-_" }) return ""
        if (!authority.substringAfter(':', "").all { it in '0'..'9' }) return ""
        return host.lowercase()
    }

    /** Why [url] may not be opened for [course], or null when it may. */
    fun openRefusal(url: String, course: Course): String? {
        val u = url.trim()
        if (!u.startsWith("https://", ignoreCase = true)) return "Only https pages are opened: $u"
        val h = host(u).removePrefix("www.")
        if (h.isBlank()) return "Not an address: $u"
        // A DuelingBook replay a chapter links to is read too: its page, and nothing else on that site (1.1.41).
        if (DbReplays.isReplay(u)) return null
        val allowed = hosts(course)
        if (allowed.none { h == it || h.endsWith(".$it") }) {
            return "$h is not one of this course's sites (${allowed.joinToString()}). The study stays on the course."
        }
        if (loginPage(u, hasPassword = false)) return "That address asks for a login: the study never logs in."
        doing(u, course)?.let { return "“${it.take(60)}” in that address could buy, post, change or end something: the study only opens pages to read." }
        return null
    }

    /** What an address does something by, wherever it stands in it. */
    private val ACTS = setOf(
        "buy", "purchase", "checkout", "pay", "payment", "payments", "subscribe", "subscription", "subscriptions", "upgrade", "unlock", "tip", "donate", "donation",
        "gift", "cart", "basket", "bag", "order", "orders", "follow", "unfollow", "like", "unlike", "upvote", "downvote", "share", "invite", "delete", "remove",
        "destroy", "cancel", "unsubscribe", "refund", "logout", "logoff", "signout", "signoff", "settings", "account", "accounts", "billing", "edit", "submit",
        "claim", "redeem", "enroll", "enrol", "join", "send", "publish", "upload", "confirm", "renew", "trial", "wishlist",
        "purchases", "carts", "checkouts", "bookings", "deactivate", "revoke", "accept", "leave", "disconnect",
    )

    /** What is a thing to read as well: it does something only at the end of a path, or as what a query asks for. */
    private val ENDS = setOf("post", "reply", "comment", "message", "chat", "review", "rate", "rating", "report", "flag", "book", "schedule", "vote", "block", "update")

    /** What stands beside either in the name of what is done ("add-to-cart", "order-now"), and in no page's title alone. */
    private val BY = setOf(
        "add", "to", "now", "my", "your", "the", "a", "an", "item", "new", "all", "place", "confirm", "complete", "one", "click", "this", "it", "me", "from", "in",
        "out", "up", "user", "process", "create", "do", "go", "button", "action", "request", "form", "ajax", "wc", "api",
    )

    /** Those of [BY] that say so below the course's own start too, where "tip-3" and "follow-up" are chapters. */
    private val DONE_BY = setOf("add", "to", "now", "place", "confirm", "complete", "item", "click", "process", "create", "button", "action", "request", "form", "ajax", "wc", "api")

    /** The keys of a query that say where somebody came from, and ask for nothing. */
    private val CAME_FROM = setOf("ref", "source", "src", "via")

    private val CODED = Regex("%([0-7][0-9a-fA-F])")
    private val HUMP = Regex("([a-z0-9])([A-Z])")
    private val JOINS = Regex("[^A-Za-z0-9]+")

    /** [raw] with its ASCII characters written as numbers read, as often as they were written so. */
    private fun plain(raw: String): String {
        var out = raw
        repeat(4) {
            val next = CODED.replace(out) { it.groupValues[1].toInt(16).toChar().toString() }
            if (next == out) return out
            out = next
        }
        return out
    }

    /** The parts of a path as a server may read them, what follows a `;` left off. */
    private fun parts(path: String): List<String> = plain(path).split('/', '\\').map { it.substringBefore(';') }.filter { it.isNotEmpty() }

    /**
     * Whether [part] of an address says that it does something; [last], at the end of its path or as what a query asks for;
     * [within], below the course's own start, where a chapter's name is likelier.
     */
    private fun does(part: String, last: Boolean, within: Boolean = false): Boolean {
        val words = HUMP.replace(withoutEnding(part.trim()), "$1-$2").split(JOINS).filter { it.isNotEmpty() }.map { it.lowercase() }
        if (words.isEmpty()) return false
        if (words.joinToString("") in ACTS) return true
        fun acts(w: String) = w in ACTS || (last && w in ENDS)
        return words.any(::acts) && words.all { acts(it) || it in ENDS || if (within) it in DONE_BY else it in BY || it.all { c -> c in '0'..'9' } }
    }

    /** What in the address [url] does something, or null: read off its site's first name, its path and its query. */
    private fun doing(url: String, course: Course): String? {
        val tail = url.substringAfter("://").dropWhile { it != '/' && it != '?' && it != '#' }
        val home = course.start.trim().substringAfter("://").dropWhile { it != '/' && it != '?' && it != '#' }
        val own = host(url).removePrefix("www.") == host(course.start).removePrefix("www.")
        if (!own && host(url).let { '.' in it && does(it.substringBefore('.'), last = false) }) return host(url)
        fun way(of: String) = parts(of.substringBefore('?').substringBefore('#'))
        val path = way(tail)
        path.firstOrNull { it.startsWith("..") }?.let { return it }
        // Where the person said that the course is stands for itself.
        val start = way(home)
        val given = if (own) path.zip(start).takeWhile { (a, b) -> a == b }.size else 0
        val below = path.drop(given)
        val within = own && start.isNotEmpty() && given == start.size
        val turned = tail.substringAfter('#', "").removePrefix("!").let { if (it.startsWith("/")) it else "" }
        val ways = below + way(turned)
        ways.withIndex().firstOrNull { (i, part) -> if (within && i < below.size) does(part, last = false, within = true) else does(part, last = i == ways.lastIndex) }?.let { return it.value }
        for (pair in listOf(tail.substringBefore('#'), turned).flatMap { it.substringAfter('?', "").split('&', ';') }) {
            val key = plain(pair.substringBefore('='))
            if (key.lowercase().let { it.startsWith("utm_") || it in CAME_FROM }) continue
            if (does(key, last = false)) return key
            plain(pair.substringAfter('=', "")).split('/', '?', '&', '=', ',', ':', ' ').firstOrNull { does(it, last = true) }?.let { return it }
        }
        return null
    }

    /**
     * Why the browser, having navigated or been pressed on, may not stay where it [landed] (the address it ended on), or
     * null when it may: an https page on one of [course]'s sites — or, reading a [replay], a DuelingBook replay page. A
     * link or a redirect that left the course is caught here, after the fact, and the study goes back.
     */
    fun landedRefusal(landed: String, course: Course, replay: Boolean = false): String? {
        val u = landed.trim()
        val h = host(u).removePrefix("www.")
        val allowed = hosts(course)
        val https = u.startsWith("https://", ignoreCase = true)
        if (https && h.isNotBlank() && allowed.any { h == it || h.endsWith(".$it") }) return null
        if (https && replay && DbReplays.isReplay(u)) return null
        val where = h.ifBlank { u.take(80).ifBlank { "nowhere" } }
        return "The page ended up at $where, not on this course's sites (${allowed.joinToString()}" +
            (if (replay) ", or a DuelingBook replay" else "") + "). The study stays on the course."
    }

    private val LOGIN_WORDS = setOf(
        "login", "log-in", "log_in", "logon", "log-on", "signin", "sign-in", "sign_in", "signon", "sign-on", "signup", "sign-up", "sign_up", "register",
        "auth", "oauth", "oauth2", "authorize", "authenticate", "authentication", "sso", "session", "sessions",
    )

    /** The endings of a page a server makes, which a segment is read without. */
    private val PAGE_ENDS = listOf(".html", ".htm", ".php", ".aspx", ".asp", ".jsp", ".do")
    private val RETURN_KEYS = setOf("redirect", "redirect_to", "redirect_uri", "redirect_url", "return_to", "returnto", "return_url", "returnurl", "next")

    /**
     * Whether the page at [url] asks for a login: it has a password field ([hasPassword]), a path segment that is a login
     * word ("/login", "/auth/…", "/sign-in", "/login.php", "#/login" of a page that turns by itself), a host that begins with
     * one ("login.…"), or a query sending the person back somewhere afterwards ("?next=", "?redirect=")
     * beside a segment that begins with one ("/authorize?redirect_uri=…", "/login.php?next=/guide"). The study never logs
     * in: the person does, and the study waits.
     */
    fun loginPage(url: String, hasPassword: Boolean): Boolean {
        if (hasPassword) return true
        val rest = url.trim().let { if ("://" in it) it.substringAfter("://") else it }
        val tail = rest.dropWhile { it != '/' && it != '\\' && it != '?' && it != '#' }
        if (host(url).let { '.' in it && it.substringBefore('.') in LOGIN_WORDS }) return true
        val turned = tail.substringAfter('#', "").removePrefix("!").let { if (it.startsWith("/")) it.substringBefore('?') else "" }
        val path = tail.substringBefore('?').substringBefore('#')
        val query = tail.substringAfter('?', "").substringBefore('#')
        val segments = (parts(path) + parts(turned)).map { withoutEnding(it).lowercase() }
        if (segments.any { it in LOGIN_WORDS }) return true
        val pairs = query.split('&').filter { it.isNotEmpty() }.map { it.substringBefore('=').lowercase() to it.substringAfter('=', "").lowercase() }
        if (pairs.none { it.first in RETURN_KEYS }) return false
        fun begins(s: String) = LOGIN_WORDS.any { s.startsWith(it) }
        val inValues = pairs.flatMap { (_, v) -> v.replace("%2f", "/").split('/', '?', '&', '=') }.any { it in LOGIN_WORDS }
        return segments.any(::begins) || inValues
    }

    private fun withoutEnding(part: String): String = PAGE_ENDS.firstOrNull { part.endsWith(it, ignoreCase = true) }?.let { part.dropLast(it.length) } ?: part

    /**
     * Whether [href] leads deeper into [course]'s own guide: under its start's path, on its host. Where the start is a whole
     * site's root, its guide is the pages its list of chapters names, and no other.
     */
    fun inGuide(href: String, course: Course): Boolean {
        val url = Chapters.absolute(href, course.start) ?: return false
        if (host(url).isBlank()) return false
        if (!url.startsWith("https://", ignoreCase = true)) return false
        if (parts(place(course.start).substringAfter('/', "")).isNotEmpty()) return under(url, course.start)
        fun page(u: String) = place(u) to u.substringBefore('#').substringAfter('?', "")
        return course.chapters.any { page(it.url) == page(url) }
    }

    /** Where a page is: its host and its path, lowercase. */
    private fun place(u: String): String = u.trim().substringAfter("://").lowercase().removePrefix("www.").substringBefore('?').substringBefore('#').trimEnd('/')

    private fun under(url: String, start: String): Boolean = place(url).startsWith(place(start) + "/")

    private val FORBIDDEN = Regex(
        """\b(buy|purchase|checkout|check\s*out|pay|payment|subscribe|subscription|upgrade|unlock|tip|donate|gift|cart|order|""" +
            """post|reply|comment|message|send|chat|review|rate|rating|report|flag|follow|unfollow|like|share|invite|""" +
            """delete|remove|cancel|unsubscribe|refund|log\s*out|logout|sign\s*out|signout|settings|account|billing|""" +
            """edit|save\s+changes|submit|book|schedule|claim|redeem)\b""",
        RegexOption.IGNORE_CASE,
    )

    private val SECRET_FIELD = Regex("""\b(password|passwd|cc-|card|cvc|cvv|iban|otp|one-time|2fa|email|login|username)""", RegexOption.IGNORE_CASE)

    /** What shows more of a course says one of these, */
    private val READS = setOf(
        "show", "read", "see", "view", "load", "expand", "collapse", "hide", "open", "next", "previous", "prev", "back", "forward", "more", "less",
        "play", "replay", "mute", "unmute", "chapter", "chapters", "lesson", "lessons", "section", "sections", "part", "parts", "page", "pages",
        "module", "modules", "video", "videos", "transcript", "transcripts", "caption", "captions", "subtitles", "contents", "overview", "introduction", "summary",
        "notes", "text", "picture", "pictures", "image", "images", "guide", "guides", "reading", "details", "answers", "solutions",
        "decklist", "decklists", "sidebar",
    )

    /** and beside it numbers and these alone. */
    private val BESIDE = setOf("the", "of", "to", "a", "an", "and", "in", "on", "at", "all", "full", "whole", "this", "table", "list", "deck", "continue", "go", "skip", "from", "here", "up", "down", "pause", "resume", "close")

    /** The marks that say nothing: those of a sentence, and the arrows of a page that opens or turns. */
    private const val MARKS = ".,:;!?'\"()[]<>/|&+-\u2010\u2013\u2014\u2026\u00b7\u2022\u2018\u2019\u201c\u201d\u00ab\u00bb\u2039\u203a\u2190\u2191\u2192\u2193\u25b2\u25b4\u25b6\u25b8\u25ba\u25bc\u25be\u25c0\u25c2\u25c4\u00d7\u2715"

    /** What a button with no words of its own names itself by, where it plays, turns or opens. */
    private val SIGNS = setOf("play", "pause", "next", "previous", "prev", "expand", "collapse", "transcript", "captions")

    /** What says that a button is a player's. */
    private val PLAYER = setOf("play", "pause", "player", "video", "audio")

    private fun words(of: String): List<String> = of.split(JOINS).filter { it.isNotEmpty() }.map { it.lowercase() }

    /** Whether every word of [text] is one the study knows, and nothing else stands in it. */
    private fun known(text: String): Boolean =
        text.all { it in 'a'..'z' || it in 'A'..'Z' || it in '0'..'9' || it in MARKS || it.isWhitespace() } &&
            words(text).all { it in READS || it in BESIDE || it.all { c -> c in '0'..'9' } }

    /** Whether [e] says, in words known to the study, that it shows more of the course, and is called nothing else beside them. */
    private fun reads(e: PageElement): Boolean {
        if (!known(e.text) || !known(e.label)) return false
        val said = words(e.text).ifEmpty { words(e.label) }
        val named = words(e.hints)
        if (said.isEmpty()) return named.any { it in SIGNS }
        return said.any { it in READS } || (said.any { it == "pause" || it == "resume" } && named.any { it in PLAYER })
    }

    /** Whether [e] is a link to another page, which the study opens by its address and never presses. */
    fun isLink(e: PageElement): Boolean =
        e.tag.equals("a", ignoreCase = true) && !e.acts && (e.href.startsWith("https://", ignoreCase = true) || e.href.startsWith("/"))

    private val PRESSED_TAGS = setOf("a", "button", "summary", "input")
    private val PRESSED_ROLES = setOf("button", "link", "tab")

    /**
     * Why [e] may not be pressed in [course], or null when it may. [heard]: it is not what is pressed but what that stands in,
     * and hears the press too; a plain box that says nothing of itself is then judged by its names alone.
     */
    fun clickRefusal(e: PageElement, course: Course, heard: Boolean = false): String? {
        val leads = e.href.isNotBlank() && !e.href.startsWith("#") && !e.href.startsWith("javascript:", ignoreCase = true)
        val link = !heard && isLink(e)
        val words = (e.text + " " + e.hints).trim()
        val tag = e.tag.lowercase()
        val type = e.type.lowercase()
        // Its words are refused all the same; that its address may be opened is said, since "Review" names a chapter too.
        val address = if (link && inGuide(e.href, course) && openRefusal(Chapters.absolute(e.href, course.start) ?: e.href, course) == null) " Its address may be opened with browser_open." else ""
        return when {
            tag == "input" && type != "button" -> "Fields are never typed in or pressed: the study only reads and follows links."
            tag == "textarea" || tag == "select" -> "Fields are never typed in or pressed."
            SECRET_FIELD.containsMatchIn(e.hints) && tag != "a" -> "That is a login or payment field: never touched."
            e.download -> "Downloads are never started."
            type == "submit" || (e.inForm && tag != "a") -> "Forms are never sent."
            FORBIDDEN.containsMatchIn(words) -> "“${words.take(60)}” could buy, post, change or end something: the study never presses it.$address"
            leads && openRefusal(Chapters.absolute(e.href, course.start) ?: e.href, course) != null -> openRefusal(Chapters.absolute(e.href, course.start) ?: e.href, course)
            // Reading, whatever its title says ("Ordering your end board"), since it is opened and not pressed.
            link && (DbReplays.isReplay(e.href) || inGuide(e.href, course)) -> null
            tag == "summary" || (tag != "input" && tag != "a" && (e.role.lowercase() == "tab" || e.opens)) -> null
            tag == "a" && !link && !heard && (e.role.lowercase() == "tab" || e.opens) -> null
            heard && e.text.isBlank() && known(e.label) && tag !in PRESSED_TAGS && e.role.lowercase() !in PRESSED_ROLES -> null
            reads(e) -> null
            else -> "“${words.take(60)}” is not known to only show more of the course: the study leaves it alone."
        }
    }
}

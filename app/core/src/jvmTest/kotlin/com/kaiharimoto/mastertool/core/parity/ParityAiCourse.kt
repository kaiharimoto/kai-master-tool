package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.course.BrowseGuard
import com.kaiharimoto.mastertool.core.ai.course.Chapter
import com.kaiharimoto.mastertool.core.ai.course.Chapters
import com.kaiharimoto.mastertool.core.ai.course.Course
import com.kaiharimoto.mastertool.core.ai.course.CourseCodec
import com.kaiharimoto.mastertool.core.ai.course.CourseDepth
import com.kaiharimoto.mastertool.core.ai.course.CourseOrphans
import com.kaiharimoto.mastertool.core.ai.course.CoursePaths
import com.kaiharimoto.mastertool.core.ai.course.CourseText
import com.kaiharimoto.mastertool.core.ai.course.HumanPace
import com.kaiharimoto.mastertool.core.ai.course.PageElement
import com.kaiharimoto.mastertool.core.ai.course.PageImage
import com.kaiharimoto.mastertool.core.ai.course.PageSnapshots
import com.kaiharimoto.mastertool.core.ai.course.ReplayExam
import com.kaiharimoto.mastertool.core.ai.course.ReplayLibrary
import com.kaiharimoto.mastertool.core.ai.course.ReplayRef
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.4b, `course-guard` and `course-kept`: what a course study may open and press (`BrowseGuard`), the chapters read off a
 * contents page (`Chapters`), a chapter's text a part at a time (`CourseText`), how fast (`HumanPace`); and what is kept of a
 * course: `course.json` (`CourseCodec`, kai's stored data, every shape an older build wrote), its paths, its replays found
 * and held out (`ReplayExam`), a page kept whole (`PageSnapshots`), the replay library's index and a course whose deck is
 * gone (`CourseOrphans`). Every address, name and word is made up; a replay's page is DuelingBook's (the one site the app
 * itself names) with a number that is nobody's.
 */
internal object ParityAiCourse {
    fun lanes(): List<ParityLane> = listOf(guard(), kept())

    /** How a course goes into an input: its defaults left out. The port reads it as it reads `course.json`. */
    private val small = Json { encodeDefaults = false }

    fun text(c: Course): JsonPrimitive = JsonPrimitive(small.encodeToString(Course.serializer(), c))

    fun strs(xs: Iterable<String>): JsonArray = buildJsonArray { xs.forEach { add(JsonPrimitive(it)) } }

    fun ints(xs: Iterable<Int>): JsonArray = buildJsonArray { xs.forEach { add(JsonPrimitive(it)) } }

    fun opt(x: String?): JsonElement = x?.let { JsonPrimitive(it) } ?: JsonNull

    fun links(xs: List<Pair<String, String>>): JsonArray = buildJsonArray { xs.forEach { add(strs(listOf(it.first, it.second))) } }

    /** Cases one after another, each named by its operation and its place. */
    class Cases {
        val all = ArrayList<ParityCase>()

        fun ask(op: String, input: JsonObjectBuilder.() -> Unit, expect: JsonElement) {
            all += ParityCase("$op ${all.size}", buildJsonObject { put("op", op); input() }, expect)
        }
    }

    const val START = "https://courses.example/@ada/guides/made-up-masterclass"

    fun replay(id: String): String = "https://www.duelingbook.com/replay?id=$id"

    private val course = Course("c1", START, hosts = listOf("CDN.Courses.example", "www.video.example", " ", "courses.example"))

    // ---- course-guard ---------------------------------------------------------------------------------------------

    private val addresses = listOf(
        "https://evil.example%2f.courses.example/", "https://evil.example%23.courses.example/", "https://evil.example\uff0f.courses.example/", "https://courses\u3002example/", "https://c\u00f3urses.example/", "https://evil.example;.courses.example/",
        "https://[::1].courses.example/", "https://courses.example:x/", "https://courses.example:443:1/", "https://courses.example:%34/", "https://courses.example:/x", "https://a_b-1.courses.example/", "https://courses.example./", "https://.courses.example/",
        "", " ", "://", "://courses.example/x", "https://", "https:///x", "http://courses.example/x", START, "$START/1", " $START/1 ", "HTTPS://Courses.Example/x",
        "https://www.courses.example", "https://www.www.courses.example/x", "https://a.b.courses.example/x", "https://notcourses.example/x", "https://courses.example.evil.example/x",
        "https://courses.example:443/x", "https://courses.example:pass_@evil.example/x", "https://evil.example\\@courses.example/x", "https://evil.example\\courses.example/x",
        "https://evil.example\\.courses.example/x", "https://evil.example/courses.example", "https://evil.example?courses.example", "https://evil.example#.courses.example",
        "https://ada_@courses.example/x", "https://cour ses.example/x", "https://courses.example\t.evil.example/x", "https://courses.example\n/x", "https://courses.example\u00a0/x",
        "https://courses.example\u0085/x", "https://courses.example\u200b/x", "https://courses.example\u0000/x", "ht tps://courses.example/x", "https:/\\courses.example/x", "https:\\\\courses.example/x",
        "https:courses.example/x", "//courses.example/x", "javascript:alert(1)//courses.example", "javascript://courses.example/%0aalert(1)", "data:text/html,https://courses.example/", "file:///etc/courses.example",
        "view-source:https://courses.example/x", "blob:https://courses.example/x", "h2://courses.example", "https://evil.example%2f.courses.example/x", "https://evil.example%23.courses.example/x",
        "https://evil.example\uff0f.courses.example/x", "https://evil.example\u3002courses.example/x", "https://courses.example./x", "https://courses.example.", "https://.courses.example/x", "https://[::1]/x", "https://127.0.0.1/x",
        "https://COURSES.EXAMPLE/@ada/guides/made-up-masterclass/2", "https://cdn.courses.example/a", "https://video.example/a", "https://player.video.example/a", "https://www.video.example/a", "https://video.example.co/a",
        "https://\u0130.courses.example/x", "https://courses.example/a b", "https://courses.example/a@b", "https://courses.example/\\@evil.example", "https://courses.example?x=\\@evil.example",
        replay("900000001"), replay("900000001-900000002"), replay("900000001") + "&game=2", "http://www.duelingbook.com/replay?id=900000001", "https://duelingbook.com/replay/?id=900000001",
        "https://www.duelingbook.com/REPLAY?ID=1", "https://www.duelingbook.com/REPLAY?id=1", "https://www.duelingbook.com/replay", "https://www.duelingbook.com/replay?x=1&id=900000003", "https://www.duelingbook.com/replay#?id=900000003",
        "https://www.duelingbook.com/", "https://www.duelingbook.com/deck?id=900000001", "https://www.duelingbook.com/replay/x?id=900000001", "https://www.duelingbook.com.evil.example/replay?id=900000001",
        "https://evil.example\\@www.duelingbook.com/replay?id=900000001", "https://ada_@www.duelingbook.com/replay?id=900000001", "https://sub.duelingbook.com/replay?id=900000001", "https://www.duelingbook.com:8443/replay?id=900000001",
        "https://evil.example/replay?id=900000001&u=https://www.duelingbook.com/replay?id=900000001", "https://${"long".repeat(30)}", "not an address at all but a sentence that is a good deal longer than eighty characters, to be cut",
    )

    /** Addresses that do something, and some that only read as if they did. */
    private val doings = listOf(
        "/logout", "/people/sign_out", "/cart/add?id=1", "/x?add-to-cart=12", "/x?wc-ajax=add_to_cart", "/checkout.php", "/Order-Now", "/buyNow", "/x?action=delete", "/x?do=log-out", "/%6cogout", "/%256cogout", "/%25256cogout", "/%2525256cogout", "/%252525256cogout",
        "/x%2fcart", "/x%5ccart", "/cart;x=1/2", "/x;cart/2", "/#/checkout", "/#!/x?do=buy", "/#checkout", "/#/a/cart?x=1", "/posts/3/like", "/thread/3/post", "/post/123-a-plan", "/post/", "/u/joe/follow", "/@ada/guides/made-up-masterclass/buy",
        "/@ada/guides/made-up-masterclass/..;/x", "/@ada/guides/made-up-masterclass/..%2f..%2fx", "/@ada/guides/made-up-masterclass/%252e%252e/x", "/@ada/guides/made-up-masterclass/...", "/@ada/guides/made-up-masterclass/.x", "/subscribe/monthly", "/cancel-subscription",
        "/how-to-order-your-lines", "/@ada/guides/made-up-masterclass/tip-3", "/@ada/guides/made-up-masterclass/follow-up", "/@ada/guides/made-up-masterclass/the-order", "/@ada/guides/made-up-masterclass/review", "/@ada/guides/made-up-masterclass/3/post", "/@ada/guides/made-up-masterclass/order-now", "/@ada/guides/made-up-masterclass/add-to-cart",
        "/@ada/guides/made-up-masterclass/delete-comment", "/@ada/guides/made-up-masterclass/3?do=post", "/@ada/guides/made-up-masterclass/3#/review", "/@ada/guides/made-up-masterclass#/tip-3", "/@ada/guides/tip-3", "/tip-3", "/leave", "/accept", "/bookings", "/ordering-your-end-board", "/follow-up-plays", "/2?utm_source=share&ref=order", "/2?UTM_x=buy;via=cart;cart=1", "/2?lesson=2&t=90", "/3#order", "/tips", "/order-2", "/buy-to-win", "/buy.now", "/BUY.HTML", "/buy.html.php", "/book/1", "/book",
        "/x?next=/cart", "/x?a=b=checkout", "/x?q=1,buy", "/x?q=order%20now", "/x?q=order+now", "/x?post=3", "/x?view=post", "/x?view=post/3", "/x??buy", "/x?=buy", "/x?&&buy", "/?buy", "/add/to/me", "/sign-out-now", "/wc-api/v3/orders", "/a/like?x#like", "/ buy /x",
        "/b\u00fcy", "/buy\u017f", "/li\u212ae", "/\u0130like", "/x/%zz/%2", "/x/%00buy", "/x/%0abuy", "/%e4%ba%ba/buy", "/addToCart", "/ADDToCart", "/xBuy", "/buy2Win", "/buy2", "//cart", "/x//cart//", "/members/login?x", "/x#/sign-in", "/%6cog%69n",
    ).flatMap { listOf("https://courses.example$it", "https://cdn.courses.example$it") } + listOf(
        "https://checkout.courses.example/x", "https://buy-now.courses.example/", "https://post.courses.example/", "https://cart2.courses.example/", "https://www.cart.courses.example/x", "https://courses.example", "https://courses.example?buy", "https://courses.example#/buy",
        "https://checkout.duelingbook.com/replay?id=1", "https://www.duelingbook.com/replay?id=900000001&do=buy",
    )

    /** A guide that is a whole site, and what its list of chapters names of it. */
    private val whole = Course("w", "https://joe.example/", chapters = listOf(Chapter(1, "A", "https://joe.example/going-first"), Chapter(2, "B", "https://www.joe.example/?p=2"), Chapter(3, "C", "https://joe.example/Lines/#one"), Chapter(4, "D", "https://joe.example/buy")))

    private val wholes = listOf(
        "/going-first", "/Going-First/#top", "https://www.joe.example/going-first", "/?p=2", "?p=2", "/?p=2#x", "/?P=2", "/?p=3", "/?p=2&x", "/", "", "#a", "/members", "/going-first/x", "/going-first?x=1", "/lines", "/lines?", "/buy", "/going-first/../members", "//evil.example/going-first",
        "http://joe.example/going-first", "https://sub.joe.example/going-first", "https://joe.example:8/going-first", "/;x", "/going-first;x",
    )

    private val logins = listOf(
        "https://courses.example/%4Cogin", "https://courses.example/login;j=1/x", "https://courses.example/login.php", "https://courses.example/login.PHP?x", "https://courses.example/login.txt", "https://courses.example/log_in", "https://courses.example/oauth2/x",
        "https://courses.example/#/login", "https://courses.example/#!/members/sign-in?x=1", "https://courses.example/#login", "https://courses.example/x#/author/ada", "https://login.courses.example/", "https://auth.example", "https://login/", "https://my.login.example/", "https://courses.example/%2Elogin", "https://courses.example/%zzlogin",
        START, "$START/chapter-3", "https://courses.example/login", "https://courses.example/LOGIN/", "https://courses.example/a/log-in/b", "https://courses.example/auth/callback", "https://courses.example/sign-in?x=1",
        "https://courses.example/Sessions/new", "https://accounts.example/sso/start", "https://courses.example/register#top", "https://courses.example/people/sign_in", "https://courses.example/log_in", "https://courses.example/sign_up",
        "https://courses.example/oauth/authorize?redirect_uri=https://courses.example/", "https://courses.example/oauth/authorize", "https://courses.example/authorize?redirect_uri=x", "https://courses.example/login.php?next=/guide", "https://courses.example/login.php",
        "https://courses.example/u?next=%2Flogin", "https://courses.example/u?next=%2FLogin%2Fx", "https://courses.example/u?next=2", "https://courses.example/u?NEXT=/login", "https://courses.example/u?after=/login", "https://courses.example/u?a=1&&return_to=/x?auth",
        "https://courses.example/author/ada", "https://courses.example/author/ada?next=2", "https://courses.example/sessions-of-practice?next=2", "https://courses.example/#/login", "https://courses.example/x#login?next=/login", "https://courses.example/a\\login",
        "https://login.example/", "login", "/login", "", "https://courses.example", "https://courses.example?next=/login", "https://courses.example/%6cogin", "https://courses.example/login;j=1", " https://courses.example/signup ",
        "https://courses.example/x?redirect", "https://courses.example/signing?redirect", "https://courses.example/x?u=session&next=1", "https://courses.example/x?returnUrl=a=sso", "https://courses.example/\u017fession",
    )

    private val hrefs = listOf(
        "", " ", "#top", "/", "/@ada/guides/made-up-masterclass/2", "/@ada/guides/made-up-masterclass", "/@ada/guides/made-up-masterclass/", "/@ada/guides/made-up-masterclass2/x", "chapter-2", "made-up-masterclass/2", "?p=2", "../x",
        "//courses.example/@ada/guides/made-up-masterclass/3", "//evil.example/@ada/guides/made-up-masterclass/3", "$START/2?x=1#y", "https://www.courses.example/@ADA/guides/made-up-masterclass/2", "http://courses.example/@ada/guides/made-up-masterclass/2",
        "https://sub.courses.example/@ada/guides/made-up-masterclass/2", "$START/../../../checkout", "$START/..\\..\\..\\checkout", "$START/%2e%2e/%2e%2e/%2e%2e/checkout", "$START?x=/2", "$START#/2", "mailto:ada_@courses.example", "javascript:void(0)", "a:b", " $START/2 ",
        "HTTPS://courses.example/@ada/guides/made-up-masterclass/2", "https://evil.example\\@courses.example/@ada/guides/made-up-masterclass/2", "https://courses.example:444/@ada/guides/made-up-masterclass/2",
    )

    private fun e(tag: String, text: String = "", href: String = "", type: String = "", role: String = "", inForm: Boolean = false, download: Boolean = false, hints: String = "") =
        PageElement(7, tag, text, href, type, role, inForm, download, hints)

    private val forbidden = listOf(
        "Buy", "purchase", "Checkout", "check  out", "Pay now", "payment", "Subscribe", "subscription", "Upgrade", "unlock", "tip", "Donate", "gift", "cart", "Order", "post", "Reply", "comment", "message", "Send", "chat", "review", "rate",
        "rating", "Report", "flag", "follow", "unfollow", "like", "Share", "invite", "delete", "remove", "cancel", "unsubscribe", "refund", "Log out", "logout", "sign\u00a0out", "Sign out", "signout", "settings", "account", "billing", "edit",
        "save changes", "submit", "Book", "schedule", "claim", "Redeem", "BUY!", "pre-order", "buy\u017f", "Buying", "Purchases", "Ordering your end board", "B uy", "Buy\u200bnow", "Comprar", "Add to bag", "Enroll", "Publish", "Confirm", "Upvote",
        "Show more", "Next", "Play", "\u0412uy", "l\u0130ke", "LI\u212aE", "postpone", "separate", "cancel-it", "like_this", "7 comment", "comment7",
    )

    private val elements = buildList {
        forbidden.forEach { w ->
            add(e("button", w))
            add(e("a", w, "https://courses.example/other"))
        }
        listOf("", "text", "password", "submit", "SUBMIT", "checkbox", "Radio", "button", "image", "email", "file", "search", "reset").forEach { t ->
            add(e("input", "ok", type = t)); add(e("button", "ok", type = t)); add(e("INPUT", "ok", type = t, inForm = true)); add(e("a", "ok", "$START/2", type = t))
        }
        listOf("textarea", "select", "TEXTAREA", "Select", "div", "summary", "iframe").forEach { t -> add(e(t, "ok")); add(e(t, "ok", inForm = true)); add(e(t, "ok", hints = "password")) }
        listOf("password", "new-passwd", "cc-number", "card number", "cardinal", "discard", "cvc", "xcvv", "iban", "otp", "one-time-code", "2fa", "EMAIL", "login", "username", "off", "pay with").forEach { h ->
            add(e("button", "Go", hints = h)); add(e("div", "Go", hints = h)); add(e("a", "Go", "https://courses.example/x", hints = h)); add(e("input", "Go", type = "checkbox", hints = h))
        }
        hrefs.forEach { h -> add(e("a", "Buy the next one", h)); add(e("a", "Next", h)); add(e("A", "Next", h, inForm = true)); add(e("button", "Next", h)) }
        listOf("https://evil.example/", "http://courses.example/x", replay("900000001"), "https://www.duelingbook.com/", "JavaScript:void(0)", " javascript:void(0)", "java\tscript:alert(1)", "#buy", "/relative", "tel:1").forEach { h ->
            add(e("a", "Go", h)); add(e("span", "Go", h, role = "link"))
        }
        listOf("Going second", "Comprar", "Buy", "", "5").forEach { w ->
            for (tag in listOf("summary", "SUMMARY", "button", "a", "div", "input")) for (role in listOf("", "tab", "TAB", "tablist")) for (opens in listOf(false, true)) {
                add(e(tag, w, role = role, type = if (tag == "input") "button" else "").copy(opens = opens))
            }
            add(e("a", w, "https://courses.example/other").copy(opens = true)); add(e("a", w, "https://evil.example/", role = "tab")); add(e("a", w, replay("900000001")))
        }
        listOf("Read and accept", "Next: enrol", "Show me what it costs", "Show \u0432\u0441\u0451", "Show more \u8cfc\u5165", "More \u00e9", "Next \ud83d\uded2").forEach { w -> add(e("button", w)) }
        val turns = listOf("Show", "more", "Read", "Next", "Continue", "reading", "Go", "to", "the", "chapter", "12", "Play", "video", "\u2192", "\u25b6", "\u25be", "...", "Buy", "now", "Comprar", "\u00e9", "\u0130", "\u212a", "\u00a0", "-", "'", "_", "*", "\ud83d\uded2", "Close", "all", "list")
        ParityStir.texts("what a button says", turns + listOf("Show more", "Continue reading", "Go to the next chapter", "Table of contents", "SHOW 12 MORE \u25be"), turns).forEach { w -> add(e("button", w)) }
        listOf("play", "PLAY", "player-play", "player", "next buy", "swiper button next", "x_next", "expand", "transcript captions", "previous", "prev", "pause", "\u25b6", "nextdoor").forEach { h ->
            add(e("button", "", hints = h)); add(e("button", "\u25b6", hints = h)); add(e("button", "5", hints = h))
        }
        listOf("Show more", "Buy", "Comprar", "", "Next", "Ordering your end board").forEach { w ->
            for (h in listOf("$START/2", "$START#", "#", "", "/", "javascript:void(0)", "https://courses.example/other", "https://courses.example/cart", "$START/2/buy", replay("900000001"), "https://evil.example/")) for (acts in listOf(false, true)) add(e("a", w, h).copy(acts = acts))
            add(e("a", w, "$START/2", role = "tab").copy(acts = true)); add(e("a", w, "$START/2").copy(acts = true, opens = true)); add(e("button", w).copy(acts = true))
            listOf("Show more", "Comprar", "buy it", "12", "\u25b6", " ", "Pause", "\u00e9").forEach { l -> add(e("button", w).copy(label = l)); add(e("a", w, "$START/2").copy(label = l)); add(e("a", w, "$START/2").copy(label = l, acts = true)); add(e("div").copy(label = l)) }
        }
        for (w in listOf("Pause", "Resume", "Close", "Answer", "Resume video", "Close section", "Pause 2", "Resume 2")) for (h in listOf("", "player", "video-player", "Audio", "players", "plan")) add(e("button", w, hints = h))
        for (t in listOf("checkbox", "radio", "button", "BUTTON", "")) add(e("input", "read", type = t))
        for (h in doings) add(e("a", "Next chapter", h))
        for (h in listOf("review", "tip-3", "buy", "3?do=post", "3")) for (w in listOf("Review", "Post-side games", "Next")) { add(e("a", w, "$START/$h")); add(e("a", w, "$START/$h").copy(acts = true)) }
        add(e("a", "Get it", "$START/file.zip", download = true)); add(e("button", "Get it", download = true)); add(e("a", "Next", "$START/2", type = "submit")); add(e("a", "Next", "https://courses.example/y", type = "submit"))
        add(e("button", "A long name that goes on and on past sixty characters, with order in it near the front of the words"))
        add(e("button", "  spaces  ", hints = "  share this ")); add(e("button", "", hints = "")); add(e("a"))
    }

    /** What a button stands in, and hears its press. */
    private val boxes = listOf(
        e("div").copy(label = "Show more"), e("div").copy(label = "Comprar"), e("div", " ").copy(label = "5"), e("li").copy(label = "\u00e9"), e("a", role = "tab"), e("a").copy(opens = true), e("a", "Next", "$START/2"), e("a", "Comprar", "$START/2"), e("section").copy(opens = true),
        e("div"), e("DIV", "  "), e("section", hints = "buy it all"), e("div", hints = "share-panel share panel"), e("div", role = "button"), e("div", role = "Tab"), e("div", role = "link"), e("div", role = "tabpanel"),
        e("div", "Buy"), e("div", "Comprar"), e("button"), e("summary"), e("input", type = "checkbox"), e("a"), e("a", href = "$START/2"), e("a", href = "https://courses.example/other"), e("li", "", inForm = true), e("label", hints = "email"),
    )

    private val contents = listOf(
        listOf("Home" to "/", "The whole guide" to START, "Another guide" to "${START}2/x", "Continue" to "$START/2", "1. The plan" to "$START/1", "2. The lines" to "$START/2#top", "Reviews" to "$START/reviews", "Buy" to "$START/checkout", "3. Elsewhere" to "https://evil.example/@ada/guides/made-up-masterclass/3", "2. Again" to "$START/2/"),
        listOf("Only one" to "$START/1"),
        listOf("Next lesson \u2192" to "$START/1", "\u2192" to "$START/2", "\u2190 Prev" to "$START/3", "Nextdoor" to "$START/3", "" to "$START/4", "  " to "$START/5", "readiness" to "$START/6", "Read" to "$START/7", "\u00ab \u2039 back" to "$START/8"),
        listOf("One" to "made-up-masterclass/1", "Two" to "//www.courses.example/@ada/guides/made-up-masterclass/2?x=1", "Three" to "http://courses.example/@ada/guides/made-up-masterclass/3", "Four" to "https://COURSES.example/@ada/guides/made-up-masterclass/4", "Case" to "https://courses.example/@Ada/guides/made-up-masterclass/5", "In" to "$START/Comments", "Deep" to "$START/a/b/c"),
        listOf("Go to the start" to "$START/9", "Up next" to "$START/8", "Viewing angles" to "$START/7", "Start" to "$START/7"),
        listOf("The plan\n  every card and why  \n12 minutes" to "$START/1", ("A long first line that ends, " + "word ".repeat(30) + "\nshort") to "$START/2", ("x".repeat(130) + "\ny".repeat(40)) to "$START/3", ("Short first\n" + "z ".repeat(100)) to "$START/4", ("w".repeat(61) + " " + "v".repeat(80) + "\n" + "u".repeat(30)) to "$START/5"),
        emptyList(),
    )

    private val titles = listOf(
        "", " \n ", "Short", "  Two \n lines ", "a".repeat(160), "a".repeat(161), "b".repeat(119) + " c\n" + "d".repeat(60), "b".repeat(120) + " c\n" + "d".repeat(60), "b".repeat(121) + "\n" + "d".repeat(60),
        "e".repeat(60) + " " + "f".repeat(80) + "\n" + "g".repeat(40), "e".repeat(61) + " " + "f".repeat(80) + "\n" + "g".repeat(40), "One, two; three: four - five \u2014 six \u00b7 " + "seven ".repeat(30), "h".repeat(100) + " ,;:-\u2014\u00b7 " + "i".repeat(80),
        "\n\n  first  \n" + "j ".repeat(100), "\r\nk\r" + "l".repeat(200),
    )

    private fun guard(): ParityLane {
        val c = Cases()
        val plain = Course("c2", "https://www.solo.example:8080/guide")
        val none = Course("c3", "not an address")
        for (x in listOf(course, plain, none, Course("c4", "", hosts = listOf("www.", "A.example", "a.example")))) c.ask("hosts", { put("course", text(x)) }, strs(BrowseGuard.hosts(x)))
        val parts = listOf("https://", "http://", "/", "\\", "@", ":", "#", "?", "=", "&", ".", "www.", "courses.example", ".evil.example", "%2f", "%2F", ":8443", "javascript:", "login", "/auth", "next=", "redirect", "/@ada/guides/made-up-masterclass", "..", "\t", "duelingbook.com/replay?id=1")
        for (u in addresses + ParityStir.texts("addresses", addresses, parts)) {
            c.ask("host", { put("url", u) }, JsonPrimitive(BrowseGuard.host(u)))
            c.ask("open", { put("url", u); put("course", text(course)) }, opt(BrowseGuard.openRefusal(u, course)))
            for (r in listOf(false, true)) c.ask("landed", { put("url", u); put("replay", r); put("course", text(course)) }, opt(BrowseGuard.landedRefusal(u, course, r)))
        }
        for (u in doings + ParityStir.texts("doings", doings, listOf("cart", "buy", "order", "post", "log", "out", "-", "_", "/", "%2f", "%63", "?", "&", ";", "=", "#/", "..", "add", "To", "Now", "a", "2", ".php"))) c.ask("open", { put("url", u); put("course", text(course)) }, opt(BrowseGuard.openRefusal(u, course)))
        val orders = Course("o", "https://courses.example/orders/guide")
        for (u in listOf("/orders/guide/2", "/orders/guide", "/orders", "/orders/other", "/orders/guide/2/cancel", "/Orders/guide/2", "/guide/orders", "/orders/guide?do=buy")) for (h in listOf("courses.example", "www.courses.example", "a.courses.example")) c.ask("open", { put("url", "https://$h$u"); put("course", text(orders)) }, opt(BrowseGuard.openRefusal("https://$h$u", orders)))
        for (u in listOf("/review", "/tip-3", "/follow-up", "/a/review", "/a/tip-3", "/lines", "/buy", "/review/a")) c.ask("open", { put("url", "https://joe.example$u"); put("course", text(whole)) }, opt(BrowseGuard.openRefusal("https://joe.example$u", whole)))
        for (h in wholes) for (x in listOf(whole, whole.copy(start = "https://joe.example"), whole.copy(start = "https://www.joe.example/?x#a"))) c.ask("inGuide", { put("href", h); put("course", text(x)) }, JsonPrimitive(BrowseGuard.inGuide(h, x)))
        for (h in wholes) for (w in listOf("Comprar", "Next")) e("a", w, Chapters.absolute(h, whole.start) ?: h).let { x -> c.ask("click", { put("element", small.encodeToString(PageElement.serializer(), x)); put("course", text(whole)) }, opt(BrowseGuard.clickRefusal(x, whole))) }
        for (u in listOf("https://solo.example/x", "https://www.solo.example/x", "https://x.solo.example/", "https://courses.example/")) {
            c.ask("open", { put("url", u); put("course", text(plain)) }, opt(BrowseGuard.openRefusal(u, plain)))
            c.ask("open", { put("url", u); put("course", text(none)) }, opt(BrowseGuard.openRefusal(u, none)))
            c.ask("landed", { put("url", u); put("replay", false); put("course", text(none)) }, opt(BrowseGuard.landedRefusal(u, none)))
        }
        for (u in logins + ParityStir.texts("logins", logins, parts + listOf("sign-in", "session", "sso", "oauth", "signup", "register", "-", "_", "in"))) for (p in listOf(false, true)) c.ask("login", { put("url", u); put("password", p) }, JsonPrimitive(BrowseGuard.loginPage(u, p)))
        for (h in hrefs + ParityStir.texts("hrefs", hrefs, parts)) for (x in listOf(course, Course("s", "$START/"), Course("q", "$START?tab=1#a"), none)) {
            c.ask("inGuide", { put("href", h); put("course", text(x)) }, JsonPrimitive(BrowseGuard.inGuide(h, x)))
            c.ask("absolute", { put("href", h); put("page", x.start) }, opt(Chapters.absolute(h, x.start)))
        }
        for (x in elements) c.ask("click", { put("element", small.encodeToString(PageElement.serializer(), x)); put("course", text(course)) }, opt(BrowseGuard.clickRefusal(x, course)))
        for (x in elements.filter { it.text.length < 9 } + boxes) c.ask("click", { put("element", small.encodeToString(PageElement.serializer(), x)); put("course", text(course)); put("heard", true) }, opt(BrowseGuard.clickRefusal(x, course, heard = true)))
        val menu = listOf("Next", "Previous", "Go to", "Continue", "Start", "Up next", "Back", "Read", "Resume", "\u2192", "\u2190", "1.", "lesson", "the plan", "Chapter 2", "View", "Home", "Reviews", "now", "here", "more")
        for (t in ParityStir.texts("link titles", menu, menu)) { val xs = listOf(t to "$START/1", "Two" to "$START/2"); c.ask("links", { put("links", links(xs)); put("start", START) }, buildJsonArray { Chapters.fromLinks(xs, START).forEach { ch -> add(buildJsonArray { add(JsonPrimitive(ch.n)); add(JsonPrimitive(ch.title)); add(JsonPrimitive(ch.url)) }) } }) }
        for (xs in contents) for (s in listOf(START, "$START/", "not an address")) c.ask("links", { put("links", links(xs)); put("start", s) }, buildJsonArray {
            Chapters.fromLinks(xs, s).forEach { ch -> add(buildJsonArray { add(JsonPrimitive(ch.n)); add(JsonPrimitive(ch.title)); add(JsonPrimitive(ch.url)) }) }
        })
        for (t in titles + ParityStir.texts("titles", titles, listOf("word ".repeat(12), "\n", ", ", " \u2014 ", ". ", "x".repeat(40), "Two", "  "))) c.ask("title", { put("text", t) }, JsonPrimitive(Chapters.title(t)))
        val long = (1..60).joinToString("\n") { k -> "Line $k " + "word ".repeat(k % 7 + 3) } + " \ud83c\udccf the end"
        for (t in listOf("", "short", long, "x".repeat(700), "x".repeat(400) + "\n" + "y".repeat(400), "x".repeat(250) + "\n" + "y".repeat(500), "x".repeat(500) + "\nzz")) {
            for ((from, count) in listOf(0 to 500, 0 to 12_000, 0 to 1, 100 to 600, -5 to 700, 5_000 to 500, 250 to 500, 0 to 90_000, 650 to 501)) {
                c.ask("part", { put("text", t); put("from", from); put("count", count) }, JsonPrimitive(CourseText.part(t, from, count)))
            }
        }
        c.ask("part", { put("text", long.repeat(40)); put("from", 7); put("count", CourseText.PART) }, JsonPrimitive(CourseText.part(long.repeat(40), 7)))
        for (t in listOf("", " ", "one", "one two", " a - b \u2014 c ", "a\u00a0b", "a\u2003b c", "1 2 3.", "\ud83c\udccf x", "\u4e2d\u6587 \u0661", "a\u000bb\u000cc\u001cd", "- - -")) c.ask("words", { put("text", t) }, JsonPrimitive(CourseText.words(t)))
        for ((last, now, roll) in listOf(Triple(0L, 5L, 0.5), Triple(-1L, 5L, 0.5), Triple(1000L, 1000L, 0.0), Triple(1000L, 1000L, 1.0), Triple(1000L, 1000L, 7.0), Triple(1000L, 1000L, -7.0), Triple(1000L, 9000L, 0.33333), Triple(1000L, 13_000L, 0.0), Triple(1000L, 90_000L, 0.9), Triple(1L, 1L, Double.NaN))) {
            c.ask("wait", { put("last", last); put("now", now); put("roll", ParityJson.double(roll)) }, JsonPrimitive(HumanPace.wait(last, now, roll)))
        }
        for ((day, loads) in listOf(0L to 0, 20_000L to 149, 20_000L to 150, 20_001L to 151, 20_000L to 3)) for (now in listOf(20_000L * 86_400_000, 20_001L * 86_400_000 - 1, 20_001L * 86_400_000, 5L)) {
            val x = Course("p", START, loadsDay = day, loads = loads)
            val y = HumanPace.loaded(x, now)
            c.ask("pace", { put("course", text(x)); put("now", now) }, buildJsonObject {
                put("day", y.loadsDay); put("loads", y.loads); put("spent", HumanPace.spent(x, now)); put("then", HumanPace.spent(y, now)); put("tomorrow", HumanPace.untilTomorrow(now))
            })
        }
        c.ask("constants", {}, ints(listOf(Chapters.MIN, Chapters.TITLE, Chapters.TITLE_CUT, CourseText.PART, HumanPace.MIN_GAP_MS.toInt(), HumanPace.JITTER_MS.toInt(), HumanPace.DAILY)))
        return ParityLane("course-guard", "core/ai/course/BrowseGuard.kt, Chapters.kt, HumanPace.kt: what a course study may open and press, a guide's chapters, a text a part at a time, how fast", c.all)
    }

    // ---- course-kept ----------------------------------------------------------------------------------------------

    /** `course.json` as builds wrote it, and files that are not one. */
    private val stored = listOf(
        "", "  ", "null", "[]", "{}", "{\"id\":\"c\"}", "{\"start\":\"s\"}", "{\"id\":\"c\",\"start\":\"s\"}", "{\"id\":null,\"start\":\"s\"}", "{id:c,start:s}", "{\"id\":\"c\",\"start\":\"s\"} x", "{\"id\":\"c\",\"start\":\"s\"",
        // 1.1.37: before replays, parts, depth.
        "{\"id\":\"c1\",\"start\":\"$START\",\"listed\":true,\"distilled\":true,\"state\":\"DONE\",\"chapters\":[{\"n\":1,\"title\":\"Intro\",\"url\":\"$START/1\",\"state\":\"NOTED\"}]}",
        // 1.1.44: a spending cap, no parts.
        "{\"id\":\"guide-x\",\"start\":\"$START\",\"deckId\":\"d1\",\"deckName\":\"Made-up\",\"chapters\":[{\"n\":1,\"title\":\"Lines\",\"url\":\"$START/1\",\"kind\":\"TEXT\",\"state\":\"READ\",\"words\":5000,\"scanned\":true,\"depth\":1,\"videoChecked\":true,\"hasVideo\":false,\"watched\":true,\"videoNote\":\"\"}]," +
            "\"listed\":true,\"distilled\":false,\"state\":\"BLOCKED\",\"note\":\"It has spent what you allowed it. Raise the limit to go on.\",\"createdAt\":1760000000000,\"updatedAt\":1760000000000,\"spent\":2000000,\"cap\":2000000,\"loadsDay\":20370,\"loads\":3,\"guideBefore\":\"\",\"reviewed\":false,\"replays\":[],\"replaysDistilled\":false,\"consolidated\":false,\"distilDepth\":0,\"examDrawn\":true}",
        // 2026-12: pointed at a deck.
        "{\"id\":\"guide-x\",\"start\":\"$START\",\"title\":\"The guide\",\"author\":\"A\",\"hosts\":[\"courses.example\"],\"deckId\":\"gone\",\"deckName\":\"Old\",\"chapters\":[{\"n\":1,\"title\":\"One\",\"url\":\"$START/1\"}],\"listed\":true,\"state\":\"DONE\",\"createdAt\":1760000000000,\"updatedAt\":1760000000000}",
        // A later build's: keys and values this one does not know.
        "{\"id\":\"c\",\"start\":\"s\",\"later\":{\"a\":[1]},\"state\":\"ASLEEP\",\"chapters\":[{\"n\":1,\"title\":\"t\",\"url\":\"u\",\"kind\":\"AUDIO\",\"state\":\"LISTENED\",\"extra\":1,\"error\":null}],\"replays\":[{\"n\":1,\"url\":\"u\",\"chapter\":2,\"state\":\"LOST\",\"exam\":true,\"why\":[]}],\"guideBefore\":null,\"hosts\":null}",
        "{\"id\":\"c\",\"start\":\"s\",\"chapters\":[{\"title\":\"no number\",\"url\":\"u\"}]}", "{\"id\":\"c\",\"start\":\"s\",\"loads\":\"3\",\"spent\":\"9000000000\",\"listed\":\"true\",\"title\":7}", "{\"id\":\"c\",\"start\":\"s\",\"loads\":9000000000}", "{\"id\":\"c\",\"start\":\"s\",\"loads\":1.5}",
        "{\"id\":\"c\",\"start\":\"s\",\"id\":\"d\",\"tries\":2,\"retryAt\":1760000000000,\"partBegun\":\"ch:1-6\",\"consolidateDone\":[\"line\",\"card\"],\"distilDone\":[\"ch:1-6\"],\"guideBefore\":\"- a\\n- \\\"b\\\" \\u2014 c\"}",
        "{\"id\":\"c\",\"start\":\"s\",\"replays\":[{\"n\":3,\"url\":\"${replay("900000005")}\",\"chapter\":1,\"state\":\"NOTED\",\"attempts\":2,\"players\":\"Ada vs Bo\",\"games\":3,\"depth\":2,\"notedThrough\":4,\"sections\":9,\"notesMark\":120}],\"chapters\":[{\"n\":2,\"title\":\"t\",\"url\":\"u\",\"notedThrough\":3,\"sections\":8,\"notesMark\":0,\"saved\":true,\"pictures\":4}]}",
    )

    private val snapshots = listOf(
        "", " ", "{}", "{\"url\":\"u\"}", "{url:u}", "{\"url\":\"u\",\"title\":\"T\",\"at\":5,\"links\":[{\"text\":\"a\",\"href\":\"b\"}],\"pictures\":[{\"n\":1,\"file\":\"1.png\",\"alt\":\"the end board\",\"src\":\"s\",\"near\":\"so\",\"w\":640,\"h\":480},{\"n\":2,\"file\":\"2.jpg\"}],\"video\":true,\"later\":1}",
        "{\"url\":\"u\",\"links\":[{\"text\":\"a\"}]}", "{\"url\":\"u\",\"title\":null}", "{\"url\":\"u\",\"at\":0,\"video\":false}",
    )

    private val indexes = listOf(
        "", " ", "[]", "{}", "[{\"id\":\"900000001\",\"url\":\"${replay("900000001")}\",\"players\":\"Ada vs Bo\",\"games\":2,\"addedAt\":1760000000000}]", "[{\"id\":\"1\",\"url\":\"u\",\"note\":\"look\",\"later\":2},{\"id\":\"2\",\"url\":\"v\",\"games\":0}]", "[{\"id\":\"1\"}]", "[{\"id\":\"1\",\"url\":\"u\"},3]",
    )

    private fun chapterOf(n: Int, state: Chapter.State = Chapter.State.READ) = Chapter(n, "Chapter $n", "$START/$n", state = state)

    private fun kept(): ParityLane {
        val c = Cases()
        for (t in stored) c.ask("course", { put("text", t) }, opt(CourseCodec.read(t)?.let(CourseCodec::write)))
        c.ask("course", { put("text", JsonNull) }, opt(CourseCodec.read(null)?.let(CourseCodec::write)))
        for (t in snapshots) c.ask("snapshot", { put("text", t) }, opt(PageSnapshots.read(t)?.let(PageSnapshots::write)))
        for (t in indexes) c.ask("index", { put("text", t) }, JsonPrimitive(ReplayLibrary.writeIndex(ReplayLibrary.readIndex(t))))
        for (id in listOf("c1", "Guide X/..\\y", "", "\u00e9t\u00e9 1")) for (n in listOf(1, 12)) c.ask("paths", { put("id", id); put("n", n) }, strs(listOf(
            CoursePaths.dir(id), CoursePaths.course(id), CoursePaths.page(id, n), CoursePaths.notes(id, n), CoursePaths.snapshot(id, n), CoursePaths.pictures(id, n), CoursePaths.frames(id, n),
            CoursePaths.replayRaw(id, n), CoursePaths.replayText(id, n), CoursePaths.replayNotes(id, n), ReplayLibrary.index(), ReplayLibrary.raw(id), ReplayLibrary.text(id),
        )))
        for (s in listOf(START, "$START/", "$START//?x=/y", "https://courses.example/", "https://courses.example", "", "https://a.example/\u00c9t\u00e9 (2026)!", "https://a.example/--", "https://a.example/" + "ab-".repeat(20), "https://a.example/x#y/z", "guide")) {
            for (now in listOf(0L, 1_760_000_000_123L, -5_000L)) c.ask("id", { put("start", s); put("now", now) }, JsonPrimitive(CoursePaths.idFor(s, now)))
        }
        // The replays held out: a fifth, by their id alone.
        val ids = (1..200).map { "${900_000_000 + it}" } + listOf("900000001-900000002", "900000002-900000001")
        c.ask("held", { put("urls", strs(ids.map(::replay))) }, buildJsonArray { ids.forEach { add(JsonPrimitive(ReplayExam.held(replay(it)))) } })
        c.ask("held", { put("urls", strs(listOf("", "x", START, "\u00e9\ud83c\udccf", replay("900000004") + "&game=2", "http://duelingbook.com/replay?id=900000004"))) },
            buildJsonArray { listOf("", "x", START, "\u00e9\ud83c\udccf", replay("900000004") + "&game=2", "http://duelingbook.com/replay?id=900000004").forEach { add(JsonPrimitive(ReplayExam.held(it))) } })
        val out = ids.first { ReplayExam.held(replay(it)) }
        val out2 = ids.last { ReplayExam.held(replay(it)) }
        val free = ids.first { !ReplayExam.held(replay(it)) }
        val one = Course("1", START, replays = listOf(ReplayRef(1, replay(free), 1), ReplayRef(2, "$START/not-a-replay", 1, exam = true)))
        val two = Course("2", START, replays = listOf(ReplayRef(1, replay(free) + "&game=2", 1, exam = true)))
        val three = Course("3", START, replays = listOf(ReplayRef(1, replay(out), 1)))
        for (cs in listOf(emptyList(), listOf(one), listOf(two), listOf(one, two), listOf(three), listOf(one, two, three))) {
            for (u in listOf(replay(out), replay(out) + "&game=3", replay(free), replay(free) + "&match=1", START, "$START/not-a-replay")) for (s in listOf(emptySet(), setOf(out), setOf(free, "x"))) {
                c.ask("heldFor", { put("url", u); put("courses", buildJsonArray { cs.forEach { add(text(it)) } }); put("studied", strs(s)) }, JsonPrimitive(ReplayExam.heldFor(u, cs, s)))
            }
        }
        val base = Course("c", START, chapters = listOf(chapterOf(1), chapterOf(2), chapterOf(2, Chapter.State.PENDING)), replays = listOf(ReplayRef(4, replay(free) + "&game=2", 1, state = Chapter.State.NOTED, exam = true), ReplayRef(2, "https://courses.example/odd", 1)))
        val lists = listOf(emptyList(), listOf(replay(out), replay(out) + "&game=2", replay(free), replay(out2)), listOf("https://courses.example/odd", "https://courses.example/other", "https://courses.example/other"))
        for (x in listOf(base, Course("e", START, chapters = listOf(chapterOf(1))))) for (n in listOf(1, 2, 9)) for (urls in lists) for (s in listOf(emptySet(), setOf(out))) {
            c.ask("found", { put("course", text(x)); put("n", n); put("urls", strs(urls)); put("studied", strs(s)) }, text(x.found(n, urls, s)))
        }
        val states = Chapter.State.entries.flatMapIndexed { i, st -> listOf(ReplayRef(i * 2 + 1, replay(out), 1, state = st), ReplayRef(i * 2 + 2, replay(free), 1, state = st, exam = true), ReplayRef(i + 20, replay(out2), 1, state = st, attempts = 3, exam = i % 2 == 0)) }
        for (drawn in listOf(false, true)) for (s in listOf(emptySet(), setOf(out2))) {
            val x = Course("d", START, replays = states, examDrawn = drawn)
            c.ask("draw", { put("course", text(x)); put("studied", strs(s)) }, text(x.drawExam(s)))
        }
        val busy = Course("b", START, title = " ", chapters = Chapter.State.entries.mapIndexed { i, st -> Chapter(i + 1, "t", "u", state = st, attempts = i) } + Chapter(9, "t", "u", state = Chapter.State.FAILED, attempts = 2),
            replays = states, consolidated = true, distilled = true, distilDepth = 2, consolidateDone = listOf("line"), distilDone = listOf("ch:1-2"), partBegun = "whole", replaysDistilled = true)
        for (x in listOf(busy, busy.copy(title = "Named"), base)) c.ask("counts", { put("course", text(x)) }, buildJsonObject {
            put("done", x.done); put("replaysDone", x.replaysDone); put("studied", ints(x.studied.map { it.n })); put("label", x.label); put("renoted", text(x.renoted()))
            put("gaveUp", buildJsonArray { x.chapters.forEach { add(JsonPrimitive(it.gaveUp)) }; x.replays.forEach { add(JsonPrimitive(it.gaveUp)) } })
            put("chapter", opt(x.chapter(2)?.state?.name)); put("replay", opt(x.replay(4)?.url)); put("nothing", opt(x.chapter(99)?.title))
        })
        // A course whose deck is gone.
        val gone = listOf(Course("a", START, deckId = "gone"), Course("b", "$START/b", deckId = "d1"), Course("n", START), Course("s", START, deckId = " "), Course("o", START, deckId = "d2"))
        c.ask("orphaned", { put("courses", buildJsonArray { gone.forEach { add(text(it)) } }); put("decks", strs(listOf("d1", "d2"))) }, strs(CourseOrphans.orphaned(gone, setOf("d1", "d2")).map { it.id }))
        for (x in gone) for (d in listOf("d1", "d2", "gone", "", " ")) for (b in listOf(false, true)) {
            c.ask("refusal", { put("course", text(x)); put("deck", d); put("decks", strs(listOf("d1", "d2", " "))); put("courses", buildJsonArray { gone.forEach { add(text(it)) } }); put("busy", b) },
                opt(CourseOrphans.refusal(x, d, setOf("d1", "d2", " "), gone, b)))
        }
        c.ask("repoint", { put("course", text(busy)); put("deck", "d9"); put("name", "New"); put("now", 77) }, text(CourseOrphans.repoint(busy, "d9", "New", 77)))
        // A page's pictures.
        val images = listOf(
            PageImage(1, "https://a.example/1.png", w = 120, h = 120), PageImage(2, "https://a.example/2.png", w = 119, h = 500), PageImage(3, "https://a.example/3.png", w = 500, h = 119), PageImage(4, "data:image/png;base64,x", w = 500, h = 500),
            PageImage(5, " ", w = 500, h = 500), PageImage(6, "https://a.example/1.png#b", w = 900, h = 900), PageImage(7, "https://a.example/1.png?b", "alt", "near", 900, 900),
        )
        val many = (1..70).map { PageImage(it, "https://a.example/$it", w = 200, h = 200) }
        for (xs in listOf(emptyList(), images, many)) c.ask("worth", { put("images", small.encodeToString(ListSerializer(PageImage.serializer()), xs)) }, ints(PageSnapshots.worth(xs).map { it.n }))
        for (b in listOf("", "ffd8", "ffd8ff", "ffd8ffe0", "89504e47", "89504e470d0a1a", "89504e470d0a1a0a", "4749463839", "474946383961", "47494538396161", "524946460000000057454250", "5249464600000000574542", "5249000000000000574542502020", "524946460000000057415645", "3c68746d6c3e3c2f68746d6c3e")) {
            c.ask("extension", { put("bytes", b) }, opt(PageSnapshots.extension(ParityJson.unhex(b))))
        }
        for (f in listOf("1.png", "1.PNG", "a.b.gif", "webp", "x.webp", "3.jpg", "3.jpeg", "", "x.")) c.ask("media", { put("file", f) }, JsonPrimitive(PageSnapshots.mediaType(f)))
        for ((n, alt) in listOf(1 to "", 2 to "  ", 3 to " the end board ", 40 to "q".repeat(130))) c.ask("marker", { put("n", n); put("alt", alt) }, JsonPrimitive(PageSnapshots.marker(n, alt)))
        for (t in listOf("", "[Picture 1] and [Picture 2: x] [Picture 1]", "[Picture 1234] [Picture 12a] [picture 3] [Picture 7", "[Picture 05]")) c.ask("marked", { put("text", t) }, ints(PageSnapshots.marked(t)))
        c.ask("constants", {}, strs(listOf(CoursePaths.ROOT, "${CourseDepth.CURRENT}", ReplayLibrary.DIR, "${ReplayExam.EVERY}", "${PageSnapshots.MIN_SIDE}", "${PageSnapshots.MAX_PICTURES}", "${PageSnapshots.MAX_BYTES}")))
        return ParityLane("course-kept", "core/ai/course/Course.kt, PageSnapshot.kt, CourseOrphans.kt, ReplayExam, ReplayLibrary's index: what is kept of a course, every older shape read, and the replays held out", c.all)
    }
}

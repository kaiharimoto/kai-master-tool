package com.kaiharimoto.mastertool.core.operator

/**
 * What the operator may never open (`K.md` §2 law 5), as relative paths under `<data>`: keys and logins, wherever they are
 * kept. Pure: the desk resolves the real path first (no `..`, no symlink out of `<data>`) and asks this of the real,
 * relative path, so a link inside `<data>` to `secrets/` is refused too.
 */
object OperatorFiles {
    /**
     * Top-level folders refused whole: the keys (`secrets/`, where `SecretStore` writes), the command-line apps' working
     * folder (`cli-run/`: a run's MCP token), and the study browser's profile (`browser/`: cookies and logins).
     */
    val REFUSED_FOLDERS = setOf("secrets", "cli-run", "browser")

    /**
     * Under `backups/`: the copies of the whole folder that the Rust app keeps before it takes one over, and what a way back put
     * aside. Every file of theirs stands in its own place too, where the rules below are asked of it.
     */
    private val REFUSED_COPIES = listOf("before-", "replaced")

    /** Under `ai/`: the keys' place before 1.0.99 and the phones' pins (`ai/remote/`). */
    private val REFUSED_AI = listOf("credentials.", ".credentials", "remote/", "run/")

    /** Single files refused wherever they are: a keys file, its half-written temp, the Lounge's members (tokens' hashes). */
    private val REFUSED_NAMES = setOf("credentials.json", ".credentials.tmp", "members.json")

    /**
     * Files the operator reads only through their own door (the second review, L13): Ai's messages, raw, would reach Claude
     * without the envelope and without ending the lock's hold. desk_inbox and desk_wait read them.
     */
    val THROUGH_THE_INBOX = listOf(OperatorInbox.FILE, OperatorInbox.AI_FILE).flatMap { f -> listOf(f, ".$f.tmp") }.map { "${OperatorLog.FOLDER}/$it" }.toSet()

    /** Kinds of file that only ever hold keys. */
    private val REFUSED_EXTENSIONS = setOf("jks", "p12", "pfx", "pem", "key", "keystore")

    /**
     * [typed] made a relative path under `<data>` (`/` between segments, a backslash read as one), or why it is refused:
     * absolute, a drive or a stream, `..` or `.`, a control character.
     */
    fun normalise(typed: String): Result {
        val t = typed.trim().replace('\\', '/')
        if (t.length > 1024) return Result(null, "Too long")
        if (t.any { it.code < 0x20 }) return Result(null, "A control character in the path")
        if (t.startsWith("/") || ':' in t || t.startsWith("~")) return Result(null, "Paths are relative to the data folder: no absolute paths, drives or streams")
        val segments = t.split('/').filter { it.isNotEmpty() }
        if (segments.any { it == ".." || it == "." }) return Result(null, "No .. or . in a path")
        return Result(segments.joinToString("/"), null)
    }

    data class Result(val path: String?, val why: String?)

    /** Why the operator may not open [rel] (already normalised; "" is `<data>` itself), or null. */
    fun refusal(rel: String): String? {
        if (rel.isEmpty()) return null
        val segments = rel.split('/')
        val first = segments.first()
        if (first in REFUSED_FOLDERS) return "$first/ is never opened: keys and logins live there"
        if (first.lowercase() == "backups" && segments.size > 1 && REFUSED_COPIES.any { segments[1].lowercase().startsWith(it) })
            return "$first/${segments[1]} is a copy of the data folder, never opened: read the file in its own place"
        if (first == "ai" && segments.size > 1) {
            val inside = segments.drop(1).joinToString("/")
            if (REFUSED_AI.any { inside.startsWith(it) }) return "ai/$inside is never opened: keys and pins live there"
        }
        // Guide notes now also hold the author's private review ledger. Cover atomic writes
        // and synced conflict copies. OperatorHost applies this to the requested and real paths.
        if (first.equals("ai", ignoreCase = true) && segments.size >= 3 &&
            segments[1].lowercase() in setOf("guides", "guide-recovery") &&
            segments[2].contains(".notes.json", ignoreCase = true))
            return "Guide reviews are private. Use reader_guide review_queue for pending items or outline for reader marks."
        if (rel in THROUGH_THE_INBOX || rel.lowercase() in THROUGH_THE_INBOX) return "$rel is read through desk_inbox: Ai's words come in their envelope there"
        val name = segments.last().lowercase()
        if (name in REFUSED_NAMES || name.startsWith("credentials.")) return "$name is never opened: it holds keys or their hashes"
        if (name.substringAfterLast('.', "") in REFUSED_EXTENSIONS) return "A .${name.substringAfterLast('.')} file holds keys: never opened"
        return null
    }
}

/** A text result cut to a page (`K.md` §3): at most [SIZE] characters, saying what is left and how to go on. */
object OperatorPaging {
    const val SIZE = 15_000
    private const val ROOM = 300

    /** [text] from [offset], at most [SIZE] characters with its footer; [more] names the argument that continues it. */
    fun page(text: String, offset: Int = 0, more: String = "offset"): String {
        val from = offset.coerceIn(0, text.length)
        val room = SIZE - ROOM
        val end = minOf(text.length, from + room)
        val body = text.substring(from, end)
        return if (end >= text.length && from == 0) body
        else if (end >= text.length) "$body\n\n[Characters $from–$end of ${text.length}: the end.]"
        else "$body\n\n[Characters $from–$end of ${text.length}. ${text.length - end} more: call again with $more=$end.]"
    }
}

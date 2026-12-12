package com.kaiharimoto.mastertool.core.settings

import com.kaiharimoto.mastertool.core.search.TextMatching

enum class SettingsFamily(val title: String) {
    APPEARANCE("Appearance & input"),
    BUILDING("Deck building"),
    ASSISTANT("Assistant"),
    DATA("Data & offline"),
    SHARING("Sharing & integrations"),
    SUPPORT("App & support"),
}

enum class SettingsTopic(val family: SettingsFamily, val title: String) {
    DISPLAY(SettingsFamily.APPEARANCE, "Display"),
    CARD_TREATMENT(SettingsFamily.APPEARANCE, "Card treatment"),
    NAVIGATION(SettingsFamily.APPEARANCE, "Navigation"),
    POOL(SettingsFamily.BUILDING, "Pool & search"),
    PICTURES(SettingsFamily.BUILDING, "Deck pictures"),
    CONNECTIONS(SettingsFamily.ASSISTANT, "Connections"),
    PERMISSIONS(SettingsFamily.ASSISTANT, "Permissions"),
    TEACHING(SettingsFamily.ASSISTANT, "Voice & teaching"),
    MEMORY(SettingsFamily.ASSISTANT, "Studies & memory"),
    RUNS(SettingsFamily.ASSISTANT, "Runs & usage"),
    SYNC(SettingsFamily.DATA, "Device sync"),
    BACKUPS(SettingsFamily.DATA, "Backups & restore"),
    OFFLINE(SettingsFamily.DATA, "Offline cards & art"),
    LOUNGE(SettingsFamily.SHARING, "Lounge hosting"),
    OPERATOR(SettingsFamily.SHARING, "Claude at your desk"),
    SITE(SettingsFamily.SHARING, "Published guide"),
    UPDATES(SettingsFamily.SUPPORT, "Updates & setup"),
    DIAGNOSTICS(SettingsFamily.SUPPORT, "Diagnostics & performance"),
    LICENCES(SettingsFamily.SUPPORT, "Licences"),
}

/** A null row opens the topic. An action within a row, such as Restore, points to its owning row. */
data class SettingsMatch(val topic: SettingsTopic, val label: String, val row: String?)

/** Navigation and search for the full Settings page. The host supplies the topics this device can show. */
object SettingsCatalog {
    private class Entry(val match: SettingsMatch, aliases: String) {
        val name = TextMatching.normalize(match.label)
        val names = name.split(' ')
        val terms = (names + TextMatching.tokenize(aliases)).distinct()
        val scopedTerms = terms + TextMatching.tokenize(match.topic.title + " " + match.topic.family.title)

        fun rank(query: String, words: List<String>): Int? {
            if (name == query) return 0
            if (words.all { word -> names.any { it.startsWith(word) } }) return if (match.row == null) 3 else 1
            if (words.all { word -> terms.any { it.startsWith(word) } }) return 2
            // Context can qualify a result ("site token"), but must not match every row in a family.
            if ((match.row == null || words.any { word -> terms.any { it.startsWith(word) } }) &&
                words.all { word -> scopedTerms.any { it.startsWith(word) } }
            ) return 3
            return null
        }
    }

    private val index = buildList {
        SettingsTopic.entries.forEach { topic ->
            val aliases = if (topic == SettingsTopic.LICENCES) {
                "licenses attribution copyright acknowledgements instrument sans inter jetbrains mono ygoprodeck konami"
            } else ""
            add(Entry(SettingsMatch(topic, topic.title, null), aliases))
        }
        fun row(topic: SettingsTopic, label: String, aliases: String = "", anchor: String = label) {
            add(Entry(SettingsMatch(topic, label, anchor), aliases))
        }
        with(SettingsTopic.DISPLAY) {
            row(this, "Look", "light dark material theme colour color paper ink")
            row(this, "Motion", "material animation moving ground")
            row(this, "Screen", "rotate rotation orientation portrait landscape auto")
            row(this, "Contrast", "high contrast accessibility")
            row(this, "Interface scale", "zoom interface size cards panes")
            row(this, "Text size", "font lettering typeface larger smaller text scaling")
        }
        with(SettingsTopic.CARD_TREATMENT) {
            row(this, "Foil", "holographic card finish")
            row(this, "Foil follows the tilt", "motion sensor rotate tablet phone")
            row(this, "Card names", "foil name style printed title")
            row(this, "Limit marks", "banlist limited semi-limited forbidden numbers")
        }
        row(SettingsTopic.NAVIGATION, "Index", "rail sidebar navigation pinned auto-hide")
        row(SettingsTopic.NAVIGATION, "Zen by itself", "idle immersive full screen fullscreen")
        row(SettingsTopic.POOL, "Pool columns", "grid cards across auto")
        row(SettingsTopic.POOL, "Search card text", "effect text keywords names")
        row(SettingsTopic.PICTURES, "Screenshot", "decklist export picture image style")
        with(SettingsTopic.CONNECTIONS) {
            row(this, "Assistant", "ai enable disable turn on off")
            row(this, "Connection", "model provider api key credentials setup wizard claude chatgpt openai gemini openrouter local forget")
            row(this, "Chat settings", "voice dictation tuning length context window model gemini video key fact check")
            row(this, "Thinking", "effort model reasoning level")
            row(this, "Reasoning", "thinking transcript folded open hidden")
            row(this, "Advisor on connection", "advisor model connection review")
        }
        with(SettingsTopic.PERMISSIONS) {
            row(this, "Changes", "edit write modify changes permissions ask allow")
            row(this, "Deleting", "delete permissions removal destructive ask confirm allow off")
            row(this, "Outside the app", "outward internet web network external permissions")
            row(this, "Limit on connection", "connection ceiling read only no web ask first")
        }
        with(SettingsTopic.TEACHING) {
            row(this, "Who answers", "persona chessy ai identity")
            row(this, "Name", "assistant name rename")
            row(this, "Cat mode", "chessy personality")
            row(this, "Takeover", "chessy animation sound")
            row(this, "Petting sounds", "chessy meow purr")
            row(this, "Seminars", "record teach demonstration")
            row(this, "Seminar speech model", "voice microphone dictation transcription local speech model")
            row(this, "Seminar language", "multilingual speech transcription language")
            row(this, "Keep a seminar's sound", "audio recording retention")
        }
        with(SettingsTopic.MEMORY) {
            row(this, "What it knows", "forget everything memory markdown user notes persona voice")
            row(this, "Numbers from Ai's code", "computed evidence code numbers")
            row(this, "The brain's insights", "learning insight memory")
            row(this, "The brain at the table", "duel playbook")
            row(this, "Cooled items at the table", "sleep cooling duel")
            row(this, "Studies as swarms", "course study research crew crews")
            row(this, "Heavy Swarm", "deck learning advisor study")
            row(this, "Study a line", "draft playbook unit gates")
            row(this, "Campaigns", "standing research stop start")
            row(this, "Keep the computer awake", "prevent system sleep campaign")
            row(this, "Start when you log in", "autostart launch at login campaign")
            row(this, "The advisor's journal", "keep undo decisions history")
        }
        with(SettingsTopic.RUNS) {
            row(this, "Test scores", "evaluations graded questions fact checker")
            row(this, "Usage", "cost bill pricing charges credits tokens spending")
            row(this, "Agents' models", "workers scouts advisors agent routing")
            row(this, "Sleep", "time budget spending merges distils")
            row(this, "Schedules", "recurring pause resume jobs")
            row(this, "Remote", "pair paired phones device unpair close door")
            row(this, "Ai World follows", "auto follow world page")
            row(this, "Typing", "world editor typing speed")
            row(this, "Python in Ai World", "run python scripts permission interpreter")
            row(this, "Python to run", "python executable interpreter path python3")
            row(this, "The harness lab", "experiments trial results pairs")
            row(this, "Allow trials", "permit harness lab trials")
            row(this, "Its budget", "lab trials tokens spending limit")
        }
        with(SettingsTopic.SYNC) {
            row(this, "Sync", "cloud service account google drive sign in folder webdav")
            row(this, "Folder", "shared folder icloud dropbox onedrive syncthing")
            row(this, "WebDAV", "nextcloud owncloud pcloud koofr synology server credentials")
            row(this, "This device", "device name identify")
            row(this, "Status", "sync now automatic by itself conflicts copies last sync")
        }
        with(SettingsTopic.BACKUPS) {
            row(this, "Backups", "automatic retention weekly local snapshots")
            row(this, "Back up now", "create backup snapshot", "Backups")
            row(this, "Export", "save portable backup file", "Backups")
            row(this, "Restore", "recover rollback import backup from file", "Backups")
        }
        with(SettingsTopic.OFFLINE) {
            row(this, "Card pool", "card database update refresh download")
            row(this, "High-resolution art", "offline art images full size pictures hd download preload")
            row(this, "Ready for offline", "readiness data artwork status")
        }
        with(SettingsTopic.LOUNGE) {
            row(this, "The Lounge", "host friends lobby server open close")
            row(this, "Passcode", "password guests")
            row(this, "Address", "public url")
            row(this, "Can friends reach it?", "test address connectivity")
            row(this, "Install cloudflared", "cloudflare tunnel installation")
            row(this, "Cloudflare tunnel", "tunnel token restart")
            row(this, "Local network", "lan hosting local wifi")
            row(this, "Ai at the tables", "guest ai token budget")
            row(this, "Port and name", "port nickname host")
        }
        with(SettingsTopic.OPERATOR) {
            row(this, "Let Claude work in this app", "operator connector mcp enable")
            row(this, "Keep Neue running", "operator background")
            row(this, "On this computer", "local connector")
            row(this, "Token", "operator credentials regenerate")
            row(this, "Claude Code", "cli mcp command")
            row(this, "Through your door", "remote connector tunnel")
            row(this, "Hostname", "domain address")
            row(this, "Only Claude's servers", "network access")
            row(this, "Can Claude reach it?", "test address connector")
            row(this, "On claude.ai", "configure connector")
            row(this, "What Claude did", "audit log recent activity")
        }
        with(SettingsTopic.SITE) {
            row(this, "Your site", "publish website guide")
            row(this, "Repository", "github pages branch target")
            row(this, "Token", "publishing credential secret key site website")
            row(this, "The guide that is up", "update open take down unpublish live published guide")
        }
        row(SettingsTopic.UPDATES, "Version", "check updates release install download")
        row(SettingsTopic.UPDATES, "Setup", "repeat wizard onboarding revisit")
        row(SettingsTopic.UPDATES, "Report an issue", "bug feedback github")
        with(SettingsTopic.DIAGNOSTICS) {
            row(this, "Diagnostics", "export logs trace crash diagnostic file")
            row(this, "Drawing", "graphics renderer backend gpu")
            row(this, "Phone preview", "android mobile layout touch window")
            row(this, "Memory at rest", "ram performance idle")
            row(this, "Data folder", "storage files path directory")
        }
    }

    fun search(query: String, available: Set<SettingsTopic>): List<SettingsMatch> {
        val text = TextMatching.normalize(query)
        if (text.isEmpty()) return emptyList()
        val words = text.split(' ')
        return index.asSequence()
            .filter { it.match.topic in available }
            .mapNotNull { entry -> entry.rank(text, words)?.let { it to entry.match } }
            .sortedBy { it.first }
            .map { it.second }
            .toList()
    }

    /** Dynamic row headings contain the person's current connection or assistant name. */
    fun matchesRow(indexed: String, displayed: String): Boolean = when (indexed) {
        "Limit on connection" -> displayed.startsWith("Limit on ")
        "Advisor on connection" -> displayed.startsWith("Advisor on ")
        "Numbers from Ai's code" -> displayed.startsWith("Numbers from ") && displayed.endsWith("'s code")
        else -> indexed == displayed
    }
}

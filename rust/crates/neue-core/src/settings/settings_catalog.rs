//! `core/settings/SettingsCatalog.kt`: the topics Settings is divided into, and the search that finds a setting by its name or
//! by what a person wants done.
//!
//! Parity lane: `settings-catalogue`.

use std::sync::LazyLock;

use crate::kotlin;
use crate::search::text_matching;

/// A family of topics (`SettingsFamily`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsFamily {
    /// Appearance & input.
    Appearance,
    /// Deck building.
    Building,
    /// Assistant.
    Assistant,
    /// Data & offline.
    Data,
    /// Sharing & integrations.
    Sharing,
    /// App & support.
    Support,
}

impl SettingsFamily {
    /// Every family, in order.
    pub const ENTRIES: [SettingsFamily; 6] =
        [Self::Appearance, Self::Building, Self::Assistant, Self::Data, Self::Sharing, Self::Support];

    /// The family's title.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance & input",
            Self::Building => "Deck building",
            Self::Assistant => "Assistant",
            Self::Data => "Data & offline",
            Self::Sharing => "Sharing & integrations",
            Self::Support => "App & support",
        }
    }

    /// Its place among the families, from 0 (`ordinal`).
    #[must_use]
    pub fn ordinal(self) -> usize {
        Self::ENTRIES.iter().position(|family| *family == self).unwrap_or(0)
    }
}

/// A topic: one page of settings (`SettingsTopic`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTopic {
    /// Display.
    Display,
    /// Card treatment.
    CardTreatment,
    /// Navigation.
    Navigation,
    /// Pool & search.
    Pool,
    /// Deck pictures.
    Pictures,
    /// Connections.
    Connections,
    /// Permissions.
    Permissions,
    /// Voice & teaching.
    Teaching,
    /// Studies & memory.
    Memory,
    /// Runs & usage.
    Runs,
    /// Device sync.
    Sync,
    /// Backups & restore.
    Backups,
    /// Offline cards & art.
    Offline,
    /// Lounge hosting.
    Lounge,
    /// Claude at your desk.
    Operator,
    /// Published guide.
    Site,
    /// Updates & setup.
    Updates,
    /// Diagnostics & performance.
    Diagnostics,
    /// Licences.
    Licences,
}

impl SettingsTopic {
    /// Every topic, in order.
    pub const ENTRIES: [SettingsTopic; 19] = [
        Self::Display,
        Self::CardTreatment,
        Self::Navigation,
        Self::Pool,
        Self::Pictures,
        Self::Connections,
        Self::Permissions,
        Self::Teaching,
        Self::Memory,
        Self::Runs,
        Self::Sync,
        Self::Backups,
        Self::Offline,
        Self::Lounge,
        Self::Operator,
        Self::Site,
        Self::Updates,
        Self::Diagnostics,
        Self::Licences,
    ];

    /// The topic's family.
    #[must_use]
    pub fn family(self) -> SettingsFamily {
        self.row().1
    }

    /// The topic's title.
    #[must_use]
    pub fn title(self) -> &'static str {
        self.row().2
    }

    /// The topic's name in Kotlin, by which it is kept (`name`).
    #[must_use]
    pub fn name(self) -> &'static str {
        self.row().0
    }

    fn row(self) -> (&'static str, SettingsFamily, &'static str) {
        match self {
            Self::Display => ("DISPLAY", SettingsFamily::Appearance, "Display"),
            Self::CardTreatment => ("CARD_TREATMENT", SettingsFamily::Appearance, "Card treatment"),
            Self::Navigation => ("NAVIGATION", SettingsFamily::Appearance, "Navigation"),
            Self::Pool => ("POOL", SettingsFamily::Building, "Pool & search"),
            Self::Pictures => ("PICTURES", SettingsFamily::Building, "Deck pictures"),
            Self::Connections => ("CONNECTIONS", SettingsFamily::Assistant, "Connections"),
            Self::Permissions => ("PERMISSIONS", SettingsFamily::Assistant, "Permissions"),
            Self::Teaching => ("TEACHING", SettingsFamily::Assistant, "Voice & teaching"),
            Self::Memory => ("MEMORY", SettingsFamily::Assistant, "Studies & memory"),
            Self::Runs => ("RUNS", SettingsFamily::Assistant, "Runs & usage"),
            Self::Sync => ("SYNC", SettingsFamily::Data, "Device sync"),
            Self::Backups => ("BACKUPS", SettingsFamily::Data, "Backups & restore"),
            Self::Offline => ("OFFLINE", SettingsFamily::Data, "Offline cards & art"),
            Self::Lounge => ("LOUNGE", SettingsFamily::Sharing, "Lounge hosting"),
            Self::Operator => ("OPERATOR", SettingsFamily::Sharing, "Claude at your desk"),
            Self::Site => ("SITE", SettingsFamily::Sharing, "Published guide"),
            Self::Updates => ("UPDATES", SettingsFamily::Support, "Updates & setup"),
            Self::Diagnostics => ("DIAGNOSTICS", SettingsFamily::Support, "Diagnostics & performance"),
            Self::Licences => ("LICENCES", SettingsFamily::Support, "Licences"),
        }
    }
}

/// A setting a search found (`SettingsMatch`): no row opens the topic, and an action within a row, such as Restore, points
/// to the row it belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsMatch {
    /// The topic it is under.
    pub topic: SettingsTopic,
    /// What it is called.
    pub label: &'static str,
    /// The row to stand on, or none for the topic itself.
    pub row: Option<&'static str>,
}

/// What a match is found by.
struct Entry {
    found: SettingsMatch,
    name: String,
    names: Vec<String>,
    terms: Vec<String>,
    scoped: Vec<String>,
}

impl Entry {
    fn new(found: SettingsMatch, aliases: &str) -> Self {
        let name = text_matching::normalize(found.label);
        let names: Vec<String> = kotlin::split(&name, ' ').map(str::to_string).collect();
        // Kotlin keeps each word once; here a word twice is asked twice and answers the same.
        let terms: Vec<String> = names.iter().cloned().chain(text_matching::tokenize(aliases)).collect();
        let context = format!("{} {}", found.topic.title(), found.topic.family().title());
        let scoped = terms.iter().cloned().chain(text_matching::tokenize(&context)).collect();
        Self { found, name, names, terms, scoped }
    }

    /// How near the search is, 0 the nearest; none when it is not this one.
    fn rank(&self, query: &str, words: &[&str]) -> Option<i32> {
        let begins = |among: &[String], word: &str| among.iter().any(|name| name.starts_with(word));
        let every = |among: &[String]| words.iter().all(|word| begins(among, word));
        let topic = self.found.row.is_none();
        if self.name == query {
            Some(0)
        } else if every(&self.names) {
            Some(if topic { 3 } else { 1 })
        } else if every(&self.terms) {
            Some(2)
        } else {
            // A topic's name can qualify a setting ("site token"), and must not find every row of a family by itself.
            let own = topic || words.iter().any(|word| begins(&self.terms, word));
            (own && every(&self.scoped)).then_some(3)
        }
    }
}

/// Other names the licences answer to.
const LICENCES: &str =
    "licenses attribution copyright acknowledgements instrument sans inter jetbrains mono ygoprodeck konami";

/// The rows: their topic, their label, what else finds them, and the row they stand on when it is another's.
const ROWS: &[(SettingsTopic, &str, &str, Option<&str>)] = &[
    (SettingsTopic::Display, "Look", "light dark material theme colour color paper ink", None),
    (SettingsTopic::Display, "Motion", "material animation moving ground", None),
    (SettingsTopic::Display, "Screen", "rotate rotation orientation portrait landscape auto", None),
    (SettingsTopic::Display, "Contrast", "high contrast accessibility", None),
    (SettingsTopic::Display, "Interface scale", "zoom interface size cards panes", None),
    (SettingsTopic::Display, "Text size", "font lettering typeface larger smaller text scaling", None),
    (SettingsTopic::CardTreatment, "Foil", "holographic card finish", None),
    (SettingsTopic::CardTreatment, "Foil follows the tilt", "motion sensor rotate tablet phone", None),
    (SettingsTopic::CardTreatment, "Card names", "foil name style printed title", None),
    (SettingsTopic::CardTreatment, "Limit marks", "banlist limited semi-limited forbidden numbers", None),
    (SettingsTopic::Navigation, "Index", "rail sidebar navigation pinned auto-hide", None),
    (SettingsTopic::Navigation, "Zen by itself", "idle immersive full screen fullscreen", None),
    (SettingsTopic::Pool, "Pool columns", "grid cards across auto", None),
    (SettingsTopic::Pool, "Search card text", "effect text keywords names", None),
    (SettingsTopic::Pictures, "Screenshot", "decklist export picture image style", None),
    (SettingsTopic::Connections, "Assistant", "ai enable disable turn on off", None),
    (
        SettingsTopic::Connections,
        "Connection",
        "model provider api key credentials setup wizard claude chatgpt openai gemini openrouter local forget",
        None,
    ),
    (
        SettingsTopic::Connections,
        "Chat settings",
        "voice dictation tuning length context window model gemini video key fact check",
        None,
    ),
    (SettingsTopic::Connections, "Thinking", "effort model reasoning level", None),
    (SettingsTopic::Connections, "Reasoning", "thinking transcript folded open hidden", None),
    (SettingsTopic::Connections, "Advisor on connection", "advisor model connection review", None),
    (SettingsTopic::Permissions, "Changes", "edit write modify changes permissions ask allow", None),
    (SettingsTopic::Permissions, "Deleting", "delete permissions removal destructive ask confirm allow off", None),
    (SettingsTopic::Permissions, "Outside the app", "outward internet web network external permissions", None),
    (SettingsTopic::Permissions, "Limit on connection", "connection ceiling read only no web ask first", None),
    (SettingsTopic::Teaching, "Who answers", "persona chessy ai identity", None),
    (SettingsTopic::Teaching, "Name", "assistant name rename", None),
    (SettingsTopic::Teaching, "Cat mode", "chessy personality", None),
    (SettingsTopic::Teaching, "Takeover", "chessy animation sound", None),
    (SettingsTopic::Teaching, "Petting sounds", "chessy meow purr", None),
    (SettingsTopic::Teaching, "Seminars", "record teach demonstration", None),
    (
        SettingsTopic::Teaching,
        "Seminar speech model",
        "voice microphone dictation transcription local speech model",
        None,
    ),
    (SettingsTopic::Teaching, "Seminar language", "multilingual speech transcription language", None),
    (SettingsTopic::Teaching, "Keep a seminar's sound", "audio recording retention", None),
    (SettingsTopic::Memory, "What it knows", "forget everything memory markdown user notes persona voice", None),
    (SettingsTopic::Memory, "Numbers from Ai's code", "computed evidence code numbers", None),
    (SettingsTopic::Memory, "The brain's insights", "learning insight memory", None),
    (SettingsTopic::Memory, "The brain at the table", "duel playbook", None),
    (SettingsTopic::Memory, "Cooled items at the table", "sleep cooling duel", None),
    (SettingsTopic::Memory, "Studies as swarms", "course study research crew crews", None),
    (SettingsTopic::Memory, "Heavy Swarm", "deck learning advisor study", None),
    (SettingsTopic::Memory, "Study a line", "draft playbook unit gates", None),
    (SettingsTopic::Memory, "Campaigns", "standing research stop start", None),
    (SettingsTopic::Memory, "Keep the computer awake", "prevent system sleep campaign", None),
    (SettingsTopic::Memory, "Start when you log in", "autostart launch at login campaign", None),
    (SettingsTopic::Memory, "The advisor's journal", "keep undo decisions history", None),
    (SettingsTopic::Runs, "Test scores", "evaluations graded questions fact checker", None),
    (SettingsTopic::Runs, "Usage", "cost bill pricing charges credits tokens spending", None),
    (SettingsTopic::Runs, "Agents' models", "workers scouts advisors agent routing", None),
    (SettingsTopic::Runs, "Sleep", "time budget spending merges distils", None),
    (SettingsTopic::Runs, "Schedules", "recurring pause resume jobs", None),
    (SettingsTopic::Runs, "Remote", "pair paired phones device unpair close door", None),
    (SettingsTopic::Runs, "Ai World follows", "auto follow world page", None),
    (SettingsTopic::Runs, "Typing", "world editor typing speed", None),
    (SettingsTopic::Runs, "Python in Ai World", "run python scripts permission interpreter", None),
    (SettingsTopic::Runs, "Python to run", "python executable interpreter path python3", None),
    (SettingsTopic::Runs, "The harness lab", "experiments trial results pairs", None),
    (SettingsTopic::Runs, "Allow trials", "permit harness lab trials", None),
    (SettingsTopic::Runs, "Its budget", "lab trials tokens spending limit", None),
    (SettingsTopic::Runs, "What is weak", "losses mistakes weakest improve", None),
    (SettingsTopic::Runs, "Its list", "weak losses", None),
    (SettingsTopic::Sync, "Sync", "cloud service account google drive sign in folder webdav", None),
    (SettingsTopic::Sync, "Folder", "shared folder icloud dropbox onedrive syncthing", None),
    (SettingsTopic::Sync, "WebDAV", "nextcloud owncloud pcloud koofr synology server credentials", None),
    (SettingsTopic::Sync, "This device", "device name identify", None),
    (SettingsTopic::Sync, "Status", "sync now automatic by itself conflicts copies last sync", None),
    (SettingsTopic::Backups, "Backups", "automatic retention weekly local snapshots", None),
    (SettingsTopic::Backups, "Back up now", "create backup snapshot", Some("Backups")),
    (
        SettingsTopic::Backups,
        "Export",
        "save portable backup file new phone computer tablet move transfer another device copy everything switch",
        Some("Backups"),
    ),
    (
        SettingsTopic::Backups,
        "Restore",
        "recover rollback import backup from file new phone computer tablet move transfer another device switch",
        Some("Backups"),
    ),
    (SettingsTopic::Offline, "Card pool", "card database update refresh download", None),
    (SettingsTopic::Offline, "High-resolution art", "offline art images full size pictures hd download preload", None),
    (SettingsTopic::Offline, "Ready for offline", "readiness data artwork status", None),
    (SettingsTopic::Lounge, "The Lounge", "host friends lobby server open close", None),
    (SettingsTopic::Lounge, "Passcode", "password guests", None),
    (SettingsTopic::Lounge, "Address", "public url", None),
    (SettingsTopic::Lounge, "Can friends reach it?", "test address connectivity", None),
    (SettingsTopic::Lounge, "Install cloudflared", "cloudflare tunnel installation", None),
    (SettingsTopic::Lounge, "Cloudflare tunnel", "tunnel token restart", None),
    (SettingsTopic::Lounge, "Local network", "lan hosting local wifi", None),
    (SettingsTopic::Lounge, "Ai at the tables", "guest ai token budget", None),
    (SettingsTopic::Lounge, "Port and name", "port nickname host", None),
    (SettingsTopic::Operator, "Let Claude work in this app", "operator connector mcp enable", None),
    (SettingsTopic::Operator, "Keep Neue running", "operator background", None),
    (SettingsTopic::Operator, "On this computer", "local connector", None),
    (SettingsTopic::Operator, "Token", "operator credentials regenerate", None),
    (SettingsTopic::Operator, "Claude Code", "cli mcp command", None),
    (SettingsTopic::Operator, "Through your door", "remote connector tunnel", None),
    (SettingsTopic::Operator, "Hostname", "domain address", None),
    (SettingsTopic::Operator, "Only Claude's servers", "network access", None),
    (SettingsTopic::Operator, "Can Claude reach it?", "test address connector", None),
    (SettingsTopic::Operator, "On claude.ai", "configure connector", None),
    (SettingsTopic::Operator, "What Claude did", "audit log recent activity", None),
    (SettingsTopic::Site, "Your site", "publish website guide", None),
    (SettingsTopic::Site, "Repository", "github pages branch target", None),
    (SettingsTopic::Site, "Token", "publishing credential secret key site website", None),
    (SettingsTopic::Site, "The guide that is up", "update open take down unpublish live published guide", None),
    (
        SettingsTopic::Updates,
        "What Neue asks for by itself",
        "network internet privacy requests ygoprodeck yugipedia github",
        None,
    ),
    (SettingsTopic::Updates, "Version", "check updates release install download", None),
    (SettingsTopic::Updates, "Setup", "repeat wizard onboarding revisit", None),
    (SettingsTopic::Updates, "Report an issue", "bug feedback github", None),
    (SettingsTopic::Diagnostics, "Diagnostics", "export logs trace crash diagnostic file", None),
    (SettingsTopic::Diagnostics, "Drawing", "graphics renderer backend gpu", None),
    (SettingsTopic::Diagnostics, "Phone preview", "android mobile layout touch window", None),
    (SettingsTopic::Diagnostics, "Memory at rest", "ram performance idle", None),
    (SettingsTopic::Diagnostics, "Data folder", "storage files path directory", None),
];

static INDEX: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    let topics = SettingsTopic::ENTRIES.into_iter().map(|topic| {
        let aliases = if topic == SettingsTopic::Licences { LICENCES } else { "" };
        Entry::new(SettingsMatch { topic, label: topic.title(), row: None }, aliases)
    });
    let rows = ROWS.iter().map(|&(topic, label, aliases, anchor)| {
        Entry::new(SettingsMatch { topic, label, row: Some(anchor.unwrap_or(label)) }, aliases)
    });
    topics.chain(rows).collect()
});

/// The names of a topic's rows, in the page's order: what stands under a topic whose part is not in this version yet. A name
/// that finds a part of another row (Export, of Backups) is none of its own.
pub fn rows(topic: SettingsTopic) -> impl Iterator<Item = &'static str> {
    ROWS.iter().filter(move |(of, _, _, anchor)| *of == topic && anchor.is_none()).map(|(_, label, _, _)| *label)
}

/// `SettingsCatalog.search`: the settings a search finds among the topics `available`, the nearest first and otherwise in
/// the page's order.
pub fn search(query: &str, available: impl Fn(SettingsTopic) -> bool) -> Vec<SettingsMatch> {
    let text = text_matching::normalize(query);
    if text.is_empty() {
        return Vec::new();
    }
    let words: Vec<&str> = kotlin::split(&text, ' ').collect();
    let ranked = INDEX.iter().filter(|entry| available(entry.found.topic));
    let mut found: Vec<(i32, SettingsMatch)> =
        ranked.filter_map(|entry| Some((entry.rank(&text, &words)?, entry.found))).collect();
    found.sort_by_key(|(rank, _)| *rank);
    found.into_iter().map(|(_, found)| found).collect()
}

/// `SettingsCatalog.matchesRow`: whether the row shown as `displayed` is the one the index calls `indexed`; some rows say the
/// person's own connection or assistant.
#[must_use]
pub fn matches_row(indexed: &str, displayed: &str) -> bool {
    match indexed {
        "Limit on connection" => displayed.starts_with("Limit on "),
        "Advisor on connection" => displayed.starts_with("Advisor on "),
        "Numbers from Ai's code" => displayed.starts_with("Numbers from ") && displayed.ends_with("'s code"),
        _ => indexed == displayed,
    }
}

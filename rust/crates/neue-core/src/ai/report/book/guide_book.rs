//! `core/ai/report/book/GuideBook.kt`: a deck's guide written for people, as a book of chapters, sections and typed
//! blocks, kept at `guides/<deck>.book.json`.
//!
//! The file is a person's data. A block of a kind this build does not know, or one written wrong, is kept as the JSON it
//! was ([`Block::Unknown`]) and written back unchanged; a file that does not read is never written over
//! ([`read_for_write`]). An unknown key elsewhere in the book is skipped, as Kotlin skips it.
//!
//! Parity lane: `guide-book`.

use std::sync::LazyLock;

use super::guide_home::GuideHome;
use super::key_tagline::KeyTagline;
use crate::ai::memory::ai_memory;
use crate::ai::report::reader_guide::{self, Edge, Line as GuideLine, Role, RoleCard, Side as GuideSide};
use crate::ai::take;
use crate::json::{self, Element, Object};
use crate::kotlin::{self, regex::Regex};
use crate::kotlinx::{self, Config, Failure, Map, Typed};
use crate::kotlinx_class;

/// `GuideBook.json`: how a book, and any part of one, is read and written.
pub const JSON: Config =
    Config { ignore_unknown_keys: true, is_lenient: true, explicit_nulls: false, ..Config::DEFAULT };

/// `GuideBook.pretty`: how the file is written.
const PRETTY: Config = Config { pretty_print: true, ..JSON };

/// `GuideBook.VIEWS`: the ids of the chapters the app writes whole from a campaign's state, never exported. The ids themselves
/// and never the `swarm-` they begin with: the person's own "Swarm of Herons" begins so too (B419). A new
/// view's id stands here in a build before any build writes it, or an older one would export it.
pub(crate) const VIEWS: &[&str] = &["swarm-regional", "swarm-progress"];

/// `guideNameKey(name)`: how guide names are compared, their spelling left alone.
#[must_use]
pub fn guide_name_key(name: &str) -> String {
    kotlin::lowercase(kotlin::trim(name)).replace(['\u{2019}', '\u{2018}'], "'")
}

kotlinx_class! {
    /// `GuideBook`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct GuideBook {
        /// Its title.
        "title" => pub title: String,
        /// Who played it and where.
        "subtitle" => pub subtitle: String = String::new(),
        /// The one sentence to remember.
        "bigIdea" => pub big_idea: String = String::new(),
        /// The deck by job, every card with its copies.
        "roles" => pub roles: Vec<Role> = Vec::new(),
        /// Its chapters.
        "chapters" => pub chapters: Vec<Chapter> = Vec::new(),
        /// Where it comes from.
        "sources" => pub sources: Vec<String> = Vec::new(),
        /// When it was last written.
        "updatedAt" => pub updated_at: i64 = 0,
        /// Which version of Ai's notes it was last written from.
        "notesHash" => pub notes_hash: String = String::new(),
        /// The deck its front was set on.
        "deckPrint" => pub deck_print: String = String::new(),
        /// The line on its cover.
        "keyTagline" => pub key_tagline: KeyTagline = KeyTagline::default(),
        /// Its home's design.
        "home" => pub home: GuideHome = GuideHome::default(),
        /// Short forms mapped to printed names or to keys of [`Self::archetypes`].
        "cardAliases" => pub card_aliases: Map<String, String> = Map::default(),
        /// Archetypes with a short description of each.
        "archetypes" => pub archetypes: Map<String, String> = Map::default(),
        /// Private editorial preferences, never in a reader's export.
        "writingStyle" => pub writing_style: String = String::new(),
        /// The reader's paper for this guide alone.
        "readerTheme" => pub reader_theme: String = String::new(),
        /// Public plain text by the author.
        "methodology" => pub methodology: String = String::new(),
    }
}

kotlinx_class! {
    /// `GuideBook.Chapter`: planned while it has no sections.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Chapter {
        /// Its id.
        "id" => pub id: String = String::new(),
        /// Its title.
        "title" => pub title: String,
        /// What it holds.
        "summary" => pub summary: String = String::new(),
        /// Its sections.
        "sections" => pub sections: Vec<Section> = Vec::new(),
        /// The deck it was written on, stamped by the app.
        "deckPrint" => pub deck_print: String = String::new(),
        /// Ai's notes it was written from, stamped by the app.
        "notesHash" => pub notes_hash: String = String::new(),
        /// The reading path's label, shared by chapters in a row.
        "part" => pub part: String = String::new(),
    }
}

impl Chapter {
    /// `Chapter(title = title)`.
    #[must_use]
    pub fn new(id: &str, title: &str) -> Self {
        Self {
            id: id.to_string(),
            title: title.to_string(),
            summary: String::new(),
            sections: Vec::new(),
            deck_print: String::new(),
            notes_hash: String::new(),
            part: String::new(),
        }
    }

    /// `written`.
    #[must_use]
    pub fn written(&self) -> bool {
        !self.sections.is_empty()
    }

    /// Its blocks, section after section.
    pub fn blocks(&self) -> impl Iterator<Item = &Block> {
        self.sections.iter().flat_map(|s| s.blocks.0.iter())
    }

    /// `chapter.title.equals(title, ignoreCase = true)`.
    pub(crate) fn titled(&self, title: &str) -> bool {
        kotlin::equals_ignore_case(&self.title, title)
    }
}

kotlinx_class! {
    /// `GuideBook.Section`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Section {
        /// Its id.
        "id" => pub id: String = String::new(),
        /// Its title.
        "title" => pub title: String,
        /// Its blocks, read one at a time.
        "blocks" => pub blocks: Blocks = Blocks::default(),
    }
}

/// A section's blocks, as `BlockList` reads and writes them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Blocks(pub Vec<Block>);

impl Typed for Blocks {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        // Anything but a list is no blocks, and an item that is no object is passed over.
        let Element::Array(items) = kotlinx::as_tree(element)? else { return Ok(Self::default()) };
        let one = |e: &Element| {
            let o = e.as_object()?;
            if content_or_null(o.get("type")) == Some("unknown") {
                return Some(Block::Unknown(o.clone()));
            }
            Some(kotlinx::from_tree(e, config).unwrap_or_else(|_| Block::Unknown(o.clone())))
        };
        Ok(Self(items.iter().filter_map(one).collect()))
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        let one = |b: &Block| match b {
            Block::Unknown(o) => settled(o),
            known => known.write(config),
        };
        self.0.iter().map(one).collect::<Result<Vec<_>, _>>().map(Element::Array)
    }

    fn same(&self, other: &Self) -> bool {
        self.0.same(&other.0)
    }

    fn samples<M: kotlinx::samples::Maker>(maker: &mut M) -> Vec<Element> {
        Vec::<Block>::samples(maker)
    }
}

/// `(value as? JsonPrimitive)?.contentOrNull`.
pub(crate) fn content_or_null(value: Option<&Element>) -> Option<&str> {
    match value {
        Some(Element::Primitive { content, .. }) => Some(content),
        _ => None,
    }
}

/// A `JsonObject` as kotlinx writes it into a tree: each number read again, as writing its text does (`1.50` is `1.5`).
fn settled(object: &Object) -> Result<Element, Failure> {
    let text = json::write(&Element::Object(object.clone())).map_err(|e| Failure::new(e.to_string()))?;
    json::parse_strict(&text).map_err(|e| Failure::new(e.to_string()))
}

/// `GuideBook.json.encodeToJsonElement(serializer, value)`.
pub(crate) fn tree<T: Typed>(value: &T) -> Result<Element, Failure> {
    value.write(&JSON)
}

/// `GuideBook.json.encodeToString(serializer, value)`.
pub(crate) fn text_of<T: Typed>(value: &T) -> Result<String, Failure> {
    kotlinx::encode(value, &JSON)
}

/// `GuideBook.json.decodeFromJsonElement(serializer, element)`.
pub(crate) fn from_tree<T: Typed>(element: &Element) -> Result<T, Failure> {
    kotlinx::from_tree(element, &JSON)
}

/// Ids given out once each.
struct Ids(Vec<String>);

impl Ids {
    fn unique(&mut self, base: &str) -> String {
        let mut id = if kotlin::is_blank(base) { "x".to_string() } else { base.to_string() };
        let mut n = 2;
        while self.0.contains(&id) {
            id = format!("{base}-{n}");
            n += 1;
        }
        self.0.push(id.clone());
        id
    }

    fn given(&mut self, id: &str) {
        if !self.0.iter().any(|i| i == id) {
            self.0.push(id.to_string());
        }
    }
}

fn or_else(text: &str, otherwise: impl FnOnce() -> String) -> String {
    if kotlin::is_blank(text) { otherwise() } else { text.to_string() }
}

impl GuideBook {
    /// `GuideBook(title)`, everything else at its default.
    #[must_use]
    pub fn new(title: &str) -> Self {
        Self {
            title: title.to_string(),
            subtitle: String::new(),
            big_idea: String::new(),
            roles: Vec::new(),
            chapters: Vec::new(),
            sources: Vec::new(),
            updated_at: 0,
            notes_hash: String::new(),
            deck_print: String::new(),
            key_tagline: KeyTagline::default(),
            home: GuideHome::default(),
            card_aliases: Map::default(),
            archetypes: Map::default(),
            writing_style: String::new(),
            reader_theme: String::new(),
            methodology: String::new(),
        }
    }

    /// `isEmpty`: nothing written and no big idea.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self.chapters.iter().any(Chapter::written) && kotlin::is_blank(&self.big_idea)
    }

    /// Its blocks, chapter after chapter.
    pub fn blocks(&self) -> impl Iterator<Item = &Block> {
        self.chapters.iter().flat_map(Chapter::blocks)
    }

    /// `cards()`: every card the book names, first mention first.
    #[must_use]
    pub fn cards(&self) -> Vec<String> {
        let mut out: Vec<String> = self.roles.iter().flat_map(|r| r.cards.iter().map(|c| c.card.clone())).collect();
        out.extend(self.blocks().flat_map(Block::cards));
        let families: Vec<String> = self.archetypes.0.iter().map(|(k, _)| guide_name_key(k)).collect();
        out.extend(
            self.card_aliases.0.iter().map(|(_, v)| v.clone()).filter(|v| !families.contains(&guide_name_key(v))),
        );
        reader_guide::named_once(out)
    }

    /// `withIds()`: ids where they are missing: a chapter's from its title, a section's and a block's from their place.
    #[must_use]
    pub fn with_ids(&self) -> Self {
        let mut ids = Ids(Vec::new());
        let mut next = self.clone();
        for c in &mut next.chapters {
            // A title never gives a chapter one of the views' ids: it would be taken for that, and written over.
            let from_title = || {
                let id = slug(&c.title);
                if VIEWS.contains(&id.as_str()) { format!("{id}-2") } else { id }
            };
            let cid = ids.unique(&or_else(&c.id, from_title));
            for (si, s) in c.sections.iter_mut().enumerate() {
                let from_place = || format!("{cid}/{}", or_else(&slug(&s.title), || format!("s{}", si + 1)));
                let sid = ids.unique(&or_else(&s.id, from_place));
                for (bi, b) in s.blocks.0.iter_mut().enumerate() {
                    if kotlin::is_blank(&b.id()) {
                        *b = b.with_id(&ids.unique(&format!("{sid}/{}", bi + 1)));
                    } else {
                        ids.given(&b.id());
                    }
                }
                s.id = sid;
            }
            c.id = cid;
        }
        next
    }
}

/// `GuideBook.path(deckId)`: where a deck's book is kept, beside Ai's notes on it.
#[must_use]
pub fn path(deck_id: &str) -> String {
    format!("guides/{}.book.json", ai_memory::safe_id(deck_id))
}

/// `GuideBook.read(text)`: the book, or none for nothing, blank or a file that does not read.
#[must_use]
pub fn read(text: Option<&str>) -> Option<GuideBook> {
    text.filter(|t| !kotlin::is_blank(t)).and_then(|t| kotlinx::decode(t, &JSON).ok())
}

/// `GuideBook.readForWrite(text, fresh)`: the book in the file, a new one for an empty or missing file, or why one that is
/// there and does not read is not to be written over.
///
/// # Errors
///
/// The file is there and does not read.
pub fn read_for_write(text: Option<&str>, fresh: impl FnOnce() -> GuideBook) -> Result<GuideBook, String> {
    match text {
        Some(t) if !kotlin::is_blank(t) => read(text).ok_or_else(|| {
            "The guide's file is there but this version cannot read it, so nothing was written over it. Update the app, or move the file aside."
                .to_string()
        }),
        _ => Ok(fresh()),
    }
}

/// `GuideBook.write(book)`.
///
/// # Errors
///
/// A block kept as it was that holds a number that is not finite, which kotlinx refuses to write.
pub fn write(book: &GuideBook) -> Result<String, Failure> {
    kotlinx::encode(book, &PRETTY)
}

/// `GuideBook.isView(chapter)`: whether the app writes it whole ([`VIEWS`]).
#[must_use]
pub fn is_view(chapter: &Chapter) -> bool {
    VIEWS.contains(&chapter.id.as_str())
}

/// `GuideBook.kept(chapter)`: whether it goes into a shared export: written, and no view.
#[must_use]
pub fn kept(chapter: &Chapter) -> bool {
    chapter.written() && !is_view(chapter)
}

/// `GuideBook.forExport(book, kept)`: the book as an export carries it, its private style left out.
#[must_use]
pub fn for_export(book: &GuideBook, kept: impl Fn(&Chapter) -> bool) -> GuideBook {
    let mut next = book.clone();
    next.chapters.retain(kept);
    next.writing_style.clear();
    next
}

/// `GuideBook.slug(text)`: "Where it breaks" as an id: lower case, words joined by dashes, forty units at most.
#[must_use]
pub fn slug(text: &str) -> String {
    let kept = |c: char| u16::try_from(u32::from(c)).is_ok_and(kotlin::is_letter_or_digit);
    let lower: String = kotlin::lowercase(text).chars().map(|c| if kept(c) { c } else { '-' }).collect();
    take(&lower.split('-').filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-"), 40)
}

/// `GuideBook.blockIds()`: every block's id that is one.
#[must_use]
pub fn block_ids(book: &GuideBook) -> Vec<String> {
    reader_guide::distinct(book.blocks().map(Block::id).filter(|id| !id.is_empty()).collect())
}

kotlinx_class! {
    /// `GuideLink`: a link the reader opens themselves.
    #[derive(Debug, Clone, PartialEq)]
    pub struct GuideLink {
        /// Its words.
        "label" => pub label: String,
        /// Its address.
        "url" => pub url: String,
    }
}

static HOST_LABEL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?", false));

/// `GuideLink.youtubeHosts`.
const YOUTUBE_HOSTS: &[&str] = &[
    "youtube.com",
    "www.youtube.com",
    "m.youtube.com",
    "music.youtube.com",
    "youtu.be",
    "youtube-nocookie.com",
    "www.youtube-nocookie.com",
];

/// `GuideLink.youtubePath`: a fixed, decorative path.
const YOUTUBE_PATH: &str = concat!(
    "M12 0 C12 0 4.5 0 2.6 .5 C1.6 .8 .8 1.6 .5 2.6 C0 4.5 0 8.5 0 8.5 ",
    "C0 8.5 0 12.5 .5 14.4 C.8 15.4 1.6 16.2 2.6 16.5 C4.5 17 12 17 12 17 ",
    "C12 17 19.5 17 21.4 16.5 C22.4 16.2 23.2 15.4 23.5 14.4 C24 12.5 24 8.5 24 8.5 ",
    "C24 8.5 24 4.5 23.5 2.6 C23.2 1.6 22.4 .8 21.4 .5 C19.5 0 12 0 12 0 Z M9.6 4.9 L15.8 8.5 L9.6 12.1 Z"
);

/// `Char.isISOControl()`.
pub(crate) fn is_iso_control(c: char) -> bool {
    matches!(c, '\0'..='\u{1f}' | '\u{7f}'..='\u{9f}')
}

impl GuideLink {
    /// The address after its scheme, up to the first `/`, `?` or `#`.
    fn host(&self) -> String {
        self.url.chars().skip(8).take_while(|c| !matches!(c, '/' | '?' | '#')).collect()
    }

    /// `safe`: whether the link can be opened: a plain https address, never another scheme or a local file.
    #[must_use]
    pub fn safe(&self) -> bool {
        if kotlin::is_blank(&self.label)
            || kotlin::length(&self.label) > 80
            || self.label.chars().any(is_iso_control)
            || kotlin::length(&self.url) > 2048
            || !kotlin::equals_ignore_case(&take(&self.url, 8), "https://")
            || self
                .url
                .chars()
                .any(|c| kotlin::is_whitespace_char(c) || is_iso_control(c) || matches!(c, '\\' | '"' | '<' | '>'))
        {
            return false;
        }
        let name = self.host();
        kotlin::length(&name) <= 253 && name.contains('.') && name.split('.').all(|l| HOST_LABEL.matches(l))
    }

    /// `youtubeMark`: the mark drawn by a safe link to `YouTube`, never one inferred from the author's words.
    #[must_use]
    pub fn youtube_mark(&self) -> Option<&'static str> {
        (self.safe() && YOUTUBE_HOSTS.contains(&kotlin::lowercase(&self.host()).as_str())).then_some(YOUTUBE_PATH)
    }
}

static RASTER_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[a-zA-Z0-9][a-zA-Z0-9._ -]{0,119}\.(?:png|jpe?g|webp)", true));

static CARD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]]+)]]", false));

/// `Block.named(text)`: the cards `[[…]]` names, a reference to a figure or a note left out.
#[must_use]
pub fn named(text: &str) -> Vec<String> {
    CARD.find_all(text)
        .into_iter()
        .map(|m| m.group(1).to_string())
        .filter(|n| !n.starts_with('#') && !n.starts_with('^'))
        .collect()
}

fn named_all<'a>(texts: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    texts.into_iter().flat_map(|t| named(t)).collect()
}

/// `text.replaceFirstChar { it.uppercase() }`, for the plain words it is asked of.
pub(crate) fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |c| kotlin::uppercase(&c.to_string()) + chars.as_str())
}

kotlinx_class! {
    /// `Block.Text`: words, with `[[Card]]` and `**bold**`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Text {
        /// The words.
        "text" => pub text: String,
        /// The label in the margin.
        "label" => pub label: String = String::new(),
        /// The block's id.
        "id" => pub id: String = String::new(),
        /// Its links.
        "links" => pub links: Vec<GuideLink> = Vec::new(),
        /// A raster at the root of the guide's art pack.
        "imageAsset" => pub image_asset: String = String::new(),
        /// What the picture shows.
        "imageAlt" => pub image_alt: String = String::new(),
        /// A card print beside the words.
        "representativeCard" => pub representative_card: String = String::new(),
    }
}

impl Text {
    /// `imageName`: the picture's file, when it is a plain name.
    #[must_use]
    pub fn image_name(&self) -> Option<&str> {
        let name = self.image_asset.as_str();
        (RASTER_NAME.matches(name) && !name.contains("..")).then_some(name)
    }

    /// `representativeName`: the card whose print stands beside the words, never beside a picture too.
    #[must_use]
    pub fn representative_name(&self) -> Option<&str> {
        Some(kotlin::trim(&self.representative_card)).filter(|n| !n.is_empty() && self.image_name().is_none())
    }
}

kotlinx_class! {
    /// `Block.Lesson`: a maxim in display type.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Lesson {
        /// The maxim.
        "maxim" => pub maxim: String,
        /// The card it is about.
        "card" => pub card: String = String::new(),
        /// The number that proves it.
        "number" => pub number: String = String::new(),
        /// What the number is.
        "label" => pub label: String = String::new(),
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Odds.Row`: some cards, or a role.
    #[derive(Debug, Clone, PartialEq)]
    pub struct OddsRow {
        /// Its words.
        "label" => pub label: String,
        /// The cards counted.
        "cards" => pub cards: Vec<String> = Vec::new(),
        /// Or the role.
        "role" => pub role: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Odds`: the chance to open at least one of each row's cards, worked out.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Odds {
        /// Its rows.
        "rows" => pub rows: Vec<OddsRow>,
        /// The cards in hand.
        "hand" => pub hand: i32 = 5,
        /// Its title.
        "title" => pub title: String = String::new(),
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Cells`: one cell a copy.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Cells {
        /// The block's id.
        "id" => pub id: String = String::new(),
        /// "fitted" for the builder's groups.
        "layout" => pub layout: String = String::new(),
        /// Whether a small, complete list stands above the groups.
        "overview" => pub overview: bool = false,
        /// Explanations by role or zone name.
        "captions" => pub captions: Map<String, String> = Map::default(),
    }
}

kotlinx_class! {
    /// `Block.Engine`: how the cards find each other.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Engine {
        /// Its edges.
        "edges" => pub edges: Vec<Edge>,
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Line`: a line step by step.
    #[derive(Debug, Clone, PartialEq)]
    pub struct LineBlock {
        /// The line.
        "line" => pub line: GuideLine,
        /// Whether the board after each play is drawn under it.
        "frames" => pub frames: bool = true,
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Lanes`: a line as two lanes, your turn and theirs.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Lanes {
        /// The line.
        "line" => pub line: GuideLine,
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Board`: a field.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Board {
        /// Face up in the Monster Zones.
        "up" => pub up: Vec<String> = Vec::new(),
        /// Set.
        "down" => pub down: Vec<String> = Vec::new(),
        /// Its caption.
        "caption" => pub caption: String = String::new(),
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Ledger`: one matchup's siding.
    #[derive(Debug, Clone, PartialEq)]
    pub struct SideLedger {
        /// The siding.
        "side" => pub side: GuideSide,
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Hands.Hand`: a hand written out.
    #[derive(Debug, Clone, PartialEq)]
    pub struct WrittenHand {
        /// Its cards.
        "cards" => pub cards: Vec<String>,
        /// What it is.
        "verdict" => pub verdict: String = String::new(),
        /// The answer to it.
        "answer" => pub answer: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Hands`: opening hands, or none for sample hands dealt from the deck.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Hands {
        /// The hands.
        "hands" => pub hands: Vec<WrittenHand> = Vec::new(),
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Checklist`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Checklist {
        /// Its items.
        "items" => pub items: Vec<String>,
        /// Its title.
        "title" => pub title: String = String::new(),
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Table`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Table {
        /// Its heads.
        "header" => pub header: Vec<String>,
        /// Its rows.
        "rows" => pub rows: Vec<Vec<String>>,
        /// The block's id.
        "id" => pub id: String = String::new(),
        /// A phone's illustrations, by a row's first cell.
        "mobileCards" => pub mobile_cards: Map<String, Vec<String>> = Map::default(),
        /// Whether it compares two alternatives.
        "comparison" => pub comparison: bool = false,
    }
}

impl Table {
    /// `cardsFor(row)`: a row's illustrations on a phone, five at most.
    #[must_use]
    pub fn cards_for(&self, row: &[String]) -> Vec<String> {
        let Some(label) = row.first().filter(|l| !kotlin::is_blank(l)) else { return Vec::new() };
        let cards = self.mobile_cards.0.iter().find(|(k, _)| k == label).map_or(&[][..], |(_, v)| v.as_slice());
        let mut out = reader_guide::named_once(cards.iter().map(|c| kotlin::trim(c).to_string()).collect());
        out.truncate(5);
        out
    }
}

kotlinx_class! {
    /// `Block.CardNotes`: cards as museum labels.
    #[derive(Debug, Clone, PartialEq)]
    pub struct CardNotes {
        /// The cards.
        "cards" => pub cards: Vec<RoleCard>,
        /// The block's id.
        "id" => pub id: String = String::new(),
        /// Whether two full prints stand side by side.
        "comparison" => pub comparison: bool = false,
    }
}

kotlinx_class! {
    /// `Block.Callout`: an aside.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Callout {
        /// Its words.
        "text" => pub text: String,
        /// Its kind, as the writer put it.
        "kind" => pub kind: String = "tip".to_string(),
        /// The card it is about.
        "card" => pub card: String = String::new(),
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

impl Callout {
    /// `kindLabel`: the label every reader shows. An authored one keeps its spelling.
    #[must_use]
    pub fn kind_label(&self) -> String {
        let kind = kotlin::trim(&self.kind);
        match kotlin::lowercase(kind).as_str() {
            "tip" => "Tip",
            "misplay" => "Common misplay",
            "ruling" => "Ruling",
            "choke" => "Choke point",
            "note" => "Note",
            "warn" => "Not ready",
            "warning" => "Warning",
            _ => kind,
        }
        .to_string()
    }
}

kotlinx_class! {
    /// `Block.Chart.Bar`: a named value, with a range when it has one.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Bar {
        /// Its name.
        "label" => pub label: String,
        /// Its value.
        "value" => pub value: f64,
        /// The range's low end.
        "low" => pub low: Option<f64> = None,
        /// The range's high end.
        "high" => pub high: Option<f64> = None,
    }
}

kotlinx_class! {
    /// `Block.Chart.Series`: a name and its points.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Series {
        /// Its name.
        "name" => pub name: String,
        /// Its points, each `[x, y]`.
        "points" => pub points: Vec<Vec<f64>> = Vec::new(),
    }
}

/// `Block.Chart.COMPUTED`: the kinds the app draws from the deck.
pub(crate) const CHART_COMPUTED: &[&str] = &["copies", "distribution", "hand"];
/// `Block.Chart.WRITTEN`: the kinds that draw the writer's values.
pub(crate) const CHART_WRITTEN: &[&str] = &["bars", "line"];

kotlinx_class! {
    /// `Block.Chart`: a chart in ink.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Chart {
        /// Which chart.
        "kind" => pub kind: String = "copies".to_string(),
        /// Its title.
        "title" => pub title: String = String::new(),
        /// The role counted.
        "role" => pub role: String = String::new(),
        /// Or the cards.
        "cards" => pub cards: Vec<String> = Vec::new(),
        /// The cards in hand.
        "hand" => pub hand: i32 = 5,
        /// Where it starts.
        "from" => pub from: Option<i32> = None,
        /// Where it ends.
        "to" => pub to: Option<i32> = None,
        /// A written value's unit.
        "unit" => pub unit: String = "%".to_string(),
        /// What the axis across is.
        "x" => pub x: String = String::new(),
        /// The bars.
        "bars" => pub bars: Vec<Bar> = Vec::new(),
        /// The series.
        "series" => pub series: Vec<Series> = Vec::new(),
        /// Where a written chart's numbers come from.
        "source" => pub source: String = String::new(),
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

impl Chart {
    /// `computed`.
    #[must_use]
    pub fn computed(&self) -> bool {
        CHART_COMPUTED.contains(&self.kind.as_str())
    }
}

kotlinx_class! {
    /// `Block.Formula`: a formula in the book's small language.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Formula {
        /// The formula.
        "math" => pub math: String,
        /// The words under it.
        "words" => pub words: String = String::new(),
        /// What `[[#ref]]` names it by.
        "ref" => pub reference: String = String::new(),
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Worked.Step`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct WorkedStep {
        /// Its working.
        "math" => pub math: String = String::new(),
        /// Its words.
        "words" => pub words: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Worked.Result`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct WorkedResult {
        /// Its value.
        "value" => pub value: String,
        /// Its words.
        "words" => pub words: String = String::new(),
    }
}

/// `Block.Worked.COMPUTED`: the derivations the app writes whole.
pub(crate) const WORKED_COMPUTED: &[&str] = &["at-least-one", "none", "exactly", "at-least", "both"];

kotlinx_class! {
    /// `Block.Worked`: a worked example.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Worked {
        /// The derivation the app writes, or blank for the writer's steps.
        "compute" => pub compute: String = String::new(),
        /// Its title.
        "title" => pub title: String = String::new(),
        /// The role counted.
        "role" => pub role: String = String::new(),
        /// Or the cards.
        "cards" => pub cards: Vec<String> = Vec::new(),
        /// For "both", the second role.
        "other" => pub other: String = String::new(),
        /// Or its cards.
        "otherCards" => pub other_cards: Vec<String> = Vec::new(),
        /// The cards in hand.
        "hand" => pub hand: i32 = 5,
        /// For "exactly" and "at-least", how many.
        "k" => pub k: i32 = 1,
        /// The writer's steps.
        "steps" => pub steps: Vec<WorkedStep> = Vec::new(),
        /// Their result.
        "result" => pub result: Option<WorkedResult> = None,
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Matrix.Axis`: a label and its heads.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct Axis {
        /// Its label.
        "label" => pub label: String = String::new(),
        /// Its heads.
        "heads" => pub heads: Vec<String> = Vec::new(),
    }
}

kotlinx_class! {
    /// `Block.Matrix`: a decision of two inputs, read across and down.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Matrix {
        /// Its title.
        "title" => pub title: String = String::new(),
        /// The rows' axis.
        "rows" => pub rows: Axis = Axis::default(),
        /// The columns'.
        "cols" => pub cols: Axis = Axis::default(),
        /// A row of cells a row head.
        "cells" => pub cells: Vec<Vec<String>> = Vec::new(),
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Lookup`: a table worked out from the deck when it is drawn.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Lookup {
        /// Which computation.
        "of" => pub of: String,
        /// Its title.
        "title" => pub title: String = String::new(),
        /// Its first row.
        "from" => pub from: Option<i32> = None,
        /// Its last.
        "to" => pub to: Option<i32> = None,
        /// The cards to find.
        "cards" => pub cards: Vec<String> = Vec::new(),
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Stepper.Side`: one player's side.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct BoardSide {
        /// How many cards in hand.
        "hand" => pub hand: i32 = 0,
        /// The Monster Zones.
        "monsters" => pub monsters: Vec<String> = Vec::new(),
        /// The Spell and Trap Zones.
        "spells" => pub spells: Vec<String> = Vec::new(),
    }
}

impl BoardSide {
    /// `field`: how many cards on the field.
    #[must_use]
    pub fn field(&self) -> i32 {
        i32::try_from(self.monsters.len() + self.spells.len()).unwrap_or(i32::MAX)
    }

    fn cards(&self) -> impl Iterator<Item = String> {
        self.monsters.iter().chain(&self.spells).cloned()
    }
}

kotlinx_class! {
    /// `Block.Stepper.Position`.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct Position {
        /// Your side.
        "you" => pub you: BoardSide = BoardSide::default(),
        /// Theirs.
        "them" => pub them: BoardSide = BoardSide::default(),
    }
}

kotlinx_class! {
    /// `Block.Stepper.Frame`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Frame {
        /// Its words.
        "words" => pub words: String = String::new(),
        /// Its formulas, one a line.
        "math" => pub math: String = String::new(),
        /// Your side when it changed.
        "you" => pub you: Option<BoardSide> = None,
        /// Theirs.
        "them" => pub them: Option<BoardSide> = None,
        /// Cards shown apart.
        "cards" => pub cards: Vec<String> = Vec::new(),
        /// The cards it is about.
        "lit" => pub lit: Vec<String> = Vec::new(),
    }
}

kotlinx_class! {
    /// `Block.Stepper`: one board through a method, a frame at a time.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Stepper {
        /// The lookup whose method the app walks, or blank for the writer's frames.
        "of" => pub of: String = String::new(),
        /// Its title.
        "title" => pub title: String = String::new(),
        /// Where it starts.
        "position" => pub position: Option<Position> = None,
        /// The monster to clear.
        "target" => pub target: String = String::new(),
        /// The writer's frames.
        "frames" => pub frames: Vec<Frame> = Vec::new(),
        /// The formula the method rests on, by its ref.
        "equation" => pub equation: String = String::new(),
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

/// `Block.Claim.KINDS`.
pub(crate) const CLAIM_KINDS: &[&str] = &["thesis", "strength", "weakness"];

kotlinx_class! {
    /// `Block.Claim`: a claim argued.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Claim {
        /// The claim.
        "claim" => pub claim: String,
        /// Its kind.
        "kind" => pub kind: String = "strength".to_string(),
        /// How it works.
        "mechanism" => pub mechanism: String = String::new(),
        /// What shows it.
        "evidence" => pub evidence: String = String::new(),
        /// What follows for the player.
        "consequence" => pub consequence: String = String::new(),
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

impl Claim {
    /// `kindLabel`.
    #[must_use]
    pub fn kind_label(&self) -> String {
        let kind = kotlin::trim(&self.kind);
        let lower = kotlin::lowercase(kind);
        if CLAIM_KINDS.contains(&lower.as_str()) { capitalised(&lower) } else { kind.to_string() }
    }
}

kotlinx_class! {
    /// `Block.Choice`: the theory of a card and its count.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Choice {
        /// The card.
        "card" => pub card: String,
        /// Its copies.
        "copies" => pub copies: i32 = 0,
        /// Why it is here.
        "why" => pub why: String = String::new(),
        /// Why that many.
        "count" => pub count: String = String::new(),
        /// What was considered instead.
        "instead" => pub instead: Vec<String> = Vec::new(),
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Abstract`: what a chapter holds, said first.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Abstract {
        /// Its words.
        "text" => pub text: String,
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Objectives`: what a reader can do after the chapter.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Objectives {
        /// Its items.
        "items" => pub items: Vec<String>,
        /// Its title.
        "title" => pub title: String = String::new(),
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Term`: a term the book defines.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Term {
        /// The term.
        "term" => pub term: String,
        /// What it means.
        "definition" => pub definition: String,
        /// Its other forms.
        "also" => pub also: Vec<String> = Vec::new(),
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Caption`: the caption of the block before it.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Caption {
        /// Its words.
        "text" => pub text: String,
        /// What `[[#ref]]` names it by.
        "ref" => pub reference: String = String::new(),
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Note`: a note gathered at its section's end.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Note {
        /// Its words.
        "text" => pub text: String,
        /// What `[[^ref]]` names it by.
        "ref" => pub reference: String = String::new(),
        /// Its source.
        "source" => pub source: String = String::new(),
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

kotlinx_class! {
    /// `Block.Visual`: a designer's visual, laid out by a composer when it is drawn.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Visual {
        /// Which composer.
        "of" => pub of: String,
        /// The block it explains, by its id.
        "for" => pub explains: String = String::new(),
        /// What to show.
        "targets" => pub targets: Vec<i32> = Vec::new(),
        /// The desktop's composition.
        "desk" => pub desk: String = String::new(),
        /// The phone's.
        "phone" => pub phone: String = String::new(),
        /// What was checked.
        "checked" => pub checked: Vec<String> = Vec::new(),
        /// The block's id.
        "id" => pub id: String = String::new(),
    }
}

/// Declares [`Block`]: each kind with its `"type"` and its Kotlin class's name in lower case.
macro_rules! blocks {
    ($( $(#[$meta:meta])* $kind:ident($body:ty) = $serial:literal, $class:literal; )*) => {
        /// `Block`: one block of a section, read and written by its `"type"`.
        #[derive(Debug, Clone, PartialEq)]
        pub enum Block {
            $( $(#[$meta])* $kind($body), )*
            /// `Block.Unknown`: a block this build cannot read, kept as the JSON it was.
            Unknown(Object),
        }

        impl Block {
            /// `id`.
            #[must_use]
            pub fn id(&self) -> String {
                match self {
                    $( Self::$kind(b) => b.id.clone(), )*
                    Self::Unknown(o) => content_or_null(o.get("id")).unwrap_or_default().to_string(),
                }
            }

            /// `withId(id)`.
            #[must_use]
            pub(crate) fn with_id(&self, id: &str) -> Self {
                let mut next = self.clone();
                match &mut next {
                    $( Self::$kind(b) => b.id = id.to_string(), )*
                    Self::Unknown(o) => o.put("id", Element::string(id)),
                }
                next
            }

            /// The kind `BookWriter` calls it by: its `"type"`, an unknown block's as it was written.
            #[must_use]
            pub fn kind(&self) -> String {
                match self {
                    $( Self::$kind(_) => $serial.to_string(), )*
                    Self::Unknown(o) => content_or_null(o.get("type")).unwrap_or_default().to_string(),
                }
            }

            /// `b::class.simpleName.orEmpty().lowercase()`: what a block with no words of its own is called.
            #[must_use]
            pub(crate) fn class_name(&self) -> &'static str {
                match self {
                    $( Self::$kind(_) => $class, )*
                    Self::Unknown(_) => "unknown",
                }
            }
        }

        impl Typed for Block {
            fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
                let (kind, rest, config) = &kotlinx::discriminated(element, config)?;
                match kind.as_str() {
                    $( $serial => <$body>::read(rest, config).map(Self::$kind), )*
                    "unknown" => {
                        let json = object_of(rest)?;
                        Ok(Self::Unknown(json))
                    }
                    other => Err(Failure::new(format!("{other:?} is no subclass of Block"))),
                }
            }

            fn write(&self, config: &Config) -> Result<Element, Failure> {
                match self {
                    $( Self::$kind(b) => kotlinx::with_discriminator($serial, b.write(config)?, config), )*
                    // Through `Block.serializer()` an unknown block is a subclass like another, its JSON a field of it.
                    // Only `BlockList` writes it back as it was.
                    Self::Unknown(o) => {
                        let mut fields = Object::default();
                        fields.put("json", settled(o)?);
                        kotlinx::with_discriminator("unknown", Element::Object(fields), config)
                    }
                }
            }

            fn same(&self, other: &Self) -> bool {
                match (self, other) {
                    $( (Self::$kind(a), Self::$kind(b)) => a.same(b), )*
                    (Self::Unknown(a), Self::Unknown(b)) => a == b,
                    _ => false,
                }
            }

            fn samples<M: kotlinx::samples::Maker>(maker: &mut M) -> Vec<Element> {
                crate::kotlinx_kinds!(maker, $( $serial: $body ),*)
            }
        }
    };
}

/// `Block.Unknown(json)` read as a subclass: its `json` is an object, and required.
fn object_of(rest: &Element) -> Result<Object, Failure> {
    match rest.as_object().and_then(|o| o.get("json")) {
        Some(Element::Object(json)) => Ok(json.clone()),
        _ => Err(Failure::new("\"json\" is required")),
    }
}

blocks! {
    /// `text`.
    Text(Text) = "text", "text";
    /// `lesson`.
    Lesson(Lesson) = "lesson", "lesson";
    /// `odds`.
    Odds(Odds) = "odds", "odds";
    /// `cells`.
    Cells(Cells) = "cells", "cells";
    /// `engine`.
    Engine(Engine) = "engine", "engine";
    /// `line`.
    Line(LineBlock) = "line", "line";
    /// `lanes`.
    Lanes(Lanes) = "lanes", "lanes";
    /// `board`.
    Board(Board) = "board", "board";
    /// `ledger`.
    Ledger(SideLedger) = "ledger", "ledger";
    /// `hands`.
    Hands(Hands) = "hands", "hands";
    /// `checklist`.
    Checklist(Checklist) = "checklist", "checklist";
    /// `table`.
    Table(Table) = "table", "table";
    /// `cards`.
    CardNotes(CardNotes) = "cards", "cardnotes";
    /// `callout`.
    Callout(Callout) = "callout", "callout";
    /// `chart`.
    Chart(Chart) = "chart", "chart";
    /// `formula`.
    Formula(Formula) = "formula", "formula";
    /// `worked`.
    Worked(Worked) = "worked", "worked";
    /// `matrix`.
    Matrix(Matrix) = "matrix", "matrix";
    /// `lookup`.
    Lookup(Lookup) = "lookup", "lookup";
    /// `stepper`.
    Stepper(Stepper) = "stepper", "stepper";
    /// `claim`.
    Claim(Claim) = "claim", "claim";
    /// `choice`.
    Choice(Choice) = "choice", "choice";
    /// `abstract`.
    Abstract(Abstract) = "abstract", "abstract";
    /// `objectives`.
    Objectives(Objectives) = "objectives", "objectives";
    /// `term`.
    Term(Term) = "term", "term";
    /// `caption`.
    Caption(Caption) = "caption", "caption";
    /// `note`.
    Note(Note) = "note", "note";
    /// `visual`.
    Visual(Visual) = "visual", "visual";
}

fn line_cards(line: &GuideLine) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in &line.steps {
        out.push(s.card.clone());
        out.extend(s.stopped_by.iter().cloned());
    }
    out.extend(line.end_board.iter().cloned());
    out.extend(line.end_set.iter().cloned());
    out
}

fn stepper_cards(b: &Stepper) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(p) = &b.position {
        out.extend(p.you.cards());
        out.extend(p.them.cards());
    }
    out.push(b.target.clone());
    for f in &b.frames {
        for side in [&f.you, &f.them].into_iter().flatten() {
            out.extend(side.cards());
        }
        out.extend(f.cards.iter().cloned());
        out.extend(f.lit.iter().cloned());
        out.extend(named(&f.words));
    }
    out
}

impl Block {
    /// `cards()`: the cards it names, blank ones and repeats included.
    #[must_use]
    pub fn cards(&self) -> Vec<String> {
        match self {
            Self::Text(b) => {
                let mut out = named(&b.text);
                out.extend(b.representative_name().map(ToString::to_string));
                out
            }
            Self::Lesson(b) => vec![b.card.clone()],
            Self::Odds(b) => b.rows.iter().flat_map(|r| r.cards.iter().cloned()).collect(),
            Self::Cells(b) => named_all(b.captions.0.iter().map(|(_, v)| v)),
            Self::Engine(b) => b.edges.iter().flat_map(|e| [e.from.clone(), e.to.clone()]).collect(),
            Self::Line(b) => line_cards(&b.line),
            Self::Lanes(b) => b.line.steps.iter().map(|s| s.card.clone()).collect(),
            Self::Board(b) => b.up.iter().chain(&b.down).cloned().collect(),
            Self::Ledger(b) => {
                b.side.side_in.iter().chain(&b.side.side_out).chain([&b.side.their_choke]).cloned().collect()
            }
            Self::Hands(b) => b.hands.iter().flat_map(|h| h.cards.iter().cloned()).collect(),
            Self::Table(b) => {
                if b.mobile_cards.0.is_empty() || (b.header.len() < 3 && b.rows.iter().all(|r| r.len() < 3)) {
                    return Vec::new();
                }
                reader_guide::distinct(b.rows.iter().flat_map(|r| b.cards_for(r)).collect())
            }
            Self::CardNotes(b) => b.cards.iter().map(|c| c.card.clone()).collect(),
            Self::Callout(b) => std::iter::once(b.card.clone()).chain(named(&b.text)).collect(),
            Self::Chart(b) => b.cards.clone(),
            Self::Formula(b) => named(&b.words),
            Self::Worked(b) => {
                let words = named_all(b.steps.iter().map(|s| &s.words));
                b.cards.iter().chain(&b.other_cards).cloned().chain(words).collect()
            }
            Self::Matrix(b) => named_all(b.cells.iter().flatten()),
            Self::Lookup(b) => b.cards.clone(),
            Self::Stepper(b) => stepper_cards(b),
            Self::Claim(b) => named_all([&b.claim, &b.mechanism, &b.evidence, &b.consequence]),
            Self::Choice(b) => {
                let words = named_all([&b.why, &b.count]);
                std::iter::once(&b.card).chain(&b.instead).cloned().chain(words).collect()
            }
            Self::Checklist(_)
            | Self::Abstract(_)
            | Self::Objectives(_)
            | Self::Term(_)
            | Self::Caption(_)
            | Self::Note(_)
            | Self::Visual(_)
            | Self::Unknown(_) => Vec::new(),
        }
    }
}

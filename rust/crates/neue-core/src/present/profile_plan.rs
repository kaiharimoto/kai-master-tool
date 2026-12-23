//! `core/present/ProfilePlan.kt`: a deck profile as an outline somebody may edit (`neue-profile/1`), what its slides rest
//! on, and the outline compiled against the saved list and guide: every page checked first, every figure the list's.
//!
//! Parity lanes: `profile-plan` reads, writes and refuses outlines, `profile-slides` compiles their pages.

use std::cell::OnceCell;
use std::sync::LazyLock;

use crate::ai::report::book::guide_book::{Chapter, GuideBook};
use crate::ai::report::book::lookups::{Cannons, CardStats};
use crate::ai::report::reader_guide::hash_of;
use crate::json::{self, Element as Json};
use crate::kotlin::{self, random::Random, regex::Regex};
use crate::kotlinx::{self, Config, Failure, Map};
use crate::model::card::Card;
use crate::present::present_model::{DeckSnapshot, Element, Presentation, Slide};
use crate::present::profile_examples::PriorCannons;
use crate::present::stage::webcam_layout::WebcamZone;
use crate::present::{distinct, editorial_slides, get, picture_detail, profile_review, themes};
use crate::present_class;

present_class! {
    /// `ProfileSource`: what a slide rests on, kept with it wherever it is moved.
    ProfileSource {
        needs {}
        has {
            /// The guide's chapters it is written from.
            "chapters" => chapters: Vec<String> = Vec::new(),
            /// The section among them.
            "topic" => topic: String = String::new(),
            /// Who is thanked, privately.
            "credit" => credit: String = String::new(),
            /// The pile.
            "zone" => zone: String = String::new(),
            /// The one card it is about.
            "focus" => focus: Option<i32> = None,
            /// The copies the pile held.
            "copies" => copies: Option<i32> = None,
            /// A payment's count.
            "total" => total: Option<i32> = None,
            /// The Level or Rank it answers.
            "target" => target: Option<i32> = None,
            /// The layout it was made in.
            "kind" => kind: String = String::new(),
            /// Each chapter as it stood.
            "chapterStamps" => chapter_stamps: Map<String, String> = Map::default(),
            /// An earlier payment.
            "prior" => prior: Option<PriorCannons> = None,
            /// The generated figures as they stood.
            "factsStamp" => facts_stamp: String = String::new(),
        }
    }
}

present_class! {
    /// `ProfileOrigin`: the list and the guide a talk was made from.
    ProfileOrigin {
        needs {
            /// The three piles as they stood.
            "listStamp" => list_stamp: String,
        }
        has {
            /// Each chapter as it stood.
            "chapterStamps" => chapter_stamps: Map<String, String> = Map::default(),
            /// The guide's title.
            "guideTitle" => guide_title: String = String::new(),
            /// Whether every card of every pile was to have a slide.
            "expectedCoverage" => expected_coverage: bool = false,
        }
    }
}

/// The names of what a kind of slide generates, and whether any of it is held.
fn labels(kind: &str) -> Option<&'static [&'static str]> {
    Some(match kind {
        "card" | "group" => &["Copies", "Deck zone"],
        "spread" => &["Pile", "Count"],
        "pair" => &["Copies", "Pool", "Hand", "Figure"],
        "slot" | "totals" | "cannons" | "resolution" => &[
            "Copies",
            "Total",
            "Count",
            "Opposing monster",
            "Find the Rank",
            "Rank pair",
            "Find the Level",
            "Fusion",
            "Banish",
            "Return",
            "Earlier payment",
            "Earlier total",
            "New count",
            "Payment",
            "Print value",
            "Destination",
        ],
        "link" => &["Link"],
        "side" => &["Remove", "Add"],
        _ => return None,
    })
}

/// `elements.profileFacts(kind)`: a stamp of the generated figures and prints on a slide, blank for a kind with none.
#[must_use]
pub fn profile_facts(elements: &[Element], kind: &str) -> String {
    let Some(labels) = labels(kind) else { return String::new() };
    let fact = |e: &Element| {
        if e.kind == Element::QR {
            Some(format!("qr|{}", e.qr.as_deref().unwrap_or("null")))
        } else if !e.cards.is_empty() {
            Some(format!("cards|{}", e.cards.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")))
        } else if e.kind == Element::TEXT && labels.contains(&e.name.as_str()) {
            Some(format!("{}|{}", e.name, e.plain_text()))
        } else {
            None
        }
    };
    let facts: Vec<Json> = elements.iter().filter_map(fact).map(Json::string).collect();
    hash_of(&json::to_text(&Json::Array(facts)))
}

present_class! {
    /// `ProfilePlan`: the outline, which holds no code, address of a file, or word to delete anything.
    ProfilePlan {
        needs {
            /// The saved deck.
            "deckId" => deck_id: String,
            /// The talk's name.
            "name" => name: String,
            /// Its pages.
            "pages" => pages: Vec<ProfilePage>,
        }
        has {
            /// [`FORMAT`].
            "format" => format: String = String::from(FORMAT),
            /// Who speaks.
            "creator" => creator: String = String::new(),
            /// The look.
            "theme" => theme: String = String::from(themes::NEUE),
            /// Where the camera stands, or [`OFF`].
            "camera" => camera: String = String::from(WebcamZone::BOTTOM_RIGHT),
            /// The three piles as they stood.
            "listStamp" => list_stamp: String = String::new(),
            /// Each cited chapter as it stood.
            "chapters" => chapters: Map<String, String> = Map::default(),
            /// Whether every card of every pile has its slide.
            "complete" => complete: bool = false,
        }
    }
}

/// `ProfilePlan.FORMAT`.
pub const FORMAT: &str = "neue-profile/1";

/// The order Kotlin's class declares its properties in, which is how the file is written.
const ORDER: [&str; 10] =
    ["format", "deckId", "name", "creator", "theme", "camera", "listStamp", "chapters", "complete", "pages"];

/// `ProfilePlan.json`: nothing forgiven, and every property written.
const PLAN: Config = Config { encode_defaults: true, pretty_print: true, ..Config::DEFAULT };

impl ProfilePlan {
    /// `requireEvidence()`: an outline from outside says what it was written from.
    ///
    /// # Errors
    ///
    /// It names neither the list nor every chapter's stamp.
    pub fn require_evidence(&self) -> Result<(), String> {
        require(
            !kotlin::is_blank(&self.list_stamp),
            || "This outline needs the saved list stamp. Export a fresh outline or ask present_state for sources.",
        )?;
        let stamped = |id: &String| get(&self.chapters, id).is_some_and(|s| !kotlin::is_blank(s));
        require(
            self.pages.iter().all(|page| page.chapters.iter().all(stamped)),
            || "Include the chapter stamps for every source. Export an outline or read sources in present_state.",
        )
    }

    /// `ProfilePlan.read(text)`.
    ///
    /// # Errors
    ///
    /// Why it is no outline: the reader's own words, or Kotlin's for another format or a bad deck.
    pub fn read(text: &str) -> Result<Self, Unread> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let plan: Self = kotlinx::decode(text, &PLAN).map_err(Unread::Json)?;
        let refuse = |why: &str| Err(Unread::Refused(why.to_string()));
        if plan.format != FORMAT {
            return refuse(&format!("Unknown profile format. Choose a {FORMAT} outline."));
        }
        let id = &plan.deck_id;
        if kotlin::is_blank(id) || kotlin::length(id) > 256 || id.contains(['/', '\\']) {
            return refuse("A saved deck ID is required.");
        }
        Ok(plan)
    }

    /// `ProfilePlan.write(plan)`.
    ///
    /// # Errors
    ///
    /// A crop that is not finite.
    pub fn write(&self) -> Result<String, Failure> {
        json::write_pretty(&self.tree()?).map_err(|e| Failure::new(e.to_string()))
    }

    /// The outline as the JSON it is written as, its keys in Kotlin's order.
    pub(crate) fn tree(&self) -> Result<Json, Failure> {
        let written = kotlinx::Typed::write(self, &PLAN)?;
        let from = kotlinx::object(&written)?;
        let mut out = json::Object::default();
        for key in ORDER {
            if let Some(value) = from.get(key) {
                out.put(key, value.clone());
            }
        }
        Ok(Json::Object(out))
    }
}

/// Why a text is no outline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// kotlinx does not read it.
    Json(Failure),
    /// `IllegalArgumentException`, with Kotlin's words.
    Refused(String),
}

present_class! {
    /// `ProfilePage`: `body` and `aside` are the audience's; notes, credit and the guide's ids stay private.
    ProfilePage {
        needs {
            /// One of [`editorial_slides::LAYOUTS`].
            "layout" => layout: String,
        }
        has {
            /// Its title.
            "title" => title: String = String::new(),
            /// The part of the talk it begins.
            "section" => section: String = String::new(),
            /// The small line over the title.
            "label" => label: String = String::new(),
            /// The words.
            "body" => body: String = String::new(),
            /// The small ones under them.
            "aside" => aside: String = String::new(),
            /// A figure of the speaker's own.
            "metric" => metric: String = String::new(),
            /// The pile.
            "zone" => zone: String = String::new(),
            /// The cards.
            "cards" => cards: Vec<i32> = Vec::new(),
            /// The points.
            "points" => points: Vec<ProfilePoint> = Vec::new(),
            /// A picture's key.
            "image" => image: String = String::new(),
            /// The part of it shown: left, top, right, bottom.
            "crop" => crop: Vec<f32> = Vec::new(),
            /// A cover's emblem.
            "emblem" => emblem: String = String::new(),
            /// A cover's second figure.
            "companion" => companion: String = String::new(),
            /// A link slide's address.
            "address" => address: String = String::new(),
            /// A second card beside the one it is about.
            "partner" => partner: Option<i32> = None,
            /// An earlier payment.
            "prior" => prior: Option<PriorCannons> = None,
            /// A pair's cards in hand.
            "hand" => hand: Option<i32> = None,
            /// The speaker's own.
            "notes" => notes: String = String::new(),
            /// The guide's chapters.
            "chapters" => chapters: Vec<String> = Vec::new(),
            /// The section among them.
            "topic" => topic: String = String::new(),
            /// Who is thanked, privately.
            "credit" => credit: String = String::new(),
            /// Whether it comes in steps.
            "reveal" => reveal: bool = false,
            /// A payment's count.
            "total" => total: Option<i32> = None,
            /// The Level or Rank it answers.
            "target" => target: Option<i32> = None,
        }
    }
}

impl ProfilePage {
    /// `pictures()`: the keys it needs.
    pub(crate) fn pictures(&self) -> impl Iterator<Item = &String> {
        [&self.image, &self.emblem, &self.companion].into_iter().filter(|key| !key.is_empty())
    }
}

present_class! {
    /// `ProfilePoint`.
    ProfilePoint {
        needs {
            /// Its heading.
            "title" => title: String,
        }
        has {
            /// What it means.
            "detail" => detail: String = String::new(),
            /// A card beside it.
            "card" => card: Option<i32> = None,
            /// A figure in its number's place.
            "value" => value: String = String::new(),
        }
    }
}

/// `deck.profileStamp()`: the three piles, whatever their order.
#[must_use]
pub(crate) fn list_stamp(deck: &DeckSnapshot) -> String {
    let pile = |ids: &[i32]| {
        let mut ids = ids.to_vec();
        ids.sort_unstable();
        ids.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")
    };
    hash_of(&[pile(&deck.main), pile(&deck.extra), pile(&deck.side)].join("/"))
}

/// `chapter.profileStamp()`: a chapter, less the stamps the app writes on it itself.
///
/// # Errors
///
/// It holds a number that is not finite, which nothing read from a file does.
pub(crate) fn chapter_stamp(chapter: &Chapter) -> Result<String, Failure> {
    let bare = Chapter { notes_hash: String::new(), deck_print: String::new(), ..chapter.clone() };
    Ok(hash_of(&kotlinx::encode(&bare, &Config::DEFAULT)?))
}

/// `p.pictureNames()`: every picture it needs, each once.
#[must_use]
pub fn picture_names(p: &Presentation) -> Vec<String> {
    let kept = p.card_media.0.iter().map(|(_, key)| key);
    let slides = p.slides.iter().flat_map(|s| {
        let background = s.background.as_ref().and_then(|f| f.media.as_ref());
        background.into_iter().chain(s.elements.iter().filter_map(|e| e.media.as_ref()))
    });
    distinct(kept.chain(slides).cloned())
}

/// `p.pictureCards()`: every card it draws, each once.
#[must_use]
pub fn picture_cards(p: &Presentation) -> Vec<i32> {
    let deck = p.deck.as_ref().map(DeckSnapshot::distinct).unwrap_or_default();
    distinct(deck.into_iter().chain(p.slides.iter().flat_map(|s| &s.elements).flat_map(|e| e.cards.iter().copied())))
}

/// `require(holds) { why }`.
pub(crate) fn require<W: Into<String>>(holds: bool, why: impl FnOnce() -> W) -> Result<(), String> {
    if holds { Ok(()) } else { Err(why().into()) }
}

/// `ProfileInputs.OFF`: no camera.
pub const OFF: &str = "OFF";
/// `ProfileInputs.ZONES`.
pub const ZONES: [&str; 3] = [DeckSnapshot::SECTION_MAIN, DeckSnapshot::SECTION_EXTRA, DeckSnapshot::SECTION_SIDE];

static IMAGE_KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z0-9_-]{1,96}\.(?:png|webp|jpg|jpeg)", false));
static ADDRESS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"https://[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}(?:[/?#][!-~]*)?", false));

/// `IMAGE_KEY.matches(key)`: a picture's key, never a path.
#[must_use]
pub fn image_key(key: &str) -> bool {
    IMAGE_KEY.matches(key)
}

/// `zoneName(zone)`.
#[must_use]
pub fn zone_name(zone: &str) -> &'static str {
    match zone {
        DeckSnapshot::SECTION_MAIN => "Main Deck",
        DeckSnapshot::SECTION_EXTRA => "Extra Deck",
        DeckSnapshot::SECTION_SIDE => "Side Deck",
        _ => "Deck",
    }
}

/// A card by its passcode, as this device's library has it.
pub type CardOf<'a> = &'a dyn Fn(i32) -> Option<&'a Card>;

/// `ProfileInputs`: the saved list and guide an outline is compiled against.
pub struct ProfileInputs<'a> {
    /// The list.
    pub deck: DeckSnapshot,
    /// The library.
    pub card: CardOf<'a>,
    /// The guide, every part of it with an id.
    pub book: Option<GuideBook>,
    /// Each chapter as it stands.
    pub stamps: Map<String, String>,
    /// The three piles as they stand.
    pub list_stamp: String,
    cannons: OnceCell<Cannons>,
}

impl<'a> ProfileInputs<'a> {
    /// `ProfileInputs(deck, guide, card)`.
    ///
    /// # Errors
    ///
    /// A chapter holds a number that is not finite.
    pub fn new(deck: DeckSnapshot, guide: Option<&GuideBook>, card: CardOf<'a>) -> Result<Self, Failure> {
        let book = guide.map(GuideBook::with_ids);
        let mut stamps = Map::default();
        for c in book.iter().flat_map(|b| &b.chapters) {
            stamps.0.push((c.id.clone(), chapter_stamp(c)?));
        }
        let list_stamp = list_stamp(&deck);
        Ok(Self { deck, card, book, stamps, list_stamp, cannons: OnceCell::new() })
    }

    /// `chapters[id]`.
    #[must_use]
    pub fn chapter(&self, id: &str) -> Option<&Chapter> {
        self.book.as_ref()?.chapters.iter().find(|c| c.id == id)
    }

    /// `card(id)`.
    #[must_use]
    pub fn card(&self, id: i32) -> Option<&'a Card> {
        (self.card)(id)
    }

    /// `card(id)?.name`.
    pub(crate) fn name(&self, id: i32) -> Option<&'a str> {
        self.card(id).map(|c| c.name.as_str())
    }

    /// `cannons`: what the Extra Deck pays with, worked out once.
    #[must_use]
    pub(crate) fn cannons(&self) -> &Cannons {
        self.cannons.get_or_init(|| {
            let extra: Vec<String> = self.deck.extra.iter().map(ToString::to_string).collect();
            let stats = |key: &str| {
                let card = self.card(kotlin::to_int_or_null(key)?)?;
                Some(CardStats { frame: card.frame_type.clone(), level: card.level, limit: 3, ..CardStats::default() })
            };
            Cannons::of(&extra, &stats)
        })
    }

    /// `origin(coverage)`.
    #[must_use]
    pub fn origin(&self, coverage: bool) -> ProfileOrigin {
        ProfileOrigin {
            list_stamp: self.list_stamp.clone(),
            chapter_stamps: self.stamps.clone(),
            guide_title: self.book.as_ref().map(|b| b.title.clone()).unwrap_or_default(),
            expected_coverage: coverage,
        }
    }

    /// `checkPage(page)`.
    ///
    /// # Errors
    ///
    /// The first thing wrong with it, in Kotlin's words.
    #[allow(clippy::too_many_lines)] // Kotlin's one list of requirements, in its order: the first broken one is said.
    pub fn check_page(&self, page: &ProfilePage) -> Result<(), String> {
        let layout = page.layout.as_str();
        let of = |any: &[&str]| any.contains(&layout);
        let (points, cards) = (&page.points, &page.cards);
        require(editorial_slides::LAYOUTS.contains(&layout), || format!("Unknown layout \u{201c}{layout}\u{201d}."))?;
        for id in &page.chapters {
            require(self.chapter(id).is_some(), || format!("Unknown guide chapter \u{201c}{id}\u{201d}."))?;
        }
        if !page.topic.is_empty() {
            let holds = |c: &Chapter| c.sections.iter().any(|s| s.id == page.topic);
            require(
                page.chapters.iter().any(|id| self.chapter(id).is_some_and(holds)),
                || "The selected topic is not in the cited chapter.",
            )?;
        }
        require(page.zone.is_empty() || ZONES.contains(&page.zone.as_str()), || "Zone must be M, E or S.")?;
        require(distinct(&page.chapters).len() == page.chapters.len(), || "A chapter is cited twice.")?;
        require(
            points.is_empty() || of(&["index", "sequence", "side", "group"]),
            || "This layout does not display points.",
        )?;
        require(
            cards.is_empty() || of(&["cover", "row", "metric", "side", "card", "group", "pair", "slot"]),
            || "This layout does not display a row of cards. Set a card on each point instead.",
        )?;
        require(page.partner.is_none() || of(&["card"]), || "A partner belongs on a card slide.")?;
        require(page.body.is_empty() || !of(&["index"]), || "Use the aside below an index.")?;
        let no_aside = of(&["spread", "cannons", "slot", "resolution"]) || of(&["index"]) && points.len() > 4;
        require(
            page.aside.is_empty() || !no_aside,
            || "This layout has no room for an aside. Move the detail to notes.",
        )?;
        require(page.metric.is_empty() || of(&["metric"]), || "Use a metric layout for a figure.")?;
        let steps =
            ["card", "side", "sequence", "index", "row", "group", "cannons", "slot", "totals", "resolution", "picture"];
        require(!page.reveal || of(&steps), || "This layout has no steps to reveal.")?;
        if of(&["row", "group", "totals"]) && page.reveal {
            require(!kotlin::is_blank(&page.body), || "Give the row a conclusion to reveal.")?;
        }
        if !page.crop.is_empty() {
            require(
                of(&["picture"]) && picture_detail::valid(&page.crop),
                || "A picture crop needs left, top, right and bottom fractions inside the image.",
            )?;
        }
        if of(&["picture"]) && page.reveal {
            require(!page.crop.is_empty(), || "Select a crop to reveal.")?;
        }
        if of(&["side"]) {
            require(page.zone.is_empty(), || "A side swap uses both Main and Side.")?;
            let bare = |p: &ProfilePoint| p.title.is_empty() && p.detail.is_empty() && p.value.is_empty();
            require(
                points.iter().all(bare),
                || "A side swap displays prints. Put the reason for the swap in the body or notes.",
            )?;
        }
        if of(&["index", "sequence"]) {
            require(points.iter().all(|p| !kotlin::is_blank(&p.title)), || "Give each point a heading.")?;
        }
        if of(&["group"]) {
            let once = distinct(cards.iter().copied()).len() == cards.len();
            require(
                !page.zone.is_empty() && (1..=6).contains(&cards.len()) && once,
                || "A group needs one zone and 1 to 6 different passcodes. Copy counts come from the deck.",
            )?;
            let short = |p: &ProfilePoint| {
                !kotlin::is_blank(&p.title) && p.card.is_none() && p.detail.is_empty() && p.value.is_empty()
            };
            require(
                points.is_empty() || points.len() == cards.len() && points.iter().all(short),
                || "Give each card one short label, or leave points empty to use its printed name.",
            )?;
        }
        if of(&["cover"]) {
            require(
                cards.len() <= 3 && (page.image.is_empty() || cards.is_empty()),
                || "Choose up to three cover cards or an image.",
            )?;
        }
        if of(&["metric"]) {
            require(cards.len() <= 5, || "Use up to five cards beside a figure.")?;
        }
        if of(&["link"]) {
            let address = &page.address;
            require(
                (10..=384).contains(&kotlin::length(address)) && ADDRESS.matches(address),
                || "Give the QR code a short HTTPS address with a complete domain.",
            )?;
        } else {
            require(page.address.is_empty(), || "Use a link slide for a scannable address.")?;
        }
        for id in distinct(cards.iter().copied().chain(points.iter().filter_map(|p| p.card))) {
            let Some(card) = self.card(id) else {
                return Err(format!("Card {id} is missing from this device\u{2019}s card library."));
            };
            require(page.zone.is_empty() || self.deck.section(&page.zone).contains(&id), || {
                format!("{} is absent from {}.", card.name, zone_name(&page.zone))
            })?;
        }
        if let Some(partner) = page.partner {
            require(self.card(partner).is_some(), || format!("Missing partner print {partner}."))?;
        }
        if of(&["card", "slot"]) {
            require(cards.len() == 1 && !page.zone.is_empty(), || "A card slide needs one passcode and its zone.")?;
        }
        if of(&["pair"]) {
            require(page.zone == DeckSnapshot::SECTION_MAIN, || "Count pairs from the Main Deck.")?;
            self.opening_pair(cards, page.hand.unwrap_or(5))?;
        } else {
            require(page.hand.is_none(), || "Only a pair slide takes a hand size.")?;
        }
        self.check_payment(page)?;
        require(!kotlin::is_blank(&page.title) || of(&["card", "slot"]), || "Give this slide a title.")?;
        require(
            page.image.is_empty() || of(&["cover", "picture", "link"]),
            || "Use a cover, link or picture layout for an image.",
        )?;
        require(page.emblem.is_empty() || of(&["cover"]), || "Use the emblem on a cover.")?;
        require(
            page.companion.is_empty() || of(&["cover"]) && !page.image.is_empty(),
            || "A second figure needs a cover image.",
        )?;
        require(page.pictures().all(|key| image_key(key)), || "Invalid image key.")
    }

    /// What `checkPage` asks of a total and a target.
    fn check_payment(&self, page: &ProfilePage) -> Result<(), String> {
        let prior = page.prior.as_ref();
        match page.layout.as_str() {
            "totals" => {
                let target = page.target.unwrap_or(0);
                let pays = page.total.is_none() && prior.is_none() && !self.counts_against(target).is_empty();
                require(pays, || "Choose a Level or Rank with a payable total in this Extra Deck.")
            }
            layout @ ("cannons" | "slot" | "resolution") => {
                let t = page.total.ok_or("Give the card count.")?;
                let m = page.target.ok_or("Give the opposing Level or Rank.")?;
                if layout == "slot" {
                    let uses = page.zone == DeckSnapshot::SECTION_EXTRA
                        && prior.is_none()
                        && self.example(t, m, None, page.cards.first().copied()).is_some();
                    require(uses, || "This example must use the selected Extra Deck card in a fresh payment.")?;
                }
                require(self.example(t, m, prior, None).is_some(), || {
                    if prior.is_none() {
                        format!("This Extra Deck cannot pay {t} against {m} using a fresh pair and a Fusion.")
                    } else {
                        format!(
                            "This Extra Deck cannot banish a fresh triple and return the earlier Xyz at {t} against {m}."
                        )
                    }
                })
            }
            _ => require(
                page.total.is_none() && page.target.is_none() && prior.is_none(),
                || "Only a Cannons slide takes a total and target.",
            ),
        }
    }

    /// `make(page, camera, images)`: one page as a slide, `images` a picture's key to the file it is kept in.
    ///
    /// # Errors
    ///
    /// Why it cannot be made, in Kotlin's words.
    pub fn make(
        &self,
        page: &ProfilePage,
        camera: &WebcamZone,
        images: &Map<String, String>,
        random: &mut Random,
    ) -> Result<Slide, String> {
        self.check_page(page)?;
        for key in page.pictures() {
            let given = get(images, key).is_some_and(|kept| !kotlin::is_blank(kept));
            require(given, || format!("Supply {key} in the artwork folder."))?;
        }
        editorial_slides::make(self, page, camera, images, random)
    }

    /// `compile(plan, id, now, images)`: the outline as a presentation of ordinary slides.
    ///
    /// # Errors
    ///
    /// The first thing wrong, a page's with its number.
    pub fn compile(
        &self,
        plan: &ProfilePlan,
        id: &str,
        now: i64,
        images: &Map<String, String>,
        random: &mut Random,
    ) -> Result<Presentation, String> {
        let ours = plan.format == FORMAT && plan.deck_id == self.deck.deck_id.as_deref().unwrap_or_default();
        require(ours, || "This outline belongs to a different deck.")?;
        require(
            (1..=500).contains(&plan.pages.len()) && !kotlin::is_blank(&plan.name),
            || "Name the profile and give it 1 to 500 slides.",
        )?;
        require(
            plan.list_stamp.is_empty() || plan.list_stamp == self.list_stamp,
            || "The Main, Extra or Side Deck changed. Check the list before importing.",
        )?;
        for (key, stamp) in &plan.chapters.0 {
            require(get(&self.stamps, key) == Some(stamp), || {
                let title = self.chapter(key).map_or(key, |c| &c.title);
                format!("The guide changed at \u{201c}{title}\u{201d}. Check the source.")
            })?;
        }
        let on = plan.camera != OFF;
        let known = WebcamZone::PRESETS.contains(&plan.camera.as_str()) && plan.camera != WebcamZone::CUSTOM;
        require(!on || known, || "Unknown camera position.")?;
        let theme =
            themes::named(&plan.theme).ok_or_else(|| format!("Unknown theme \u{201c}{}\u{201d}.", plan.theme))?;
        let camera = WebcamZone {
            enabled: on,
            preset: if on { plan.camera.clone() } else { WebcamZone::BOTTOM_RIGHT.to_string() },
            shape: WebcamZone::SHAPE_RECT.to_string(),
            fill: WebcamZone::FILL_NONE.to_string(),
            border_width: 0.0,
            ..WebcamZone::new()
        };
        let mut section = String::new();
        let mut slides = Vec::with_capacity(plan.pages.len());
        for (n, page) in (1..).zip(&plan.pages) {
            // A section is named where it begins, and not again while it runs.
            let marker = kotlin::trim(&page.section);
            let starts = !marker.is_empty() && marker != section;
            if starts {
                section = marker.to_string();
            }
            let page = ProfilePage { section: if starts { marker.to_string() } else { String::new() }, ..page.clone() };
            slides.push(self.make(&page, &camera, images, random).map_err(|why| format!("Slide {n}. {why}"))?);
        }
        let p = Presentation {
            created_at: now,
            updated_at: now,
            style: Presentation::STYLE_SLIDES.to_string(),
            deck: Some(self.deck.clone()),
            theme: theme.id,
            webcam: camera,
            slides,
            creator: plan.creator.clone(),
            profile: Some(self.origin(plan.complete)),
            ..Presentation::new(id, plan.name.as_str())
        };
        if plan.complete {
            let named = |(zone, id): &(&str, i32)| {
                format!("{} / {}", zone_name(zone), self.name(*id).map_or_else(|| id.to_string(), String::from))
            };
            let missing: Vec<String> = profile_review::uncovered(&p).iter().map(named).collect();
            require(missing.is_empty(), || format!("No card slide for {}.", missing.join(", ")))?;
        }
        Ok(p)
    }

    /// Which of the three piles hold a card, in [`ZONES`]' order.
    pub(crate) fn zones_of(&self, id: i32) -> Vec<&'static str> {
        ZONES.into_iter().filter(|zone| self.deck.section(zone).contains(&id)).collect()
    }
}

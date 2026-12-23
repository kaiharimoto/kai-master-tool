//! `core/present/EditorialSlides.kt`: a page of a deck profile laid out as ordinary slide elements on a 16 by 9 canvas,
//! the lower end of its last three columns left to the camera; for a camera elsewhere the same page fits the clear band.
//!
//! Parity lane: `profile-slides`.

use crate::kotlin::{self, random::Random};
use crate::kotlinx::Map;
use crate::layout::{float, min};
use crate::present::present_model::{Anim, DeckSnapshot, Element, Para, Presentation, RunStyle, Slide, Transition};
use crate::present::profile_examples::CannonsExample;
use crate::present::profile_plan::{
    ProfileInputs, ProfilePage, ProfilePoint, ProfileSource, ZONES, profile_facts, require, zone_name,
};
use crate::present::slide_layouts::present_ids;
use crate::present::stage::webcam_layout::{self, Box, WebcamZone};
use crate::present::{copies_of, distinct, get, not_blank, picture_detail, size};

/// `layouts`.
pub const LAYOUTS: [&str; 16] = [
    "cover",
    "card",
    "row",
    "index",
    "sequence",
    "metric",
    "spread",
    "cannons",
    "picture",
    "side",
    "group",
    "link",
    "pair",
    "totals",
    "slot",
    "resolution",
];

/// A card's width over its height, as each layout writes it.
const CARD: f32 = 0.684;
/// The text's width across the canvas.
const GRID: f32 = 1740.0;
/// The left margin.
const EDGE: f32 = 90.0;
/// The room between columns whose text runs close.
const GUTTER: f32 = 44.0;

/// `make(data, page, webcam, images)`, for a page `checkPage` let by.
pub(crate) fn make<'a>(
    data: &'a ProfileInputs<'_>,
    page: &'a ProfilePage,
    webcam: &WebcamZone,
    images: &Map<String, String>,
    random: &mut Random,
) -> Result<Slide, String> {
    let given = |key: &String| get(images, key).map(String::as_str);
    let own = || -> &'a str { page.cards.first().and_then(|id| data.name(*id)).unwrap_or_default() };
    let title = not_blank(&page.title).unwrap_or_else(own);
    let zone = webcam_layout::zone(webcam, Slide::CAMERA_DEFAULT, None);
    let corner = zone.as_ref().is_none_or(|z| z.x >= 1360.0 && z.y >= 750.0);
    let wide = 16.0 / 9.0;
    let bounds = if corner {
        Box::canvas()
    } else {
        webcam_layout::stage(zone.as_ref(), Some(wide), &Box::canvas()).fitted(wide)
    };
    let scale = bounds.w / Presentation::WIDTH;
    let mut art = Art { data, page, title, bounds, scale, random, elements: Vec::new(), step: 0, has_track: false };
    match page.layout.as_str() {
        "cover" => art.cover(given(&page.image), given(&page.emblem), given(&page.companion)),
        "group" => art.group(),
        "link" => art.link(given(&page.image)),
        "card" => art.focus(),
        "slot" => art.slot()?,
        "totals" => art.totals(),
        "row" => art.row()?,
        "index" => art.index()?,
        "sequence" => art.sequence()?,
        "metric" => art.metric()?,
        "pair" => art.pair()?,
        "spread" => art.spread()?,
        "cannons" => art.cannons(),
        "resolution" => art.resolution(),
        "picture" => art.picture(given(&page.image).ok_or("A picture slide needs an image.")?),
        "side" => art.side()?,
        _ => {}
    }
    let elements = art.elements;
    let about = page.layout == "card" || page.layout == "slot";
    let focus = match page.cards[..] {
        [one] if about => Some(one),
        _ => None,
    };
    let cited = data.stamps.0.iter().filter(|(id, _)| page.chapters.contains(id));
    let slide = Slide {
        title: title.replace('\n', " "),
        notes: page.notes.clone(),
        section: not_blank(&page.section).map(String::from),
        transition: Transition { duration_ms: 180, ..Transition::new() },
        source: Some(ProfileSource {
            chapters: page.chapters.clone(),
            topic: page.topic.clone(),
            credit: page.credit.clone(),
            zone: page.zone.clone(),
            focus,
            copies: focus.map(|n| copies_of(data.deck.section(&page.zone), n)),
            total: page.total,
            target: page.target,
            kind: page.layout.clone(),
            chapter_stamps: Map(cited.cloned().collect()),
            prior: page.prior.clone(),
            facts_stamp: profile_facts(&elements, &page.layout),
        }),
        elements,
        ..Slide::new(present_ids::next("s", random))
    };
    if page.crop.is_empty() {
        return Ok(slide);
    }
    let Some(picture) = slide.elements.iter().find(|e| e.kind == Element::IMAGE).map(|e| e.id.clone()) else {
        return Ok(slide);
    };
    picture_detail::reframe(&slide, &picture, &page.crop, page.reveal, random)
}

/// How words are set.
#[derive(Clone, Copy)]
struct Set {
    size: f32,
    medium: bool,
    quiet: bool,
    role: &'static str,
    centred: bool,
}

fn set(size: f32) -> Set {
    Set { size, medium: false, quiet: false, role: Element::ROLE_BODY, centred: false }
}

impl Set {
    fn medium(self) -> Self {
        self.medium_if(true)
    }

    fn medium_if(self, medium: bool) -> Self {
        Self { medium, ..self }
    }

    fn quiet(self) -> Self {
        self.quiet_if(true)
    }

    fn quiet_if(self, quiet: bool) -> Self {
        Self { quiet, ..self }
    }

    fn role(self, role: &'static str) -> Self {
        Self { role, ..self }
    }

    fn centred(self) -> Self {
        Self { centred: true, ..self }
    }
}

/// A box on the 1920 by 1080 page: left, top, width, height.
type At = [f32; 4];

struct Art<'a, 'i, 'r> {
    data: &'a ProfileInputs<'i>,
    page: &'a ProfilePage,
    title: &'a str,
    bounds: Box,
    scale: f32,
    random: &'r mut Random,
    elements: Vec<Element>,
    step: i32,
    has_track: bool,
}

impl<'i> Art<'_, 'i, '_> {
    fn build(&mut self) {
        if self.page.reveal {
            self.step += 1;
            self.has_track = false;
        }
    }

    fn place(&mut self, kind: &str, name: &str, [x, y, w, h]: At, with: impl FnOnce(&mut Element)) {
        let id = present_ids::next("e", self.random);
        let (b, scale) = (&self.bounds, self.scale);
        let mut e = Element::placed(id, kind, b.x + x * scale, b.y + y * scale, w * scale, h * scale);
        e.name = name.to_string();
        with(&mut e);
        if self.step > 0 {
            e.animations = vec![Anim {
                trigger: if self.has_track { Anim::WITH_PREVIOUS } else { Anim::ON_CLICK }.to_string(),
                order: size(self.elements.len()),
                duration_ms: 180,
                ..Anim::new(present_ids::next("a", self.random))
            }];
        }
        self.has_track = true;
        self.elements.push(e);
    }

    fn text(&mut self, name: &str, words: &str, at: At, how: Set) {
        // An empty answer is still an editable slot. Prompts never become slide content.
        let answer = name == "Explanation" && (self.page.layout == "card" || self.page.layout == "slot");
        if kotlin::is_blank(words) && !answer {
            return;
        }
        let size = how.size;
        let tracking = if size >= 80.0 {
            -0.045
        } else if size >= 50.0 {
            -0.032
        } else {
            -0.016
        };
        let style = RunStyle {
            size: Some(size * self.scale),
            weight: Some(if how.medium { 500 } else { 400 }),
            color: Some(if how.quiet { "@muted" } else { "@text" }.to_string()),
            tracking: Some(tracking),
            ..RunStyle::new()
        };
        let line_height = if size >= 76.0 {
            1.06
        } else if size >= 48.0 {
            1.14
        } else {
            1.24
        };
        let align = if how.centred { Para::ALIGN_CENTER } else { Para::ALIGN_LEFT };
        let para = |line: &str| Para { line_height, ..Para::of(line, style.clone(), align) };
        let paras = kotlin::lines(words).into_iter().map(para).collect();
        self.place(Element::TEXT, name, at, |e| {
            e.role = how.role.to_string();
            e.paras = paras;
        });
    }

    fn cards(&mut self, ids: &[i32], at: At, name: &str) {
        if ids.is_empty() {
            return;
        }
        let kind = if ids.len() == 1 { Element::CARD } else { Element::CARDS };
        self.place(kind, name, at, |e| e.cards = ids.to_vec());
    }

    fn image(&mut self, key: &str, at: At, name: &str) {
        self.place(Element::IMAGE, name, at, |e| {
            e.media = Some(key.to_string());
            e.image_fit = Element::FIT_CONTAIN.to_string();
        });
    }

    fn header(&mut self) {
        let small = set(32.0).quiet().role(Element::ROLE_CAPTION);
        self.text("Section", &self.page.label, [EDGE, 60.0, GRID, 48.0], small);
        self.text("Title", self.title, [EDGE, 130.0, GRID, 106.0], set(80.0).medium().role(Element::ROLE_TITLE));
    }

    fn footer(&mut self) {
        if !kotlin::is_blank(&self.page.body) {
            self.build();
        }
        self.closing();
    }

    fn closing(&mut self) {
        self.text("Explanation", &self.page.body, [EDGE, 781.0, 1220.0, 145.0], set(48.0));
        self.text("Detail", &self.page.aside, [EDGE, 947.0, 1220.0, 88.0], set(33.0).quiet());
    }

    /// `data.card(id)!!.name`, for a card `checkPage` found.
    fn printed(&self, id: i32) -> &'i str {
        self.data.name(id).unwrap_or_default()
    }

    fn cover(&mut self, key: Option<&str>, emblem: Option<&str>, companion: Option<&str>) {
        let page = self.page;
        match (key, companion) {
            (Some(key), None) => self.image(key, [934.0, 12.0, 957.0, 724.0], "Artwork"),
            (Some(key), Some(second)) => {
                self.image(key, [954.0, 43.0, 584.0, 690.0], "Artwork");
                self.image(second, [1388.0, 185.0, 506.0, 546.0], "Second figure");
            }
            (None, _) => self.cards(&page.cards, [979.0, 115.0, 839.0, 596.0], "Cards"),
        }
        let left = if emblem.is_some() { 341.0 } else { EDGE };
        if let Some(emblem) = emblem {
            self.image(emblem, [EDGE, 336.0, 213.0, 194.0], "Emblem");
        }
        self.text("Byline", &page.label, [left, 201.0, 942.0 - left, 72.0], set(38.0).quiet());
        let large = set(if emblem.is_some() { 98.0 } else { 108.0 }).medium_if(emblem.is_none());
        self.text("Title", self.title, [left, 314.0, 948.0 - left, 279.0], large.role(Element::ROLE_TITLE));
        let under = set(45.0).role(Element::ROLE_SUBTITLE);
        self.text("Subtitle", &page.body, [left, 646.0, 940.0 - left, 198.0], under);
        self.text("Address", &page.aside, [left, 902.0, 944.0 - left, 78.0], set(39.0));
    }

    fn link(&mut self, key: Option<&str>) {
        let page = self.page;
        // Both the code and an address that can be read stand above the camera.
        if let Some(key) = key {
            self.image(key, [83.0, 68.0, 686.0, 950.0], "Artwork");
        }
        let (x, width) = if key.is_none() { (EDGE, 1080.0) } else { (840.0, 962.0) };
        let caption = set(38.0).quiet().role(Element::ROLE_CAPTION);
        self.text("Section", &page.label, [x, 107.0, width, 64.0], caption);
        self.text("Title", self.title, [x, 208.0, width, 236.0], set(91.0).medium().role(Element::ROLE_TITLE));
        self.text("Explanation", &page.body, [x, 466.0, width, 249.0], set(44.0));
        let short = page.address.strip_prefix("https://").unwrap_or(&page.address);
        let short = short.strip_suffix('/').unwrap_or(short);
        let code = |e: &mut Element| e.qr = Some(page.address.clone());
        if key.is_some() {
            self.place(Element::QR, "Guide link", [814.0, 731.0, 296.0, 296.0], code);
            self.text("Link", short, [1126.0, 816.0, 240.0, 131.0], set(36.0));
            self.text("Detail", &page.aside, [1126.0, 946.0, 240.0, 82.0], set(29.0).quiet());
        } else {
            self.place(Element::QR, "Guide link", [1180.0, 92.0, 639.0, 639.0], code);
            self.text("Link", short, [EDGE, 764.0, 1144.0, 113.0], set(72.0).medium());
            self.text("Detail", &page.aside, [EDGE, 921.0, 1195.0, 97.0], set(35.0).quiet());
        }
    }

    fn focus(&mut self) {
        let (page, id) = (self.page, self.page.cards[0]);
        let pile = self.data.deck.section(&page.zone);
        let (copies, held) = (copies_of(pile, id), pile.len());
        self.cards(&[id], [EDGE, 90.0, 607.0, 892.0], self.printed(id));
        self.text("Group", &page.label, [786.0, 92.0, 1036.0, 62.0], set(34.0).quiet());
        self.text("Title", self.title, [786.0, 179.0, 1044.0, 183.0], set(76.0).medium().role(Element::ROLE_TITLE));
        self.text("Explanation", &page.body, [786.0, 404.0, 1004.0, 278.0], set(50.0));
        self.build();
        self.text("Copies", &copies.to_string(), [783.0, 769.0, 144.0, 184.0], set(150.0).medium());
        let room = if page.partner.is_none() { 396.0 } else { 258.0 };
        self.text("Deck zone", zone_name(&page.zone), [929.0, 797.0, room, 68.0], set(40.0).medium());
        let of = format!("of {held}");
        let detail = not_blank(&page.aside).unwrap_or(&of);
        self.text("Ratio detail", detail, [929.0, 870.0, room, 129.0], set(32.0).quiet());
        if let Some(partner) = page.partner {
            self.cards(&[partner], [1198.0, 766.0, 145.0, 214.0], self.printed(partner));
        }
    }

    /// Distinct prints over their counts across one grid.
    fn group(&mut self) {
        self.header();
        let page = self.page;
        let cell = (GRID + 24.0) / float(size(page.cards.len()));
        let w = min(cell - 24.0, 240.0);
        for (i, id) in (0..).zip(&page.cards) {
            let x = EDGE + float(i) * cell;
            let copies = copies_of(self.data.deck.section(&page.zone), *id);
            let name = self.printed(*id);
            let caption = page.points.get(crate::present::at(i)).map_or(name, |p| p.title.as_str());
            self.cards(&[*id], [x, 256.0, w, w / 0.685], name);
            self.text("Copies", &copies.to_string(), [x, 626.0, 53.0, 80.0], set(52.0).medium());
            self.text("Print", caption, [x + 53.0, 632.0, cell - 74.0, 136.0], set(32.0));
        }
        self.footer();
    }

    fn row(&mut self) -> Result<(), String> {
        require((1..=8).contains(&self.page.cards.len()), || "Use 1 to 8 cards in a row.")?;
        self.header();
        self.cards(&self.page.cards, [EDGE, 271.0, GRID, 448.0], "Cards");
        self.footer();
        Ok(())
    }

    fn index(&mut self) -> Result<(), String> {
        let points = &self.page.points;
        require((1..=6).contains(&points.len()), || "Use 1 to 6 entries in an index.")?;
        self.header();
        let high = points.len() > 4;
        let line = min(152.0, (if high { 690.0 } else { 476.0 }) / float(size(points.len())));
        for (i, entry) in (0..).zip(points) {
            if i > 0 {
                self.build();
            }
            let top = 270.0 + float(i) * line;
            let number = format!("{:02}", i + 1);
            let number = not_blank(&entry.value).unwrap_or(&number);
            let held = entry.card.is_some();
            let across = if held { 175.0 } else { 231.0 };
            self.text("Number", number, [EDGE, top, across, line - 8.0], set(53.0).medium());
            let width = if high {
                891.0
            } else if held {
                1038.0
            } else {
                1490.0
            };
            if let Some(card) = entry.card {
                self.cards(&[card], [288.0, top, 78.0, line - 12.0], "Cards");
            }
            let left = if held { 394.0 } else { 337.0 };
            self.text("Entry", &entry.title, [left, top, width * 0.46 - 22.0, line - 8.0], set(44.0).medium());
            let room = if high {
                515.0
            } else if held {
                898.0
            } else {
                790.0
            };
            let at = [left + width * 0.46, top + 3.0, room, line - 8.0];
            self.text("Meaning", &entry.detail, at, set(38.0).quiet());
        }
        if !high {
            self.text("Detail", &self.page.aside, [EDGE, 918.0, 1190.0, 94.0], set(34.0).quiet());
        }
        Ok(())
    }

    fn sequence(&mut self) -> Result<(), String> {
        let points = &self.page.points;
        require((2..=4).contains(&points.len()), || "Use 2 to 4 steps or comparisons.")?;
        self.header();
        let cell = (GRID + GUTTER) / float(size(points.len()));
        let value = set(if points.iter().any(|p| p.card.is_some()) { 82.0 } else { 112.0 }).medium();
        for (i, entry) in (0..).zip(points) {
            if i > 0 {
                self.build();
            }
            let left = EDGE + float(i) * cell;
            let width = cell - GUTTER;
            if let Some(card) = entry.card {
                self.cards(&[card], [left, 273.0, 172.0, 253.0], &entry.title);
            }
            let gutter = if entry.card.is_some() { 198.0 } else { 0.0 };
            self.text("Value", &entry.value, [left + gutter, 328.0, width - gutter, 160.0], value);
            self.text("Step", &entry.title, [left, 551.0, width, 64.0], set(48.0).medium());
            self.text("Explanation", &entry.detail, [left, 627.0, width, 103.0], set(36.0).quiet());
        }
        self.footer();
        Ok(())
    }

    fn metric(&mut self) -> Result<(), String> {
        let page = self.page;
        self.header();
        require(!kotlin::is_blank(&page.metric), || "Give the figure a value.")?;
        self.text("Figure", &page.metric, [75.0, 302.0, 930.0, 285.0], set(232.0).medium());
        self.cards(&page.cards, [1052.0, 284.0, 769.0, 408.0], "Cards");
        self.text("Definition", &page.body, [EDGE, 617.0, 950.0, 232.0], set(51.0));
        self.text("Detail", &page.aside, [EDGE, 908.0, 1224.0, 112.0], set(36.0).quiet());
        Ok(())
    }

    fn pair(&mut self) -> Result<(), String> {
        self.header();
        let (first, partners) = self.page.cards.split_at(1);
        let hand = self.data.opening_pair(&self.page.cards, self.page.hand.unwrap_or(5))?;
        self.text("Figure", &hand.percent, [77.0, 273.0, 723.0, 277.0], set(211.0).medium());
        let of = format!("First {} of {}", hand.hand, hand.deck_size);
        self.text("Hand", &of, [EDGE, 561.0, 725.0, 93.0], set(50.0).quiet());
        self.cards(first, [843.0, 264.0, 223.0, 324.0], "First card");
        let word = |n: i32| if n == 1 { "copy" } else { "copies" };
        let copies = format!("{} {}", hand.first, word(hand.first));
        self.text("Copies", &copies, [825.0, 617.0, 256.0, 78.0], set(37.0).centred());
        self.text("Together", "+", [1121.0, 349.0, 95.0, 133.0], set(92.0).quiet());
        self.cards(partners, [1250.0, 264.0, 580.0, 324.0], "Partners");
        let any = if partners.len() == 1 { "" } else { "Any of " };
        let count = format!("{any}{} {}", hand.second, word(hand.second));
        self.text("Pool", &count, [1250.0, 617.0, 580.0, 78.0], set(37.0).centred());
        self.closing();
        Ok(())
    }

    fn picture(&mut self, key: &str) {
        self.header();
        self.image(key, [EDGE, 271.0, 1018.0, 718.0], "Artwork");
        self.text("Explanation", &self.page.body, [1180.0, 279.0, 634.0, 295.0], set(47.0));
        self.text("Detail", &self.page.aside, [1180.0, 598.0, 634.0, 120.0], set(33.0).quiet());
    }

    /// One pile, each copy a card of its own.
    fn spread(&mut self) -> Result<(), String> {
        let (page, deck) = (self.page, &self.data.deck);
        require(ZONES.contains(&page.zone.as_str()), || "Pick a zone for the deck spread.")?;
        let ids = deck.section(&page.zone);
        require((1..=100).contains(&ids.len()), || "Pick a nonempty pile with up to 100 cards.")?;
        self.header();
        let in_order = |ids: &[i32]| {
            let mut ids = ids.to_vec();
            ids.sort_unstable();
            ids
        };
        let fitted = page.zone == DeckSnapshot::SECTION_MAIN && in_order(&deck.fitted) == in_order(ids);
        let ordered: &[i32] = if fitted { &deck.fitted } else { ids };
        let n = size(ids.len());
        // The columns that leave a card widest, the fewest of those that tie.
        let mut best = (1, 0.0);
        for columns in 1..=n.min(16) {
            let rows = (n + columns - 1) / columns;
            let w = min(1228.0 / float(columns), 724.0 / float(rows) * CARD);
            if w > best.1 {
                best = (columns, w);
            }
        }
        let (columns, w) = best;
        for (i, code) in (0..).zip(ordered) {
            let x = EDGE + float(i % columns) * w;
            let y = 273.0 + float(i / columns) * (w / CARD);
            let number = code.to_string();
            let name = self.data.name(*code).unwrap_or(&number);
            self.cards(&[*code], [x, y, w - 3.0, (w - 3.0) / CARD], name);
        }
        self.text("Count", &n.to_string(), [1386.0, 253.0, 426.0, 179.0], set(146.0).medium());
        self.text("Pile", zone_name(&page.zone), [1394.0, 442.0, 425.0, 73.0], set(44.0).medium());
        self.text("Detail", &page.body, [1394.0, 524.0, 425.0, 210.0], set(36.0).quiet());
        Ok(())
    }

    /// The payment `checkPage` found, with its total and its target.
    fn payment(&self, focus: Option<i32>) -> Option<(i32, i32, CannonsExample)> {
        let (n, t) = (self.page.total?, self.page.target?);
        Some((n, t, self.data.example(n, t, self.page.prior.as_ref(), focus)?))
    }

    /// Each print keeps its place; the next click shows which two go back.
    fn resolution(&mut self) {
        let Some((n, t, paid)) = self.payment(None) else { return };
        let CannonsExample { rank: r, level: f, return_rank: back, .. } = paid;
        let mut prints = paid.pair.clone();
        prints.push(paid.fusion);
        prints.extend(paid.spare);
        let cell = (GRID + GUTTER) / float(size(prints.len()));
        self.header();
        for (i, id) in (0..).zip(&prints) {
            let x = EDGE + float(i) * cell;
            let name = if i == 3 { "Earlier Xyz" } else { "Banish" };
            self.cards(&[*id], [x, 267.0, 211.0, 307.0], name);
            let line = match i {
                2 => format!("Level {f}"),
                3 => format!("Earlier Rank {back}"),
                _ => format!("Rank {r}"),
            };
            self.text("Print value", &line, [x, 598.0, cell - 40.0, 62.0], set(46.0).medium());
        }
        let banish = format!("Banish    {r} + {r} + {f} = {n}");
        self.text("Banish", &banish, [EDGE, 792.0, 610.0, 105.0], set(50.0).medium());
        self.build();
        for i in 0..size(prints.len()) {
            let returns = i == 2 || i == if paid.spare.is_none() { 0 } else { 3 };
            let words = if returns { "Back to Extra Deck" } else { "Stays banished" };
            let at = [EDGE + float(i) * cell, 665.0, cell - 36.0, 73.0];
            self.text("Destination", words, at, set(39.0).quiet_if(!returns).medium_if(returns));
        }
        let comes = format!("Return    {back} + {f} = {t}");
        self.text("Return", &comes, [701.0, 792.0, 610.0, 105.0], set(50.0).medium());
        self.text("Detail", &self.page.body, [EDGE, 923.0, 1228.0, 98.0], set(35.0).quiet());
    }

    fn cannons(&mut self) {
        let Some((n, t, paid)) = self.payment(None) else { return };
        if let Some(prior) = &self.page.prior {
            return self.second((n, t), prior.total, &paid);
        }
        let (r, f) = (paid.rank, paid.level);
        self.header();
        self.text("Total", &format!("{n} cards"), [EDGE, 289.0, 501.0, 112.0], set(84.0).medium());
        self.text("Count", "Hands and fields", [EDGE, 400.0, 575.0, 76.0], set(38.0).quiet());
        self.text("Opposing monster", &t.to_string(), [EDGE, 501.0, 485.0, 122.0], set(96.0).medium());
        self.text("Level or Rank", "Opposing Level or Rank", [EDGE, 625.0, 566.0, 83.0], set(38.0).quiet());
        self.build();
        let rank = format!("{n} \u{2212} {t} = {r}");
        self.text("Find the Rank", &rank, [701.0, 285.0, 607.0, 106.0], set(82.0).medium());
        self.text("Rank pair", &format!("Rank {r} pair"), [701.0, 395.0, 598.0, 77.0], set(38.0).quiet());
        self.cards(&paid.pair, [1376.0, 271.0, 308.0, 207.0], "Xyz pair");
        self.build();
        let level = format!("{t} \u{2212} {r} = {f}");
        self.text("Find the Level", &level, [701.0, 504.0, 608.0, 103.0], set(82.0).medium());
        self.text("Fusion", &format!("Level {f} Fusion"), [701.0, 614.0, 597.0, 76.0], set(38.0).quiet());
        self.cards(&[paid.fusion], [1376.0, 493.0, 142.0, 207.0], "Fusion");
        self.build();
        let banish = format!("Banish   {r} + {r} + {f} = {n}");
        self.text("Banish", &banish, [EDGE, 797.0, 627.0, 95.0], set(48.0).medium());
        let comes = format!("Return    {r} + {f} = {t}");
        self.text("Return", &comes, [701.0, 797.0, 610.0, 95.0], set(48.0).medium());
        self.text("Detail", &self.page.body, [EDGE, 923.0, 1228.0, 98.0], set(35.0).quiet());
    }

    fn second(&mut self, (n, t): (i32, i32), earlier: i32, paid: &CannonsExample) {
        let CannonsExample { rank, level, return_rank: back, .. } = *paid;
        let spare: Vec<i32> = paid.spare.into_iter().collect();
        self.header();
        self.text("Left over", "Still banished", [EDGE, 278.0, 522.0, 83.0], set(50.0).medium());
        self.cards(&spare, [EDGE, 377.0, 190.0, 279.0], "Earlier Xyz");
        self.text("Earlier payment", &format!("Rank {back}"), [311.0, 445.0, 319.0, 98.0], set(58.0));
        self.text("Earlier total", &format!("From {earlier} cards"), [311.0, 547.0, 309.0, 97.0], set(36.0).quiet());
        self.build();
        self.text("New payment", "Banish three more", [707.0, 278.0, 1078.0, 83.0], set(50.0).medium());
        let trio = [&paid.pair[..], &[paid.fusion]].concat();
        self.cards(&trio, [704.0, 377.0, 616.0, 279.0], "New Xyz pair and Fusion");
        self.text("New count", &format!("{rank} + {rank} + {level}"), [1407.0, 415.0, 414.0, 111.0], set(69.0));
        self.text("Total", &format!("{n} cards"), [1409.0, 535.0, 414.0, 105.0], set(46.0).quiet());
        self.build();
        let comes = format!("Return    {back} + {level} = {t}");
        self.text("Return", &comes, [EDGE, 775.0, 1217.0, 120.0], set(72.0).medium());
        self.text("Detail", &self.page.body, [EDGE, 916.0, 1220.0, 107.0], set(37.0).quiet());
    }

    /// A card of the Extra Deck beside a real, fresh payment that spends it.
    fn slot(&mut self) -> Result<(), String> {
        let (page, id) = (self.page, self.page.cards[0]);
        let Some((n, t, paid)) = self.payment(Some(id)) else { return Err("Required value was null.".to_string()) };
        let CannonsExample { rank: r, level: f, fusion, .. } = paid;
        let copies = copies_of(&self.data.deck.extra, id);
        self.cards(&[id], [EDGE, 80.0, 531.0, 779.0], self.printed(id));
        self.text("Copies", &copies.to_string(), [EDGE, 879.0, 123.0, 132.0], set(98.0).medium());
        self.text("Deck zone", "Extra Deck", [220.0, 894.0, 350.0, 55.0], set(40.0).medium());
        let slot = if id == fusion { format!("Level {f} Fusion") } else { format!("Rank {r} Xyz") };
        self.text("Slot", &slot, [220.0, 954.0, 373.0, 56.0], set(34.0).quiet());
        let left = 724.0;
        self.text("Section", &page.label, [left, 78.0, 1098.0, 56.0], set(33.0).quiet());
        self.text("Title", self.title, [left, 157.0, 1108.0, 168.0], set(72.0).medium().role(Element::ROLE_TITLE));
        self.text("Explanation", &page.body, [left, 365.0, 1098.0, 193.0], set(45.0));
        self.build();
        let width = 148.0;
        for (i, print) in (0..).zip(paid.pair.iter().copied().chain([fusion])) {
            let x = left + 228.0 * float(i);
            self.cards(&[print], [x, 568.0, width, 216.0], if i == 2 { "Fusion" } else { "Xyz" });
            let value = if i == 2 { format!("Level {f}") } else { format!("Rank {r}") };
            let how = set(37.0).medium_if(print == id).centred();
            self.text("Payment", &value, [x, 799.0, width, 63.0], how);
            if i < 2 {
                self.text("Plus", "+", [x + 155.0, 625.0, 66.0, 100.0], set(56.0).quiet().centred());
            }
        }
        self.text("Total", &format!("=  {n} cards"), [1410.0, 610.0, 420.0, 107.0], set(66.0).medium());
        let comes = format!("Return    {r} + {f} = {t}");
        self.text("Return", &comes, [left, 890.0, 620.0, 110.0], set(54.0).medium());
        Ok(())
    }

    /// One column a count, the gaps between the least and the most it can pay too.
    fn totals(&mut self) {
        let target = self.page.target.unwrap_or(0);
        let band = self.data.counts_against(target);
        self.header();
        let n = size(band.len());
        let compact = n > 6;
        let columns = if compact { (n + 1) / 2 } else { n };
        let cell = (GRID + 24.0) / float(columns);
        let w = min(cell - 24.0, 397.0);
        let ratio = if compact { 0.71 } else { 1.0 };
        for (i, (value, paid)) in (0..).zip(&band) {
            let x = EDGE + float(i % columns) * cell;
            let y = 264.0 + float(i / columns) * 239.0;
            let how = set(93.0 * ratio).medium().quiet_if(paid.is_none());
            self.text("Count", &value.to_string(), [x, y, w, 126.0 * ratio], how);
            if let Some(paid) = paid.as_ref().filter(|_| !compact) {
                let width = min(128.0, (cell - 56.0) / 3.0);
                let height = width / CARD;
                for (j, print) in (0..).zip(paid.pair.iter().copied().chain([paid.fusion])) {
                    let at = [x + float(j) * (width + 4.0), y + 143.0 + (195.0 - height) / 2.0, width, height];
                    self.cards(&[print], at, &format!("Payment at {value}"));
                }
            }
            let detail = if let Some(e) = paid {
                format!("{} + {} + {}", e.rank, e.rank, e.level)
            } else {
                let r = value - target;
                if self.data.cannons().ranks.iter().any(|(rank, _)| *rank == r) {
                    format!("No Level {} Fusion", target - r)
                } else {
                    format!("No Rank {r} pair")
                }
            };
            let at = [x, y + if compact { 96.0 } else { 375.0 }, w, 100.0];
            self.text("Payment", &detail, at, set(if compact { 34.0 } else { 40.0 }).quiet_if(paid.is_none()));
        }
        self.footer();
    }

    fn side(&mut self) -> Result<(), String> {
        let (incoming, deck) = (&self.page.cards, &self.data.deck);
        let leaving = |p: &ProfilePoint| p.card.ok_or("Each card leaving needs its passcode.");
        let outgoing = self.page.points.iter().map(leaving).collect::<Result<Vec<i32>, _>>()?;
        require(
            (1..=10).contains(&incoming.len()) && incoming.len() == outgoing.len(),
            || "Show an equal number in and out (1\u{2013}10).",
        )?;
        let fits = |ids: &[i32], pile: &[i32]| {
            distinct(ids.iter().copied()).into_iter().all(|id| copies_of(ids, id) <= copies_of(pile, id))
        };
        require(
            fits(incoming, &deck.side) && fits(&outgoing, &deck.main),
            || "The swap exceeds the available copies in the Main or Side Deck.",
        )?;
        self.header();
        self.text("Remove", "Out", [EDGE, 335.0, 202.0, 86.0], set(61.0).medium());
        self.cards(&outgoing, [314.0, 255.0, 1508.0, 220.0], "Out of Main");
        self.build();
        self.text("Add", "In", [EDGE, 580.0, 202.0, 86.0], set(61.0).medium());
        self.cards(incoming, [314.0, 505.0, 1508.0, 220.0], "Into Main");
        self.footer();
        Ok(())
    }
}

//! R7.2a's lanes, what the Decks page is worked out from, in the shapes `ParityLibrary.kt` wrote Kotlin's answers:
//! `deck-library`, `card-art`, `deck-versions` and `art-crop`. A float is its raw bits in hexadecimal.

use neue_core::ai::evidence::ledger;
use neue_core::deck::deck_versions::{self, DeckVersion, Saved};
use neue_core::layout::art_crop::{self, ArtWindow, CropBox, CropCorner, ViewFit};
use neue_core::layout::art_frame::ArtFrame;
use neue_core::library::deck_library::{self, deck_covers};
use neue_core::library::deck_tags;
use neue_core::model::card::{Card, CardId};
use neue_core::model::card_art;
use neue_core::model::deck::{Deck, DeckEntry};
use serde_json::{Value, json};

use crate::input::{field, flag, text};

fn list<'a>(input: &'a Value, key: &str) -> &'a [Value] {
    field(input, key).as_array().unwrap_or_else(|| panic!("{key:?} is not a list: {input}"))
}

fn texts<'a>(input: &'a Value, key: &str) -> Vec<&'a str> {
    list(input, key).iter().map(|v| v.as_str().unwrap_or_else(|| panic!("{v} is not text"))).collect()
}

fn whole(v: &Value) -> i32 {
    v.as_i64().and_then(|n| i32::try_from(n).ok()).unwrap_or_else(|| panic!("{v} is not an Int"))
}

fn ints(v: &Value) -> Vec<i32> {
    v.as_array().unwrap_or_else(|| panic!("{v} is not a list")).iter().map(whole).collect()
}

fn ids(v: &Value) -> Vec<CardId> {
    ints(v).into_iter().map(CardId).collect()
}

fn values(ids: &[CardId]) -> Vec<i32> {
    ids.iter().map(|id| id.0).collect()
}

fn card(v: &Value) -> Card {
    let own = |key: &str| field(v, key).as_str().map(String::from);
    Card {
        id: CardId(whole(field(v, "id"))),
        name: text(v, "name").to_string(),
        type_name: text(v, "type").to_string(),
        frame_type: text(v, "frame").to_string(),
        archetype: own("archetype"),
        alternate_ids: ids(field(v, "alts")),
        image_url: own("url"),
        image_url_small: own("small"),
        ..Card::default()
    }
}

fn pool(input: &Value) -> Vec<Card> {
    list(input, "pool").iter().map(card).collect()
}

fn find(pool: &[Card], id: CardId) -> Option<&Card> {
    pool.iter().find(|c| c.passcodes().contains(&id))
}

fn deck(v: &Value) -> Deck {
    Deck { main: ids(field(v, "main")), extra: ids(field(v, "extra")), side: ids(field(v, "side")) }
}

// ---- deck-library ----------------------------------------------------------------------------------------------------

fn one_deck(input: &Value) -> Value {
    let (pool, deck) = (pool(input), deck(field(input, "deck")));
    let known = |id| find(&pool, id);
    let tags = deck_tags::of(&deck, known);
    let found = |q: &str| {
        let m = deck_tags::search("Lantern Parade", &deck, &tags, q, known)?;
        Some(format!("{} {} {}", m.by_name, m.cards.join("|"), m.tags.join("|")))
    };
    let shown = |chosen: &Value| values(&deck_covers::shown(&ints(chosen), &deck));
    json!({
        "tags": tags,
        "unknown": deck_tags::of(&deck, |_| None),
        "shown": list(input, "chosen").iter().map(shown).collect::<Vec<_>>(),
        "found": texts(input, "queries").into_iter().map(found).collect::<Vec<_>>(),
    })
}

/// `deck-library`: the deck opened with, a deck's covers, its tags and whether it answers a search.
pub fn deck_library(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => json!([deck_tags::ARCHETYPE_FLOOR, deck_covers::MAX]),
        "starting" => {
            let entry = |row: &str| {
                let words: Vec<&str> = row.split(' ').collect();
                let when = |i: usize| words[i].parse().expect("a moment");
                DeckEntry {
                    id: words[0].to_string(),
                    name: "n".to_string(),
                    deck: Deck::default(),
                    created_at: when(2),
                    updated_at: when(1),
                    notes: String::new(),
                }
            };
            let decks: Vec<DeckEntry> = texts(input, "decks").into_iter().map(entry).collect();
            let asked = [None, Some("a"), Some("b"), Some("e"), Some("gone"), Some("")];
            json!(asked.map(|own| deck_library::starting_deck(&decks, own)).to_vec())
        }
        "toggle" => {
            let each = |c: &Value| [1, 2, 5, 9].map(|n| deck_covers::toggle(&ints(c), n));
            json!(list(input, "chosen").iter().flat_map(each).collect::<Vec<_>>())
        }
        "deck" => one_deck(input),
        other => panic!("no op {other:?}"),
    }
}

// ---- card-art --------------------------------------------------------------------------------------------------------

/// `card-art`: a card's alternate artworks and their addresses.
pub fn card_art(input: &Value) -> Value {
    match text(input, "op") {
        "card" => {
            let card = card(field(input, "card"));
            let asked: Vec<Option<CardId>> =
                list(input, "asked").iter().map(|v| (!v.is_null()).then(|| CardId(whole(v)))).collect();
            let steps = |a: &Option<CardId>| {
                let art = *a;
                [0, 1, -1, 2, 7, -8, i32::MAX, i32::MIN].map(|n| card_art::step(&card, art, n).0)
            };
            let shown = |a: &Option<CardId>| {
                let c = card_art::show(&card, *a);
                let url = |u: Option<String>| u.unwrap_or_else(|| "null".to_string());
                format!("{} {} {} {}", c.id.0, url(c.image_url), url(c.image_url_small), c.name)
            };
            json!({
                "arts": values(&card_art::arts(&card)),
                "step": asked.iter().flat_map(steps).collect::<Vec<_>>(),
                "show": asked.iter().map(shown).collect::<Vec<_>>(),
            })
        }
        "swap" => {
            let own = |u: &Value| card_art::swap(u.as_str(), CardId(7), CardId(900_000_009), "own/");
            json!(list(input, "urls").iter().map(own).collect::<Vec<_>>())
        }
        other => panic!("no op {other:?}"),
    }
}

// ---- deck-versions ---------------------------------------------------------------------------------------------------

fn versions(v: &Value) -> Vec<DeckVersion> {
    let read = |t: &Value| deck_versions::decode(t.as_str().expect("a file")).expect("a version");
    v.as_array().expect("versions").iter().map(read).collect()
}

fn written(v: &DeckVersion) -> String {
    deck_versions::encode(v).expect("a version writes")
}

fn next(input: &Value) -> Value {
    let (pool, deck, held) = (pool(input), deck(field(input, "deck")), versions(field(input, "versions")));
    let known = |id| find(&pool, id);
    let cards: Option<deck_versions::Cards<'_, '_>> = if flag(input, "known") { Some(&known) } else { None };
    let parent_deck = field(input, "parentDeck").as_str();
    let saved = Saved {
        deck_id: "d7",
        deck: &deck,
        name: "Named",
        at: 77,
        parent_deck,
        parent_print: parent_deck.map(|_| "p0"),
    };
    let made = deck_versions::next(&held, &saved, cards);
    let again = made.as_ref().map(|v| {
        let sideless = Deck { side: Vec::new(), ..deck.clone() };
        let later = Saved { deck: &sideless, name: "Later", at: 78, parent_deck: None, parent_print: None, ..saved };
        deck_versions::next(&[held.as_slice(), std::slice::from_ref(v)].concat(), &later, cards).is_none()
    });
    // A version read back is the deck it was made of.
    assert!(made.as_ref().is_none_or(|v| v.deck() == deck), "a version is not its deck");
    json!({ "made": made.as_ref().map(written), "again": again, "print": ledger::fingerprint(&deck, cards) })
}

/// `deck-versions`: a deck's versions, their files, their numbers and what changed between two.
pub fn deck_versions(input: &Value) -> Value {
    match text(input, "op") {
        "paths" => {
            let each = |id: &str| [deck_versions::dir(id), deck_versions::path(id, id)];
            let mut out: Vec<String> = texts(input, "ids").into_iter().flat_map(each).collect();
            out.extend([deck_versions::FOLDER, deck_versions::UNKNOWN].map(String::from));
            out.push(deck_versions::VERSION.to_string());
            json!(out)
        }
        "files" => {
            let read = |t: &str| deck_versions::decode(t).as_ref().map(written);
            json!(texts(input, "files").into_iter().map(read).collect::<Vec<_>>())
        }
        "numbered" => {
            let all = versions(field(input, "versions"));
            let order = deck_versions::numbered(&all).into_iter().map(|(n, v)| format!("{n} {}", v.print));
            let named = |p: &Value| deck_versions::name_of(p.as_str(), &all);
            let from = |v| deck_versions::changed_from(v, &all).map(|(n, v)| format!("{n} {}", v.print));
            json!({
                "order": order.collect::<Vec<_>>(),
                "names": list(input, "prints").iter().map(named).collect::<Vec<_>>(),
                "from": all.iter().map(from).collect::<Vec<_>>(),
            })
        }
        "next" => next(input),
        "changes" => {
            let pool = pool(input);
            let known = |id| find(&pool, id);
            let cards: Option<deck_versions::Cards<'_, '_>> = if flag(input, "known") { Some(&known) } else { None };
            let all = deck_versions::changes(&deck(field(input, "from")), &deck(field(input, "to")), cards);
            let name = |id: CardId| known(id).map_or_else(|| format!("#{}", id.0), |c| c.name.clone());
            let words = [0, 1, 2, 3, 4, 5, 6, usize::MAX].map(|most| deck_versions::words(&all, name, most));
            json!({
                "changes": all.iter().map(|c| format!("{} {} {}", c.section.name(), c.card.0, c.delta)).collect::<Vec<_>>(),
                "words": words.to_vec(),
            })
        }
        "lineage" => {
            let families = field(input, "families").as_object().expect("families");
            let of = |id: &str| families.get(id).map(versions).unwrap_or_default();
            let line = |id: &str| {
                let all = deck_versions::lineage(id, of);
                all.iter().map(|(d, p)| format!("{d}@{p}")).collect::<Vec<_>>().join(" ")
            };
            let mut out: Vec<String> = texts(input, "asked").into_iter().map(line).collect();
            out.push(format!("gone:{}", deck_versions::lineage("gone", of).len()));
            json!(out)
        }
        other => panic!("no op {other:?}"),
    }
}

// ---- art-crop --------------------------------------------------------------------------------------------------------

fn hex(x: f32) -> String {
    format!("{:08x}", x.to_bits())
}

fn line(xs: &[f32]) -> String {
    xs.iter().map(|x| hex(*x)).collect::<Vec<_>>().join(" ")
}

fn floats(text: &str) -> Vec<f32> {
    text.split(' ').map(|w| f32::from_bits(u32::from_str_radix(w, 16).expect("a float's bits"))).collect()
}

fn pair(text: &str) -> (f32, f32) {
    let xs = floats(text);
    (xs[0], xs[1])
}

fn pairs(input: &Value, key: &str) -> Vec<(f32, f32)> {
    texts(input, key).into_iter().map(pair).collect()
}

fn crop_box(text: &str) -> CropBox {
    let xs = floats(text);
    CropBox::new(xs[0], xs[1], xs[2], xs[3])
}

fn box_line(b: &CropBox) -> String {
    line(&[b.x, b.y, b.width, b.height])
}

fn window(frame: &str) -> ArtWindow {
    ArtWindow::of(&ArtFrame::of(frame).expect("a frame"))
}

fn cropped(input: &Value) -> Value {
    let image = pair(text(input, "image"));
    let aspect = floats(text(input, "aspect"))[0];
    let first = art_crop::initial(image, aspect);
    let windows = [None, Some("effect"), Some("link"), Some("effect_pendulum")].map(|f| f.map(window));
    let auto = |c: &Value| {
        let content = c.as_str().map(crop_box);
        windows.map(|w| box_line(&art_crop::auto(image, aspect, w.as_ref(), 813.0 / 1185.0, content.as_ref())))
    };
    let (by, at) = (pairs(input, "by"), pairs(input, "at"));
    let small = art_crop::scaled(&first, 0.5, (image.0 / 2.0, image.1 / 2.0), image);
    let moved = |of: &CropBox| by.iter().map(|d| box_line(&art_crop::moved(of, *d, image))).collect::<Vec<_>>();
    let scaled = texts(input, "factors")
        .into_iter()
        .zip(&at)
        .map(|(f, a)| box_line(&art_crop::scaled(&small, floats(f)[0], *a, image)));
    let small = &small;
    let resized = CropCorner::ENTRIES
        .into_iter()
        .flat_map(|c| at.iter().map(move |p| box_line(&art_crop::resized(small, c, *p, image))));
    json!({
        "initial": box_line(&first),
        "ends": line(&[first.right(), first.bottom()]),
        "auto": list(input, "contents").iter().flat_map(auto).collect::<Vec<_>>(),
        "moved": moved(&first),
        "small": box_line(small),
        "far": moved(small),
        "scaled": scaled.collect::<Vec<_>>(),
        "resized": resized.collect::<Vec<_>>(),
    })
}

fn margins(input: &Value) -> Value {
    let rows: Vec<Vec<char>> = text(input, "picture").split('|').map(|r| r.chars().collect()).collect();
    let inks = field(input, "inks");
    let ink = |c: char| field(inks, &c.to_string()).as_u64().and_then(|n| u32::try_from(n).ok()).expect("a colour");
    let at = |n: i32| usize::try_from(n).expect("inside the picture");
    let size = |n: usize| i32::try_from(n).expect("a small picture");
    let of = |(tolerance, step): (i32, usize)| {
        let pixel = |x: i32, y: i32| ink(rows[at(y)][at(x)]);
        art_crop::content_bounds((size(rows[0].len()), size(rows.len())), tolerance, step, pixel).as_ref().map(box_line)
    };
    json!([(24, 1), (0, 1), (255, 1), (24, 2), (24, 5)].map(of).to_vec())
}

/// `art-crop`: a picture cropped into a card's art window, and one without its plain margins.
pub fn art_crop(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => {
            let mut out = vec![hex(art_crop::MIN_WIDTH), hex(art_crop::CARD_TOLERANCE)];
            out.extend(CropCorner::ENTRIES.map(|c| c.name().to_string()));
            json!(out)
        }
        "window" => {
            let w = window(text(input, "frame"));
            let sizes = pairs(input, "sizes");
            let outline = |(a, b): &(f32, f32)| {
                w.outline(*a, *b).iter().map(|(x, y)| line(&[*x, *y])).collect::<Vec<_>>().join(" ")
            };
            json!({
                "window": line(&[w.left, w.top, w.right, w.bottom, w.corner_leg]),
                "aspect": sizes.iter().map(|(a, b)| hex(w.aspect(*a, *b))).collect::<Vec<_>>(),
                "outline": sizes.iter().map(outline).collect::<Vec<_>>(),
            })
        }
        "crop" => cropped(input),
        "fit" => {
            let fit = art_crop::fit(pair(text(input, "image")), pair(text(input, "view")));
            let of = crop_box(text(input, "box"));
            let points = pairs(input, "points");
            let image = |(x, y): &(f32, f32)| {
                let (a, b) = fit.to_image(*x, *y);
                line(&[a, b])
            };
            let near = |fit: &ViewFit, at, reach| art_crop::corner_at(&of, fit, at, reach).map(CropCorner::name);
            let plain = ViewFit { scale: 1.0, dx: 0.0, dy: 0.0 };
            let all = [0.0, 9_999.0].map(|r| near(&plain, (of.right(), of.bottom()), r));
            json!({
                "fit": line(&[fit.scale, fit.dx, fit.dy]),
                "image": points.iter().map(image).collect::<Vec<_>>(),
                "corner": points.iter().map(|p| near(&fit, *p, 8.0)).collect::<Vec<_>>(),
                "all": all.to_vec(),
            })
        }
        "bounds" => margins(input),
        other => panic!("no op {other:?}"),
    }
}

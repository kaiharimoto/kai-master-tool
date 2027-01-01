//! Decklist (`DecklistTab`): who is handing it in, the list as words for a registration and as our own sheet to print, and
//! what the sheet will say.

use neue_core::deck::untitled::in_a_file;
use neue_core::kotlin;
use neue_core::prep::decklist_sheet::{self, Content, Line};
use neue_core::prep::prep_plan;
use neue_core::stored::generated::{PrepDoc, PrepProfile};
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use super::{GOES, OPENS, PLAIN, PRIMARY, Prep, Sheet, plan, stands};
use crate::decklist_pdf;
use crate::menus::Ask;
use crate::pages::decks::open_deck;
use crate::parts::figures;
use crate::prep::Prep as Kept;
use crate::shell::{After, App, Dialog, Stands};
use crate::webs::{self, Webs};

const NAME: &str = "prep:in:player";
const GAME_ID: &str = "prep:in:game-id";
const COUNTRY: &str = "prep:in:country";
const COPY: &str = "prep:copy";
const PDF: &str = "prep:pdf";
const ALONE: &str = "prep:list-alone";
const CLOSE: &str = "prep:list-close";
/// What the list scrolls in, shown alone.
const LIST: &str = "scroll:dialog:prep:list";
const MEND: &str = "prep:mend-deck";

pub(super) fn kept(doc: &PrepDoc, name: &str) -> Option<String> {
    let p = &doc.profile;
    Some(match name {
        NAME => p.name.clone(),
        GAME_ID => p.card_game_id.clone(),
        COUNTRY => p.country.clone(),
        _ => return None,
    })
}

pub(super) fn wrote(app: &mut App, name: &str, said: &str) -> bool {
    if ![NAME, GAME_ID, COUNTRY].contains(&name) {
        return false;
    }
    app.with(|prep: &mut Kept, app| {
        let p = prep.doc().profile.clone();
        let said = said.to_string();
        let next = match name {
            NAME => PrepProfile { name: said, ..p },
            GAME_ID => PrepProfile { card_game_id: figures(&said, 12), ..p },
            _ => PrepProfile { country: said, ..p },
        };
        prep.set_profile(app, next);
    });
    true
}

/// What the sheet says of the event's deck.
fn content(app: &App) -> Option<Content> {
    let (prep, webs) = (app.held::<Kept>()?, app.held::<Webs>()?);
    let (event, _, mine) = stands(prep, webs)?;
    let mine = mine?;
    let find = |id| app.builder.cards.by_id(id);
    let deck = webs::deck_of(app, mine);
    Some(prep_plan::content(deck, &mine.entry.name, find, &prep.doc().profile, Some(event)))
}

pub(super) fn chose(app: &mut App, name: &str) -> bool {
    match name {
        COPY => {
            let Some(content) = content(app) else { return true };
            let text = decklist_sheet::plain_text(&content);
            app.asked.push(Ask::Copy { text, said: "The decklist is on the clipboard".to_string() });
        }
        PDF => {
            let Some(content) = content(app) else { return true };
            match decklist_pdf::write(&content) {
                Some(bytes) => {
                    let name = format!("{} \u{b7} decklist.pdf", in_a_file(&content.deck_name));
                    app.asked.push(Ask::KeepDocument { name, bytes, missing: 0 });
                }
                None => app.failed("The decklist could not be made"),
            }
        }
        ALONE => app.open_dialog(Alone),
        MEND => {
            let mine = app.held::<Kept>().zip(app.held::<Webs>()).and_then(|(prep, webs)| stands(prep, webs)?.2);
            if let Some(id) = mine.map(|deck| deck.entry.id.clone()) {
                open_deck(app, &id);
            }
        }
        _ => return false,
    }
    true
}

/// The list over the whole window, for a judge or an opponent to read.
struct Alone;

/// Whether the list is shown alone: the screen stays on while somebody reads it.
pub fn is_alone(app: &App) -> bool {
    app.dialog_is::<Alone>()
}

impl Dialog for Alone {
    fn title(&self, _app: &App) -> String {
        "Decklist".to_string()
    }

    fn stands(&self) -> Stands {
        Stands::Whole
    }

    fn body(&self, kit: &Kit, app: &App, room: i32) -> Option<Node> {
        let page = Prep::default();
        let sheet = Sheet::of(kit, app, &page)?;
        let pad = sheet.px(16.0);
        let close = kit.glyph("\u{d7}", false, false).pressing(Press::labelled(CLOSE, "Close"));
        let p = &sheet.prep.doc().profile;
        let who = [p.name.as_str(), p.card_game_id.as_str()].into_iter().filter(|w| !kotlin::is_blank(w));
        let who = kit.nu_text(
            &who.collect::<Vec<_>>().join(" \u{b7} "),
            Role::Text,
            kit.colors.ink,
            Some(2),
            TextAlign::Left,
        );
        let head = Node::row(sheet.px(8.0), Bias::CENTER, vec![who.weighted(1.0, true), close]);
        let head = head.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(2 * pad, 0, 0, 0)]);
        let list = preview(&sheet, &content(app)?, room - 2 * pad).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Named(LIST.to_string()),
            Modifier::VerticalScrolled(sheet.px(30.0), app.scrolled(LIST)),
            Modifier::Padding(pad, 0, pad, 0),
        ]);
        let parts = vec![head, list.weighted(1.0, true)];
        Some(Node::column(0, Bias::START, parts).with(Modifier::FillMaxSize))
    }

    fn chose(&mut self, _app: &mut App, name: &str) -> After {
        if name == CLOSE { After::Closes } else { After::Stays }
    }
}

// ---- how it is drawn -------------------------------------------------------------------------------------------------

pub(super) fn tab(sheet: &Sheet<'_>, width: i32) -> Node {
    let p = &sheet.prep.doc().profile;
    let field = |words: &str, hint: Option<&str>, name: &str| {
        Node::column(0, Bias::START, vec![sheet.head(words, hint), sheet.field(name, words, "")])
    };
    let who = vec![
        (field("Your name", Some("as on your ID"), NAME), 1.0),
        (field("CARD GAME ID", None, GAME_ID), 1.0),
        (field("Country", None, COUNTRY), 0.6),
    ];
    let intro = "Our own sheet with every field a KDE-US decklist asks for, printed before the event: there are no \
                 printers there. Names are written out in full; an abbreviation on a list is a Deck Error waiting to \
                 happen.";
    // Three beside one another cut "as on your ID" on a phone with large letters.
    let who = if sheet.phone && sheet.kit.large() {
        sheet.column(8.0, who.into_iter().map(|(field, _)| field).collect())
    } else {
        let who = who.into_iter().map(|(field, share)| field.weighted(share, true)).collect();
        Node::row(sheet.px(12.0), Bias::START, who)
    };
    let mut lines = vec![sheet.quiet(intro), who.with(Modifier::FillMaxWidth)];
    let Some(content) = content(sheet.app) else {
        lines.push(sheet.quiet("Choose your deck on Plan to make its decklist."));
        return sheet.column(12.0, lines);
    };
    // Asked for by a judge, it is the first thing there on a phone, lying down as well.
    if sheet.phone {
        let alone = sheet.act("Show the list alone", OPENS, ALONE).outside(vec![sheet.kit.flush_start()]);
        lines.insert(0, alone);
    }
    let does = vec![sheet.act("Copy as text", PLAIN, COPY), sheet.act("Decklist \u{b7} PDF", PRIMARY, PDF)];
    lines.push(Node::row(sheet.px(8.0), Bias::START, does).outside(vec![sheet.kit.flush_start()]));
    if kotlin::is_blank(&p.name) || kotlin::is_blank(&p.card_game_id) {
        let words =
            "Your name and CARD GAME ID are printed on the sheet: fill them in above, or write them in by hand.";
        lines.push(sheet.quiet(words));
    }
    // Said where the list is handed in from, and not on Plan alone: a judge finds it out at the deck check.
    if let Some(why) = sheet.mine.and_then(|mine| plan::not_legal(sheet.app, sheet.event, mine)) {
        let mend = sheet.act("Mend it in the Builder", GOES, MEND).outside(vec![sheet.kit.flush_start()]);
        let said = vec![sheet.kit.words(&why.title, true, false), sheet.words(&why.detail), mend];
        lines.push(sheet.column(0.0, said));
    } else if let Some(mine) = sheet.mine {
        lines.push(sheet.words(&plan::legal_words(sheet.app, sheet.event, mine)));
    }
    lines.push(preview(sheet, &content, width));
    sheet.column(12.0, lines)
}

/// What the sheet will list (`DecklistPreview`), in as many columns as there is room for.
fn preview(sheet: &Sheet<'_>, content: &Content, width: i32) -> Node {
    let (kit, pad) = (sheet.kit, sheet.px(16.0));
    let room = (width - 2 * pad) as f32 / kit.density;
    let across = match room {
        900.0.. => 5,
        520.0.. => 3,
        _ => 2,
    };
    let columns: [(&str, &[Line]); 5] = [
        ("Monster", &content.monsters),
        ("Spell", &content.spells),
        ("Trap", &content.traps),
        ("Side Deck", &content.side),
        ("Extra Deck", &content.extra),
    ];
    let section = |(title, cards): &(&str, &[Line])| {
        let total: usize = cards.iter().map(|l| l.count).sum();
        let head = vec![kit.label(title, false).weighted(1.0, true), kit.label(&total.to_string(), true)];
        let head = Node::row(0, Bias::START, head).with(Modifier::Padding(0, 0, 0, sheet.unit(2)));
        let mut lines = vec![head];
        if cards.is_empty() {
            lines.push(sheet.quiet("None"));
        }
        lines.extend(cards.iter().map(|l| {
            let count = kit.words_line(&l.count.to_string(), false, TextAlign::Left);
            let name = kit.nu_text(&l.name, Role::Text, kit.colors.ink, Some(2), TextAlign::Left);
            Node::row(0, Bias::START, vec![count.with(Modifier::Width(pad)), name])
        }));
        Node::column(sheet.px(3.0), Bias::START, lines).weighted(1.0, true)
    };
    let mut lines =
        vec![kit.words(&format!("{} \u{b7} Main Deck {}", content.deck_name, content.main_total()), true, false)];
    lines.extend(columns.chunks(across).map(|row| {
        let mut cells: Vec<Node> = row.iter().map(section).collect();
        cells.resize_with(across, || Node::space().weighted(1.0, true));
        Node::row(pad, Bias::START, cells).with(Modifier::FillMaxWidth)
    }));
    sheet.column(16.0, lines).with(Modifier::Padding(pad, pad, pad, pad))
}

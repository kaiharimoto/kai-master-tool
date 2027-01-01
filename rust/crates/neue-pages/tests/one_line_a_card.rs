//! A card that a deck holds in two artworks is one line wherever a list of it is read, by a person or by Ai (B1789). The files keep which
//! picture each copy wears. Every card is made up.

use neue_pages_common as common;

use common::window::Window;
use neue_core::ai::chat::{AiSession, ToolUse};
use neue_core::json::{Element, parse};
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::prep::prep_plan;
use neue_core::search::card_index::CardIndex;
use neue_core::ydk::{deck_exports, ydk_codec};
use neue_pages::deck_files::{self, Format, Which};
use neue_pages::menus::Ask;
use neue_pages::shell::PageId;
use neue_pages::tools::{Caller, Host};

/// The second picture of the pool's first card.
const OTHER: CardId = CardId(900_500_001);

/// A builder with the first card in both its pictures, the second of them first, and another card between. Their names.
fn held() -> (Window, String, String) {
    let mut w = Window::desk(PageId::Builder);
    let mut cards: Vec<Card> = w.hands.app.builder.cards.cards().to_vec();
    cards[0].alternate_ids = vec![cards[0].id, OTHER];
    let (one, two) = (cards[0].clone(), cards[1].clone());
    w.hands.app.builder.renew_pool(CardIndex::build(cards));
    w.hands.app.builder.deck = Deck { main: vec![OTHER, two.id, one.id, OTHER], ..Deck::default() };
    w.settled();
    (w, one.name, two.name)
}

/// Ai's own `tool`, as the panel runs it.
fn asked(w: &mut Window, tool: &str) -> String {
    let calls = w.hands.app.with(|host: &mut Host, _| {
        host.talk.session = Some(AiSession::new("talk"));
        host.calls()
    });
    let Ok(Element::Object(input)) = parse("{}") else { panic!("no object") };
    let call = ToolUse { id: "call".into(), name: tool.into(), input, extra: None, extra_from: String::new() };
    let waiting = calls.ask(call, Caller::default);
    loop {
        w.settled();
        if let Some(result) = waiting.now() {
            return result.content;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

#[test]
fn a_card_in_two_artworks_is_one_line_of_every_list() {
    let (mut w, one, two) = held();
    deck_files::export(&mut w.hands.app, &Which::Builder, Format::Text);
    let copied = w.asked().into_iter().find_map(|ask| match ask {
        Ask::Copy { text, .. } => Some(text),
        _ => None,
    });
    assert_eq!(copied, Some(format!("Main Deck (4)\n3 {one}\n1 {two}")));
    let app = &w.hands.app;
    let sheet = prep_plan::lines(&app.builder.deck.main, |id| app.builder.cards.by_id(id));
    let sheet: Vec<(usize, &str)> = sheet.iter().map(|line| (line.count, line.name.as_str())).collect();
    assert_eq!(sheet, [(3, one.as_str()), (1, two.as_str())]);
    // What Ai reads, by the number of the printing that stands first.
    let said = asked(&mut w, "get_deck");
    assert!(said.contains(&format!("3 {one} ({})", OTHER.0)) && !said.contains(&format!("1 {one}")), "{said}");
}

/// A deck's file says which picture each copy wears, and so do its codes.
#[test]
fn a_file_keeps_each_copys_picture() {
    let (w, ..) = held();
    let deck = w.hands.app.builder.deck.clone();
    let file = ydk_codec::write(&deck, None, None).expect("written");
    assert_eq!(ydk_codec::parse(&file).document.deck, deck);
    assert_eq!(deck_exports::ydke_decode(&deck_exports::ydke_encode(&deck)).as_ref(), Some(&deck));
}

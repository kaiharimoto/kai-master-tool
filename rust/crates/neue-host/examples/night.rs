//! What a night's soak begins from (`tools/soak/night.py`): the data folder `NEUE_RS_DATA_DIR` names, filled with a made-up pool
//! as large as the real one, a deck, Ai asked at a made-up model of the night's own, and Claude's door open on this computer
//! alone, for the crew. The app is then opened on it as on anybody's.
//!
//! `night <the scene's folder> <the model's address> <the door's port> <the door's token>`
//!
//! A folder that holds a library already (`tools/soak/library.py`) keeps it: only its cards' pictures, the model and the door are put in.

use std::path::Path;

use neue_host::{kept, seed};
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;

#[allow(dead_code)] // What the measuring examples alone use.
mod common;

/// What the operator keeps its token as (`neue-operator`'s `center::TOKEN`).
const TOKEN: &str = "operator:token";
const NOW: i64 = 1_797_893_759_000;
/// How many files the cards' pictures are read from. Each card's is opened and held as its own all the same.
const PICTURES: usize = 500;

/// Every card given a picture's address of the real kind, and what lies there kept already, as after a year's use.
fn pictured(root: &DataRoot) -> Result<(), String> {
    let mut store = neue_store::open(root).map_err(|why| why.to_string())?;
    let mut cards = neue_store::cards::all(&store).map_err(|why| why.to_string())?;
    let at = |n: usize| format!("https://images.ygoprodeck.com/images/cards_small/{}.jpg", 910_000_000 + n);
    for (i, card) in cards.iter_mut().enumerate() {
        (card.image_url, card.image_url_small) = (Some(at(i % PICTURES)), Some(at(i % PICTURES)));
    }
    neue_store::cards::replace_all(&mut store, &cards, NOW).map_err(|why| why.to_string())?;
    let picture = common::jpeg();
    for n in 0..PICTURES {
        let place = kept::kept_as(&at(n)).ok_or("a picture's address keeps nothing")?;
        kept::keep(root, &place, &picture).map_err(|why| why.to_string())?;
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let asked: Vec<String> = std::env::args().skip(1).collect();
    let [scene, model, port, token] = asked.as_slice() else {
        return Err("night <scene> <the model's address> <port> <token>".into());
    };
    if std::env::var_os("NEUE_RS_DATA_DIR").is_none() {
        return Err("NEUE_RS_DATA_DIR says which folder is filled: none is without it".into());
    }
    let port: i32 = port.parse().map_err(|_| "the port is a number".to_string())?;
    let root = DataRoot::open().map_err(|why| why.to_string())?;
    if !neue_store::stands(&root) {
        seed::seed(&root, Path::new(scene), NOW)?;
        common::fill(&root);
    }
    pictured(&root)?;
    let store = neue_store::open(&root).map_err(|why| why.to_string())?;
    let mut settings = neue_store::prefs::neue_ui(&store).map_err(|why| why.to_string())?.value;
    seed::answered_at(&mut settings.ai, model);
    (settings.operator.on, settings.operator.port) = (true, port);
    neue_store::prefs::save_neue_ui(&store, &settings).map_err(|why| format!("{why:?}"))?;
    Secrets::new(root, None).put(TOKEN, token)
}

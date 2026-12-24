//! A data folder of the preview's own with the made-up scene in it, for a walk of the real window (`tools/rewrite/window-walk.py`):
//! its pool is as young as today, so nothing is fetched for it, and no picture library is.
//!
//!     cargo run -p neue-host --example seeded -- <an empty folder>

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use neue_host::seed;
use neue_profile::DataRoot;

fn main() -> Result<(), String> {
    let folder = std::env::args_os().nth(1).map(PathBuf::from).ok_or("which folder?")?;
    let root = DataRoot::open_at(&folder).map_err(|why| why.to_string())?;
    let scene = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    let since = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|why| why.to_string())?;
    let now = i64::try_from(since.as_millis()).map_err(|why| why.to_string())?;
    let seeded = seed::seed(&root, &scene, now)?;
    let store = neue_store::open(&root).map_err(|why| why.to_string())?;
    let mut settings = neue_store::prefs::neue_ui(&store).map_err(|why| why.to_string())?.value;
    settings.hd_art = false;
    neue_store::prefs::save_neue_ui(&store, &settings).map_err(|why| format!("{why:?}"))?;
    println!("{} cards, a deck of {}, {} pictures", seeded.cards, seeded.deck, seeded.pictures);
    Ok(())
}

//! The models each connection offers, as whoever runs the crews reads them of its provider (`Crews.liveModels`): asked for when
//! an editor of a route or a campaign's card opens or turns to a connection, never as it draws, and known until the app closes.

use std::collections::HashMap;

use neue_core::stored::generated::AiConnection;

use crate::ai::crews;
use crate::shell::{App, Held};
use crate::work::{Came, Work};

#[derive(Default)]
struct Listed {
    /// Each connection's, by its id; none is kept of one that could not say, so it is asked again.
    known: HashMap<String, Vec<String>>,
    asking: Vec<(String, Work<Vec<String>>)>,
}

impl Held for Listed {
    fn make(_: &App) -> Self {
        Listed::default()
    }
}

/// What the connection called `id` offers; none until it has said, and where it cannot.
pub fn of<'a>(app: &'a App, id: &str) -> Option<&'a [String]> {
    app.held::<Listed>()?.known.get(id).map(Vec::as_slice)
}

/// `connection` asked, unless it has said or is being asked.
pub fn ask(app: &mut App, connection: &AiConnection) {
    let Some(engine) = crews::engine(app) else { return };
    app.with(|listed: &mut Listed, app| {
        let id = &connection.id;
        if listed.known.contains_key(id) || listed.asking.iter().any(|(of, _)| of == id) {
            return;
        }
        let of = connection.clone();
        let work = Work::begin("ai-crew-models", app.waker.clone(), move |_, tell| tell.say(engine.models(&of)));
        listed.asking.extend(work.ok().map(|work| (id.clone(), work)));
    });
}

/// What has been said since the last tick. Whether any has.
pub fn hear(app: &mut App) -> bool {
    if app.held::<Listed>().is_none_or(|listed| listed.asking.is_empty()) {
        return false;
    }
    app.with(|Listed { known, asking }: &mut Listed, _| {
        let mut any = false;
        asking.retain(|(id, work)| match work.next() {
            Some(Came::Found(models)) => {
                if !models.is_empty() {
                    any = true;
                    known.insert(id.clone(), models);
                }
                false
            }
            Some(Came::Died(_) | Came::Over) => false,
            None => true,
        });
        any
    })
}

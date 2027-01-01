//! A module made into slides (`ModuleDialog.kt`): what it reads gathered from the app, what it needs picked by hand asked for
//! here, and the slides it makes put after the one in view.

use std::sync::Arc;

use neue_core::kotlin;
use neue_core::kotlinx::Map;
use neue_core::model::card::{Card, CardId};
use neue_core::present::edit::present_edits;
use neue_core::present::modules::{self, ModuleInput, Pick, Shoutout, SideMatchup};
use neue_core::present::present_model::Presentation;

use super::asked::{self, Asked, Asks, Foot, Kept};
use super::form::{Choice, Form, Hold, Voice, Wide};
use crate::brought::{self, For};
use crate::library::now;
use crate::menus::Ask;
use crate::present::holder::Presentations;
use crate::present::module_data;
use crate::shell::{After, App};

/// The most a slide thanks.
const THANKED: usize = 6;

/// What a module is being made from.
struct Module {
    kind: &'static str,
    p: Arc<Presentation>,
    input: ModuleInput,
    /// Its matchups, and those left out.
    matchups: Vec<SideMatchup>,
    without: Vec<String>,
    /// The events there are, each with its date, and the one chosen.
    events: Vec<(String, String)>,
    event: Option<String>,
    /// How many of those thanked were taken out: a logo asked for before that is for none of the others.
    gone: usize,
}

/// The logo of the one thanked at `at`, unless any was taken out since it was asked for.
pub(super) fn thanked(app: &mut App, (at, gone): (usize, usize), picture: &[u8]) -> bool {
    let Some(kept) = app.dialog_of::<Asked<Module>>().map(|dialog| dialog.kept.clone()) else { return false };
    if kept.0.borrow().gone != gone || at >= kept.0.borrow().input.shoutouts.len() {
        return false;
    }
    match super::keep_picture(app, picture) {
        Ok(name) => kept.0.borrow_mut().input.shoutouts[at].media = Some(name),
        Err(why) => app.note(why),
    }
    true
}

/// Opens it for one of [`modules::ALL`].
pub(super) fn open(app: &mut App, kind: &'static str) {
    let Some(p) = app.held::<Presentations>().and_then(Presentations::open).cloned() else { return };
    let mut module = Module {
        kind,
        input: ModuleInput::new(),
        matchups: Vec::new(),
        without: Vec::new(),
        events: Vec::new(),
        event: None,
        gone: 0,
        p,
    };
    match kind {
        modules::SIDING => module.matchups = gather(app, &module).matchups,
        modules::TOURNAMENT => {
            let doc = module_data::document(app);
            let events = module_data::events(&doc);
            module.events = events.iter().map(|e| (e.id.clone(), format!("{} \u{b7} {}", e.name, e.date))).collect();
            module.event = module.events.first().map(|(id, _)| id.clone());
        }
        _ => module.input = gather(app, &module),
    }
    asked::open(app, module);
}

fn gather(app: &mut App, module: &Module) -> ModuleInput {
    let param = |key: &str, value: String| Map(vec![(key.to_string(), value)]);
    let mut input = module.input.clone();
    match module.kind {
        modules::SIDING if !module.matchups.is_empty() => {
            input.params = param("matchups", module.chosen().collect::<Vec<_>>().join("\n"));
        }
        modules::TOURNAMENT => input.params = param("event", module.event.clone().unwrap_or_default()),
        _ => {}
    }
    module_data::gather(app, &module.p, module.kind, input)
}

fn make(kept: &Kept<Module>, app: &mut App) -> After {
    let module = kept.0.borrow();
    let input = gather(app, &module);
    let label = format!("Add {}", kotlin::lowercase(modules::name(module.kind)));
    let made = app.with(|present: &mut Presentations, _| {
        let slides = modules::generate(module.kind, &input, now(), present.random()).ok()?;
        let after = present.slide_index();
        let first = slides.first().map(|slide| slide.id.clone());
        present.edit(&label, None, |p, _| {
            slides
                .into_iter()
                .zip(after..)
                .fold(p, |p, (slide, at)| present_edits::add_slide(p, slide, i32::try_from(at).ok()))
        });
        present.turn_to(first.as_deref());
        present.selection.clear();
        Some(())
    });
    if made.is_none() {
        app.failed("Its data could not be read, so nothing was made.");
    }
    After::Closes
}

fn quiet(words: &str) -> Hold {
    Hold::Say(words.to_string(), Voice::Quiet)
}

impl Module {
    fn chosen(&self) -> impl Iterator<Item = &str> {
        self.matchups.iter().map(|m| m.name.as_str()).filter(|name| !self.without.iter().any(|it| it == name))
    }

    /// Why it cannot be made yet.
    fn lacks(&self) -> Option<String> {
        let input = &self.input;
        let why = match self.kind {
            modules::SIDING => self.chosen().next().is_none().then_some("Choose a matchup"),
            modules::TOURNAMENT => self.event.is_none().then_some("Choose an event"),
            modules::PERFORMERS => (input.strong.is_empty() && input.weak.is_empty()).then_some("Pick a card"),
            modules::TECH | modules::COMBO => input.picks.is_empty().then_some("Pick a card"),
            modules::SHOUTOUTS => {
                let said = |s: &Shoutout| !kotlin::is_blank(&s.name) || s.media.is_some();
                (!input.shoutouts.iter().any(said)).then_some("Add someone")
            }
            kind => return modules::missing(kind, input).map(str::to_string),
        };
        why.map(str::to_string)
    }

    /// The deck's cards, each once, marked by `mark`.
    fn deck(
        &self,
        app: &App,
        form: &mut Form,
        mark: impl Fn(i32) -> Option<String>,
        put: impl Fn(&mut App, i32) + 'static,
    ) -> Hold {
        let Some(deck) = &self.p.deck else { return quiet("This presentation has no deck.") };
        let card = |id: i32| -> Option<(i32, Card, Option<String>)> {
            Some((id, app.builder.cards.by_id(CardId(id))?.clone(), mark(id)))
        };
        let cards = deck.distinct().into_iter().filter_map(card).collect();
        form.gallery(cards, put)
    }

    /// A line of words a pick, each to take off and, where the order is the point, to move.
    fn picks(
        &self,
        (kept, app, form): (&Kept<Self>, &App, &mut Form),
        label: &str,
        ordered: bool,
        of: fn(&mut ModuleInput) -> &mut Vec<Pick>,
    ) {
        let picks = of(&mut self.input.clone()).clone();
        if picks.is_empty() {
            return;
        }
        let last = picks.len() - 1;
        let row = |(i, pick): (usize, &Pick)| {
            let name = app.builder.cards.by_id(CardId(pick.card)).map_or("Card", |card| card.name.as_str());
            let note = form.field(
                None,
                &pick.note,
                "Why",
                kept.puts(move |m: &mut Self, words: &str| {
                    of(&mut m.input)[i].note = words.to_string();
                }),
            );
            let mut does = Vec::new();
            if ordered {
                let moved = |by_one_on: bool| {
                    kept.does(move |m: &mut Self| of(&mut m.input).swap(i, if by_one_on { i + 1 } else { i - 1 }))
                };
                does.push(form.word("Earlier", moved(false)).unless((i == 0).then_some("Already first")));
                does.push(form.word("Later", moved(true)).unless((i == last).then_some("Already last")));
            }
            does.push(form.word("Take off", kept.does(move |m: &mut Self| drop(of(&mut m.input).remove(i)))));
            let mut line = vec![
                (Hold::Say(name.to_string(), Voice::Line), Wide::Of(200.0)),
                (note, Wide::Rest),
                (Hold::Flow(does), Wide::Own),
            ];
            if ordered {
                line.insert(0, (Hold::Say((i + 1).to_string(), Voice::Label), Wide::Of(18.0)));
            }
            Hold::Along(line)
        };
        let lines = picks.iter().enumerate().map(row).collect();
        form.part(label, None, lines);
    }

    fn siding(&self, kept: &Kept<Self>, form: &mut Form) {
        if self.p.deck.as_ref().is_none_or(|deck| deck.deck_id.is_none()) {
            form.apart([quiet("This presentation's deck was never saved, so it has no siding plans.")]);
        } else if self.matchups.is_empty() {
            form.apart([quiet("No siding plans yet. Side the deck on 03 Siding, then add this module.")]);
        }
        let mut holds = Vec::new();
        for m in &self.matchups {
            let (name, on) = (m.name.clone(), !self.without.contains(&m.name));
            let turn = kept.does(move |module: &mut Self| {
                if on {
                    module.without.push(name.clone());
                } else {
                    module.without.retain(|it| *it != name);
                }
            });
            let word = form.word(&format!("vs {}", m.name), turn).bar(on);
            let (first, second) = (m.first.out.len(), m.second.out.len());
            let line = quiet(&format!("going first {first} out, going second {second} out"));
            holds.push(Hold::Along(vec![(Hold::Flow(vec![word]), Wide::Own), (line, Wide::Rest)]));
        }
        if !holds.is_empty() {
            form.alone(holds);
        }
        form.apart([quiet(
            "One slide per matchup: what comes out and goes in, going first and going second, with why.",
        )]);
    }

    fn shoutouts(&self, kept: &Kept<Self>, form: &mut Form) {
        let gone = self.gone;
        let ask = |i: usize, what: Ask| move |app: &mut App| brought::ask(app, For::Thanked(i, gone), what.clone());
        let many = self.input.shoutouts.len() > 1;
        for (i, thanked) in self.input.shoutouts.iter().enumerate() {
            let mut field = |label: &str, said: &str, none: &'static str, set: fn(&mut Shoutout, &str)| {
                form.field(
                    Some(label),
                    said,
                    none,
                    kept.puts(move |m: &mut Self, words: &str| {
                        set(&mut m.input.shoutouts[i], words);
                    }),
                )
            };
            let name = field("Name", &thanked.name, "", |s, v| s.name = v.into());
            let handle = field("Handle", &thanked.handle, "@handle", |s, v| s.handle = v.into());
            let line = field("What for", &thanked.line, "", |s, v| s.line = v.into());
            let logo =
                form.word(if thanked.media.is_none() { "Logo" } else { "Logo, chosen" }, ask(i, Ask::ChoosePicture));
            let logo = if thanked.media.is_none() { logo.opens() } else { logo };
            let paste = form.word("Paste", ask(i, Ask::PastePicture));
            let gone = form.word(
                "Remove",
                kept.does(move |m: &mut Self| {
                    m.input.shoutouts.remove(i);
                    m.gone += 1;
                }),
            );
            let row = vec![
                (Hold::Flow(vec![logo, paste]), Wide::Own),
                (name, Wide::Rest),
                (handle, Wide::Rest),
                (Hold::Flow(vec![gone]), Wide::Own),
            ];
            let whose =
                if kotlin::is_blank(&thanked.name) { format!("thanked {}", i + 1) } else { thanked.name.clone() };
            form.apart([Hold::Along(row), line].map(|hold| if many { hold.of(&whose) } else { hold }));
        }
        let full = (self.input.shoutouts.len() >= THANKED).then_some("Six fit on a slide");
        let add = form.word("Add someone to thank", kept.does(|m: &mut Self| m.input.shoutouts.push(Shoutout::new())));
        form.alone(vec![Hold::Flow(vec![add.unless(full)])]);
    }

    fn performers(&self, kept: &Kept<Self>, app: &App, form: &mut Form) {
        let has = |picks: &[Pick], id: i32| picks.iter().any(|pick| pick.card == id);
        let mark = |id: i32| {
            let of = if has(&self.input.strong, id) { "S" } else { "W" };
            (of == "S" || has(&self.input.weak, id)).then(|| of.to_string())
        };
        // Strong, then weak, then neither.
        let turn = kept.sets(move |m: &mut Self, id: i32| {
            let input = &mut m.input;
            if has(&input.strong, id) {
                input.strong.retain(|pick| pick.card != id);
                input.weak.push(Pick::new(id));
            } else if has(&input.weak, id) {
                input.weak.retain(|pick| pick.card != id);
            } else {
                input.strong.push(Pick::new(id));
            }
        });
        let line = "Click a card once for Strong (S), again for Weak (W), a third time to leave it out. Take off, beside a \
                    card below, takes it off.";
        let cards = self.deck(app, form, mark, turn);
        form.apart([quiet(line), cards]);
        self.picks((kept, app, form), "Strong", false, |input| &mut input.strong);
        self.picks((kept, app, form), "Weak", false, |input| &mut input.weak);
    }

    fn picked(&self, kept: &Kept<Self>, app: &App, form: &mut Form) {
        let combo = self.kind == modules::COMBO;
        let mark = |id: i32| self.input.picks.iter().position(|pick| pick.card == id).map(|at| (at + 1).to_string());
        let turn = kept.sets(move |m: &mut Self, id: i32| {
            let picks = &mut m.input.picks;
            if !combo && picks.iter().any(|pick| pick.card == id) {
                picks.retain(|pick| pick.card != id);
            } else {
                picks.push(Pick::new(id));
            }
        });
        let line = if combo {
            "Click the cards in the order they are played; a card can be played twice. Reorder or take a step off below."
        } else {
            "Click the cards to explain; click again to take one off."
        };
        let cards = self.deck(app, form, mark, turn);
        form.apart([quiet(line), cards]);
        self.picks((kept, app, form), if combo { "Steps" } else { "Why each" }, combo, |input| &mut input.picks);
    }

    fn tournament(&self, kept: &Kept<Self>, form: &mut Form) {
        if self.events.is_empty() {
            form.alone(vec![quiet("No events yet: add one on 05 Prep and log its rounds on The day.")]);
        } else {
            let one = |(id, label): &(String, String)| {
                let own = id.clone();
                let deed = kept.does(move |m: &mut Self| m.event = Some(own.clone()));
                Choice { label: label.clone(), chosen: self.event.as_ref() == Some(id), deed: std::rc::Rc::new(deed) }
            };
            let menu = form.menu("The event", self.events.iter().map(one).collect());
            form.part("The event", None, vec![menu]);
        }
        let set = kept.puts(|m: &mut Self, words: &str| m.input.placement = words.to_string());
        let label = Some("Where it finished, if you like");
        let place = form.field(label, &self.input.placement, "Top 8 \u{b7} 1st after Swiss", set);
        form.alone(vec![place]);
    }
}

impl Asks for Module {
    fn title(&self) -> String {
        modules::name(self.kind).to_string()
    }

    fn describes(&self, _: &App) -> Option<String> {
        Some(modules::line(self.kind).to_string())
    }

    fn width(&self) -> f32 {
        760.0
    }

    fn form(&self, kept: &Kept<Self>, app: &App) -> Form {
        let mut form = Form::default();
        let input = &self.input;
        let set = kept.puts(|m: &mut Self, words: &str| m.input.title = words.to_string());
        let titled = form.field(Some("Its title, if not this"), &input.title, modules::name(self.kind), set);
        form.alone(vec![titled]);
        let percent = |v: f64| (v * 100.0) as i32;
        match self.kind {
            modules::SIDING => self.siding(kept, &mut form),
            modules::MATCHUPS if input.rows.is_empty() => {
                let line = "No practice games logged for this deck yet: log them on 05 Prep, then add this module.";
                form.alone(vec![quiet(line)]);
            }
            modules::MATCHUPS => {
                let games: i32 = input.rows.iter().map(|row| row.games).sum();
                let hoped = input.expected.map(|v| format!(" \u{b7} {}% match win to expect", percent(v)));
                let line = format!("{} opponents, {games} games{}", input.rows.len(), hoped.unwrap_or_default());
                form.alone(vec![Hold::Say(line, Voice::Plain)]);
            }
            modules::TOURNAMENT => self.tournament(kept, &mut form),
            modules::PERFORMERS => self.performers(kept, app, &mut form),
            modules::TECH | modules::COMBO => self.picked(kept, app, &mut form),
            modules::SHOUTOUTS => self.shoutouts(kept, &mut form),
            modules::ODDS | modules::RATIOS => {
                let mut lines = Vec::new();
                if self.p.deck.as_ref().is_none_or(|deck| deck.groups.is_empty()) {
                    lines.push(quiet(
                        "The deck has no groups. Give it groups on the builder (K), then refresh the deck on the Deck tab.",
                    ));
                }
                lines.extend(input.odds.iter().map(|group| {
                    let opens = percent(group.opening);
                    let line = format!("{}: {} cards \u{b7} {opens}% to open one going first", group.name, group.count);
                    Hold::Say(line, Voice::Plain)
                }));
                form.apart(lines);
            }
            modules::GET_THE_DECK => {
                let line = "A QR code of the whole deck as a ydke:// code, which Neue Master Tool's Import and the \
                            simulators read.";
                form.alone(vec![quiet(line)]);
            }
            _ => form.alone(vec![quiet("The whole deck on one slide, drawn as the Deck tab tells it.")]),
        }
        form
    }

    fn foot(&self, _: &App) -> Vec<Foot<Self>> {
        let make = Foot::new("Add to the presentation", Some(make)).first(self.lacks().as_deref());
        vec![Foot::new("Cancel", None), make]
    }
}

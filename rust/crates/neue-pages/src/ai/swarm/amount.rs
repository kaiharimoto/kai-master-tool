//! The amount a day at which a campaign stops ([`day_stop`], IMPROVEMENTS 122), as the person says it: on the start card, and in Settings for a
//! campaign that is there. Off until they turn it on.

use neue_core::ai::swarm::day_stop::{self, DayStop};
use neue_core::ai::usage::dollars;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;

use crate::ai::crews;
use crate::desk::Input;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog, Field};

const ON: &str = "ai:campaign:day";
const SUM: &str = "ai:campaign:sum";
const CANCEL: &str = "ai:campaign:day-cancel";
const SAVE: &str = "ai:campaign:day-save";

const ABOUT: &str = "At that amount nothing new is asked, the units at work are cut and go on from their drafts, and the next day it goes on by \
                     itself. Answers on their way are still paid for. A plan\u{2019}s answers are not counted, and what has no price the app knows \
                     is not either: that is said beside the day\u{2019}s spending.";

/// The switch, and beneath it the sum.
#[derive(Default)]
pub(super) struct Amount {
    on: bool,
    sum: String,
    writing: Option<Writing>,
}

impl Amount {
    pub fn of(stop: Option<DayStop>) -> Self {
        let sum = stop.map_or_else(String::new, |stop| dollars::typed(stop.cents));
        Amount { on: stop.is_some(), sum, writing: None }
    }

    /// Whether it stops at one at all.
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// What was said: none while it is off.
    ///
    /// # Errors
    ///
    /// It is on and says no sum.
    pub fn read(&self) -> Result<Option<DayStop>, &'static str> {
        if !self.on {
            return Ok(None);
        }
        day_stop::typed(&self.sum)?.map(Some).ok_or("Say how many dollars a day")
    }

    pub fn shown(&self, kit: &Kit) -> Vec<Node> {
        let press = Press::new(ON).caption(if self.on { "Turn off" } else { "Turn on" });
        let toggle = kit.toggle(self.on, "Stop for the day at an amount", true).pressing(press);
        let mut parts = vec![toggle.outside(vec![kit.flush_start()])];
        if self.on {
            let (said, caret) = parts::written(self.writing.as_ref(), SUM, &self.sum);
            let field = kit.field_typed(said, None, "Dollars a day", caret, None);
            parts.push(field.outside(vec![Modifier::Width(kit.px(160.0)), Modifier::Press(Press::field(SUM))]));
            // What was understood of it, or why nothing was, before anything is spent.
            let read = match self.read() {
                Ok(_) => dollars::understood(&self.sum),
                Err(why) => (!self.sum.is_empty()).then(|| why.to_string()),
            };
            parts.extend(read.map(|words| kit.words(&words, false, false)));
            parts.push(kit.words(ABOUT, false, true));
        }
        parts
    }

    /// Whether the press was one of its own.
    pub fn chose(&mut self, name: &str) -> bool {
        match name {
            ON => (self.on, self.writing) = (!self.on, None),
            SUM => self.writing = Some(Writing::new(SUM, &self.sum, false)),
            _ => return false,
        }
        true
    }

    pub fn takes(&mut self, input: &Input<'_>) -> bool {
        let Some(writing) = &mut self.writing else { return false };
        match writing.takes(input) {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => self.writing = None,
            Wrote::Changed => {
                self.sum = dollars::kept(writing.field.text()).to_string();
                writing.kept(self.sum.clone());
            }
        }
        true
    }

    pub fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    pub fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|writing| writing.field.text())
    }
}

/// The amount of a campaign that is there.
struct Changes {
    campaign: String,
    name: String,
    amount: Amount,
    /// What is kept does not read: nothing is asked for the campaign until it is set again.
    unread: bool,
}

/// Opened from Settings, on the campaign `id` called `name`, which stops at `stop` now, or whose amount does not read.
pub fn open(app: &mut App, id: &str, name: &str, stop: Result<Option<DayStop>, &str>) {
    let (unread, amount) = (stop.is_err(), Amount::of(stop.unwrap_or_default()));
    app.open_dialog(Changes { campaign: id.to_string(), name: name.to_string(), amount, unread });
}

impl Dialog for Changes {
    fn title(&self, _: &App) -> String {
        format!("What {} may spend a day", self.name)
    }

    fn describes(&self, _: &App) -> Option<String> {
        let off = "Off, its spending only warns past your line.";
        Some(if self.unread { format!("{} {off}", day_stop::UNREADABLE) } else { off.to_string() })
    }

    fn body(&self, kit: &Kit, _: &App, _: i32) -> Option<Node> {
        Some(Node::column(kit.px(4.0), Bias::START, self.amount.shown(kit)).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let why = self.amount.read().err();
        let style = ActionStyle { primary: true, disabled: why.is_some(), ..ActionStyle::default() };
        vec![
            kit.action("Cancel", ActionStyle::default()).pressing(Press::new(CANCEL)),
            kit.action("Save", style).pressing(Press::new(SAVE).unless(why.is_some(), why)),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            CANCEL => After::Closes,
            SAVE => {
                let Ok(stop) = self.amount.read() else { return After::Stays };
                let campaign = self.campaign.clone();
                crews::swarms(app, move |swarm| swarm.stops_at(&campaign, stop).err());
                After::Closes
            }
            _ => {
                self.amount.chose(name);
                After::Stays
            }
        }
    }

    fn typed(&mut self, _: &mut App, words: &str) -> bool {
        self.amount.takes(&Input::Typed(words))
    }

    fn key(&mut self, _: &mut App, key: &str) -> bool {
        self.amount.takes(&Input::Key(key, false, false, false))
    }

    fn said(&mut self, _: &mut App, words: &str) -> bool {
        self.amount.takes(&Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        self.amount.edits(change)
    }

    fn field(&self) -> Option<&str> {
        self.amount.field()
    }
}

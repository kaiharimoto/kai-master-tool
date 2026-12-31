//! What a skill of Ai's has been (improvement 133): every text it had, with when, by whom and why, each one press from being in force again;
//! and, over the skill itself, that a release has changed the app's own of that name since this one took its place. Nothing here goes back by
//! itself: each is the person's press.

use neue_core::ai::better::skill_versions::{self, AI, Change, KEPT, PERSON, Standing, Version, WHY_MAX};
use neue_core::ai::skills::skills;
use neue_core::ai::text::chat_markdown::{self, Block};
use neue_core::ai::web::one_line;
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use neue_profile::DataRoot;
use skia_safe::textlayout::TextAlign;

use super::super::lazy::Lazy;
use super::super::skill_files;
use super::on_disk;
use crate::library;
use crate::shell::App;
use crate::work::{Came, Work};

/// Every control of it begins with this.
pub(super) const OWN: &str = "ai:versions:";
/// One text shown or not, and gone back to: by its place down the list.
const SHOW: &str = "ai:versions:show:";
const BACK: &str = "ai:versions:back:";
/// The app's own as it is now, shown or not, and taken in the place of Ai's.
const SHOW_APP: &str = "ai:versions:app";
const TAKE_APP: &str = "ai:versions:take-app";
/// From over the skill: both to be seen, and Ai's left as it is.
const BOTH: &str = "ai:versions:both";
const STAYS: &str = "ai:versions:stays";
/// The box that scrolls.
pub(super) const ROWS: &str = "scroll:dialog:memory:versions";

/// What was read of it.
struct Kept {
    versions: Vec<(String, Version)>,
    /// Which of them this device wrote, in their order.
    here: Vec<bool>,
    unread: usize,
    /// The skill as it stands; none once it was taken away.
    now: Option<String>,
    /// Its place down the list, where it was written down.
    in_force: Option<usize>,
    app: Option<String>,
    standing: Standing,
}

impl Kept {
    fn read(root: &DataRoot, name: &str) -> Result<Kept, String> {
        let (of, unread) = skill_files::kept(root, name)?;
        let (now, app) = (on_disk(root, &format!("skills/{name}/SKILL.md"))?, skill_files::of_the_app(name));
        let versions = of.versions();
        let held = now.as_deref().and_then(|now| of.in_force(now)).map(|(id, _)| id);
        Ok(Kept {
            in_force: held.and_then(|held| versions.iter().position(|(id, _)| *id == held)),
            standing: of.standing(now.as_deref(), app.as_deref()),
            here: versions.iter().map(|(id, _)| of.is_here(id)).collect(),
            versions,
            unread,
            now,
            app,
        })
    }

    /// The app's own, where Ai's stands in its place and says something else.
    fn of_the_app(&self) -> Option<&str> {
        self.app.as_deref().filter(|app| self.now.as_deref().is_some_and(|now| now != *app))
    }
}

/// A skill's versions, for as long as it is open.
pub(super) struct Versions {
    name: String,
    /// They stand in the place of the skill.
    pub showing: bool,
    read: Option<Result<Kept, String>>,
    work: Option<Work<Result<Kept, String>>>,
    /// The texts that are shown whole: the app's as none.
    open: Vec<Option<usize>>,
    list: Lazy,
}

impl Versions {
    pub fn of(app: &App, root: &DataRoot, name: &str, showing: bool) -> Self {
        let (root, of) = (root.clone(), name.to_string());
        let work = Work::begin("A skill's versions", app.waker.clone(), move |_, tell| {
            tell.say(Kept::read(&root, &of));
        });
        let (work, read) = match work {
            Ok(work) => (Some(work), None),
            Err(why) => (None, Some(Err(why))),
        };
        Versions { name: name.to_string(), showing, read, work, open: Vec::new(), list: Lazy::default() }
    }

    /// What was read taken. Whether anything was.
    pub fn hears(&mut self) -> bool {
        let Some(came) = self.work.as_ref().and_then(Work::next) else { return false };
        self.read = Some(match came {
            Came::Found(read) => read,
            Came::Died(why) => Err(why),
            Came::Over => Err("the reading of them ended early".to_string()),
        });
        self.work = None;
        true
    }

    pub fn scrolled(&self, pixels: f32) -> bool {
        self.list.scrolled(pixels)
    }

    fn kept(&self) -> Option<&Kept> {
        self.read.as_ref()?.as_ref().ok()
    }

    fn turns(&mut self, of: Option<usize>) {
        if self.open.contains(&of) { self.open.retain(|open| *open != of) } else { self.open.push(of) }
    }

    /// What a press does. Whether the skill is another now, and so is to be read again.
    pub fn chose(&mut self, app: &mut App, name: &str) -> bool {
        let at = |of: &str| name.strip_prefix(of).and_then(|at| at.parse::<usize>().ok());
        if let Some(at) = at(SHOW) {
            self.turns(Some(at));
            return false;
        }
        if name == SHOW_APP {
            self.turns(None);
            return false;
        }
        if name == BOTH {
            (self.showing, self.open) = (true, vec![None]);
            return false;
        }
        let Some(root) = app.folder.clone() else { return false };
        let by_hand = Change { at: library::now(), by: PERSON, ..Change::default() };
        let done = if let Some(at) = at(BACK) {
            let Some(kept) = self.kept() else { return false };
            let Some((id, _)) = kept.versions.get(at) else { return false };
            if kept.here.get(at) != Some(&true) && !self.open.contains(&Some(at)) {
                return false;
            }
            skill_files::back(&root, &self.name, id, &by_hand).map(|there| {
                if there {
                    format!("{} is back as it was", self.name)
                } else {
                    "That text is no longer kept".to_string()
                }
            })
        } else if name == TAKE_APP {
            let gone = Change { how: skill_versions::DELETED, ..by_hand };
            let said = || format!("{} is the app's own now. {}'s stays among its versions", self.name, app.assistant());
            skill_files::change(&root, &self.name, &gone).map(|()| said())
        } else if name == STAYS {
            let said = || format!("{} stays as {} has it", self.name, app.assistant());
            skill_files::stays(&root, &self.name, &Change { how: KEPT, ..by_hand }).map(|()| said())
        } else {
            return false;
        };
        app.note(done.unwrap_or_else(|why| format!("{} stays as it is: {why}", self.name)));
        true
    }

    /// Over the skill: that the app's own is another than the one this stands in place of.
    pub fn moved(&self, kit: &Kit) -> Option<Node> {
        let kept = self.kept()?;
        let words = match &kept.standing {
            Standing::Moved { .. } => {
                "The app's own skill of this name has other words than the one this took the place of. A release may have changed it."
            }
            Standing::Unknown => {
                "This stands in the place of the app's own skill of this name, and where it came from was not written down."
            }
            Standing::Elsewhere => {
                "This came from another device, and stands in the place of the app's own skill of this name."
            }
            _ => return None,
        };
        let ways = vec![action(kit, "See both", BOTH), action(kit, "Keep this one", STAYS)];
        let ways = Node::flow_across(0, Bias::CENTER, 0, ways).outside(vec![kit.flush_start()]);
        Some(Node::column(0, Bias::START, vec![kit.words(words, false, false), ways]))
    }

    /// The list, in `size` pixels.
    pub fn draw(&self, kit: &Kit, app: &App, (width, height): (i32, i32), laid: Laid<'_>) -> Node {
        let said = |words: &str| kit.words(words, false, true).with(Modifier::HeightIn(height, INFINITY));
        let kept = match &self.read {
            None => return said("Reading\u{2026}"),
            Some(Err(why)) => return kit.words(&format!("Its versions cannot be read: {why}"), false, false),
            Some(Ok(kept)) => kept,
        };
        let own = kept.of_the_app();
        if kept.versions.is_empty() && own.is_none() {
            return said("No text of it is kept yet. The next change keeps the one it has.");
        }
        let before = 1 + usize::from(own.is_some());
        let row = |at: usize| match (at, own) {
            (0, _) => Self::about(kit, kept),
            (1, Some(text)) => self.app_row(kit, text, laid),
            _ => self.row(kit, app, kept, at - before, laid),
        };
        self.list.draw((kit, ROWS), (width, height), (before + kept.versions.len(), kit.px(8.0)), row)
    }

    fn about(kit: &Kit, kept: &Kept) -> Node {
        let mut words = "Every text this skill has had, newest first. Going back keeps them all.".to_string();
        if kept.unread > 0 {
            let many = if kept.unread == 1 { "One more is".to_string() } else { format!("{} more are", kept.unread) };
            words.push_str(&format!(" {many} here and cannot be read by this version of the app."));
        }
        kit.words(&words, false, true)
    }

    /// The app's own as it is now, which no version is.
    fn app_row(&self, kit: &Kit, text: &str, laid: Laid<'_>) -> Node {
        let shown = self.open.contains(&None);
        let ways = vec![action(kit, shows(shown), SHOW_APP), action(kit, "Use the app's", TAKE_APP)];
        one(kit, ("Now", "The app's own", None), ways, shown.then(|| whole(text, laid)))
    }

    fn row(&self, kit: &Kit, app: &App, kept: &Kept, at: usize, laid: Laid<'_>) -> Node {
        let Some((_, version)) = kept.versions.get(at) else { return Node::column(0, Bias::START, Vec::new()) };
        let day = format!("{}, {}", library::written_day(app, version.at), app.clock(version.at));
        let here = kept.here.get(at) == Some(&true);
        let words = skill_versions::words(version, here, kept.app.as_deref(), app.assistant());
        let why = (!kotlin::is_blank(&version.why)).then(|| {
            // Whoever gave it is said, since it is their word and nothing checked it.
            if !here {
                return format!("Its file says of it: {}", one_line::quoted(&version.why, WHY_MAX));
            }
            let whose = if version.by == AI { app.assistant() } else { "it" };
            format!("Why, as {whose} said: {}", version.why)
        });
        let mut ways = Vec::new();
        let shown = self.open.contains(&Some(at));
        if version.text.is_some() {
            ways.push(action(kit, shows(shown), &format!("{SHOW}{at}")));
        }
        if kept.in_force == Some(at) {
            ways.push(kit.label("This is what it says now", true));
        } else if version.text.is_some() && (here || shown) {
            ways.push(action(kit, "Go back to this", &format!("{BACK}{at}")));
        } else if version.text.is_some() {
            // It would be put in force as what Ai goes by: whoever does that has seen it.
            ways.push(kit.label("Shown first, it can be gone back to", true));
        }
        one(
            kit,
            (&day, &words, why.as_deref()),
            ways,
            version.text.as_deref().filter(|_| shown).map(|text| whole(text, laid)),
        )
    }
}

/// How a text's blocks are drawn.
type Laid<'a> = &'a dyn Fn(&[Block]) -> Node;

/// A skill's text as it is read: when to use it, and then its steps.
fn whole(text: &str, laid: Laid<'_>) -> Node {
    let Some(skill) = skills::parse(text, Some("skill"), false) else {
        return laid(&chat_markdown::parse(text, false));
    };
    let own = kotlin::trim(text).starts_with("---").then(|| format!("*{}*\n\n", skill.description));
    laid(&chat_markdown::parse(&format!("{}{}", own.unwrap_or_default(), skill.body), false))
}

const fn shows(shown: bool) -> &'static str {
    if shown { "Hide the text" } else { "Show the text" }
}

fn action(kit: &Kit, words: &str, name: &str) -> Node {
    kit.action(words, ActionStyle::default()).pressing(Press::new(name.to_string()))
}

/// A row: when, what was done and why, what can be done with it, and the text where it is shown.
fn one(kit: &Kit, (when, words, why): (&str, &str, Option<&str>), ways: Vec<Node>, text: Option<Node>) -> Node {
    let words = kit.nu_text(words, Role::Text, kit.colors.ink, Some(3), TextAlign::Left);
    let mut parts = vec![kit.label(when, true), words];
    parts.extend(why.map(|why| kit.words(why, false, true)));
    if !ways.is_empty() {
        parts.push(Node::flow_across(0, Bias::CENTER, 0, ways).outside(vec![kit.flush_start()]));
    }
    parts.extend(text);
    Node::column(0, Bias::START, parts).with(Modifier::Padding(0, 0, 0, kit.px(8.0)))
}

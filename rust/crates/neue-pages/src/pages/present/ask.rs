//! Present's small dialogs: a question with its own two answers, what is under way, and what went wrong.

use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::Node;
use neue_kit::press::Press;

use crate::present::holder::Presentations;
use crate::shell::{After, App, Dialog};

const KEEP: &str = "present:ask:keep";
const DOES: &str = "present:ask:does";
const CANCEL: &str = "present:working:cancel";
const CLOSE: &str = "present:wrong:close";

const PRIMARY: ActionStyle = ActionStyle { primary: true, toggled: None, opens: false, goes: false, disabled: false };

/// What is done once a question is answered yes.
type Deed = Box<dyn Fn(&mut App)>;

/// A question, and what each answer says.
pub(super) struct Ask {
    pub title: String,
    pub words: String,
    /// The answer that changes nothing.
    pub keep: &'static str,
    /// The one that does it.
    pub does: &'static str,
    pub deed: Deed,
}

impl Dialog for Ask {
    fn title(&self, _: &App) -> String {
        self.title.clone()
    }

    fn describes(&self, _: &App) -> Option<String> {
        Some(self.words.clone())
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        vec![
            kit.action(self.keep, ActionStyle::default()).pressing(Press::new(KEEP)),
            kit.action(self.does, PRIMARY).pressing(Press::new(DOES)),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if name == DOES {
            (self.deed)(app);
        }
        After::Closes
    }
}

/// What a job is at, with a way out of it. The page closes it when the job is over.
pub(super) struct Busy;

impl Dialog for Busy {
    fn title(&self, _: &App) -> String {
        "Present".into()
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        let job = app.held::<Presentations>().and_then(|present| present.job);
        Some(kit.working(job.unwrap_or("Finishing"), None))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        vec![kit.action("Cancel", ActionStyle::default()).pressing(Press::new(CANCEL))]
    }

    fn put_away(&mut self, app: &mut App) {
        app.with(|present: &mut Presentations, _| present.give_up());
    }

    fn chose(&mut self, app: &mut App, _name: &str) -> After {
        self.put_away(app);
        After::Closes
    }
}

/// Why a job came to nothing.
pub(super) struct Wrong(pub String);

impl Dialog for Wrong {
    fn title(&self, _: &App) -> String {
        "Check the profile".into()
    }

    fn body(&self, kit: &Kit, _: &App, _room: i32) -> Option<Node> {
        Some(kit.words(&self.0, false, false))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        vec![kit.action("Close", PRIMARY).pressing(Press::new(CLOSE))]
    }

    fn chose(&mut self, _: &mut App, _name: &str) -> After {
        After::Closes
    }
}

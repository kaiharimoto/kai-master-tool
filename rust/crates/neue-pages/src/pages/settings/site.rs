//! Settings › Your site (`site/SiteSettings.kt`'s `SiteSection`): where the guide goes up, the token that may write there, and
//! the guide that is up, with Update and Take down. Putting one up is the reader's Publish.

use neue_core::kotlin;
use neue_core::site::site_publish;
use neue_kit::kit::ActionStyle;
use neue_kit::layout::{Bias, Modifier, Node};

use super::forms::{Forms, LINE, Line, PLAIN};
use super::rows::Sheet;
use crate::desk::Outcome;
use crate::menus::Ask;
use crate::shell::App;
use crate::site::{self, Stands};

const SAVE: &str = "settings:site:save";
const REMOVE: &str = "settings:site:remove";
const MAKE: &str = "settings:site:make";
const UPDATE: &str = "settings:site:update";
const DOWN: &str = "settings:site:down";
const OPEN: &str = "settings:site:open";
/// What becomes of the guide at the old place, once another was named.
const TAKE: &str = "settings:site:move-down";
const LEAVE: &str = "settings:site:move-leave";
const STAY: &str = "settings:site:move-stay";

static REPO: Line = Line {
    name: "settings:site:repo",
    most: 160,
    kept: |app| site::shown(app).map_or("", |site| &site.state.repo),
    done: |app, forms| keep(app, forms),
    left: |app, forms| keep(app, forms),
    ..LINE
};
static BRANCH: Line = Line {
    name: "settings:site:branch",
    most: 120,
    kept: |app| site::shown(app).map_or("main", |site| &site.state.branch),
    done: |app, forms| keep(app, forms),
    left: |app, forms| keep(app, forms),
    ..LINE
};
static TOKEN: Line =
    Line { name: "settings:site:token", secret: true, most: 400, done: |app, forms| save(app, forms), ..LINE };

/// The repository and the branch as they are typed, kept; what was typed is said again as it was understood.
fn keep(app: &mut App, forms: &mut Forms) {
    if !forms.wrote(&REPO) && !forms.wrote(&BRANCH) {
        return;
    }
    let [repo, branch] = [&REPO, &BRANCH].map(|line| forms.says(app, line).to_string());
    let was = site::shown(app).map(|site| (site.state.repo.clone(), site.state.branch.clone()));
    site::set_repo(app, &repo, &branch);
    let now = site::shown(app).map(|site| (site.state.repo.clone(), site.state.branch.clone()));
    // One that waits is asked about beside the field, which says the place that is used.
    let waits = |app: &App| site::shown(app).is_some_and(|site| site.moves.is_some());
    if was != now || waits(app) {
        forms.forget(app, &REPO);
        forms.forget(app, &BRANCH);
    }
}

fn save(app: &mut App, forms: &mut Forms) {
    let token = forms.says(app, &TOKEN).to_string();
    if !token.is_empty() && site::set_token(app, &token) {
        forms.forget(app, &TOKEN);
    }
}

/// The fields, down the page.
pub(super) fn lines() -> Vec<&'static Line> {
    vec![&REPO, &BRANCH, &TOKEN]
}

/// What pressing `name` does, where it is something here.
pub(super) fn chose(app: &mut App, forms: &mut Forms, name: &str) -> Option<Outcome> {
    match name {
        SAVE => save(app, forms),
        REMOVE => _ = site::set_token(app, ""),
        MAKE => app.asked.push(Ask::Browse(site_publish::TOKEN_PAGE.to_string())),
        UPDATE => site::update(app),
        DOWN | TAKE => site::take_down(app),
        LEAVE => site::leaves_it(app),
        STAY => site::stays(app),
        OPEN => {
            let address = site::shown(app).map(|site| site.state.address.clone());
            app.asked.extend(address.filter(|to| !kotlin::is_blank(to)).map(Ask::Browse));
        }
        _ => return None,
    }
    Some(Outcome::done())
}

/// What the guide that is up waits for, or what may be done with it.
fn help<'a>(site: &site::Shown<'a>) -> &'a str {
    let state = site.state;
    match (site.working, site.problem) {
        (Some(busy), _) => busy,
        (None, Some(_)) if kotlin::is_blank(&state.repo) => {
            "First say which repository, and save a token, above. Then open a deck's guide and press Publish there."
        }
        // Here is where it is saved.
        (None, Some(site::NO_TOKEN)) => "Save a token above first.",
        (None, Some(problem)) => problem,
        _ if kotlin::is_blank(&state.deck) => "Open a deck's guide in the reader and press Publish to put it up.",
        _ if site.stands == Stands::Orphan => {
            "Its deck is deleted, so it can no longer be updated. Take down puts the placeholder back."
        }
        _ if site.stands == Stands::Behind => "The guide has changed since it went up. Update puts it up as it is now.",
        _ if site.stands == Stands::OtherList => {
            "The deck\u{2019}s list has changed since the guide went up. Update puts it up as it is now."
        }
        _ => site.said.unwrap_or("Up as it is in the reader."),
    }
}

impl Sheet<'_> {
    /// What is asked where another place was named while a guide is up at the one before.
    fn moves(&self, site: &site::Shown<'_>, moves: &site::Moves) -> Vec<Node> {
        let (kit, state) = (self.kit, site.state);
        let to = if moves.repo == state.repo { format!("the branch {}", moves.branch) } else { moves.repo.clone() };
        let at = site_publish::shown_at(state);
        let asks = format!(
            "\u{201c}{}\u{201d} is still public at {at}. Before {to} is used, say what becomes of it.",
            state.title
        );
        let quiet = "Left there, it stays public and Neue no longer knows of it: only GitHub can take it down then.";
        let off = site.working;
        let does = vec![
            self.action(TAKE, "Take it down", PLAIN, site.problem.or(off)),
            self.action(LEAVE, "Leave it there", PLAIN, off),
            self.action(STAY, "Cancel", PLAIN, None),
        ];
        let does = Node::flow_across(self.px(8.0), Bias::CENTER, self.px(4.0), does).outside(vec![kit.flush_start()]);
        vec![kit.words(&asks, true, false), kit.words(quiet, false, true), does]
    }

    fn field(&self, line: &Line, called: &str, placeholder: &str, (least, most): (f32, f32)) -> Node {
        let wide = Modifier::WidthIn(self.kit.px(least), self.kit.px(most));
        crate::parts::called(self.forms.draw(self.kit, self.app, line, placeholder, true).outside(vec![wide]), called)
    }

    /// Where it goes up.
    fn repository(&mut self, site: &site::Shown<'_>) {
        let (kit, app, forms, state) = (self.kit, self.app, self.forms, site.state);
        let repo = self.field(&REPO, "Repository, owner and name", "owner/name", (180.0, 280.0));
        let fields = vec![repo, self.field(&BRANCH, "Branch", "main", (72.0, 120.0))];
        let mut said = vec![Node::row(self.px(8.0), Bias::CENTER, fields)];
        let (repo, branch) = (forms.says(app, &REPO), forms.says(app, &BRANCH));
        if !kotlin::is_blank(repo) {
            let wrong = site_publish::repo_problem(site_publish::repo_of(repo))
                .or_else(|| site_publish::branch_problem(kotlin::trim(branch)));
            said.extend(wrong.map(|words| kit.words(words, true, false)));
        }
        if let Some(moves) = site.moves.filter(|_| !kotlin::is_blank(&state.deck)) {
            said.extend(self.moves(site, moves));
        }
        let said = Node::column(self.px(4.0), Bias::START, said);
        self.row(
            "Repository",
            "The GitHub repository your host builds the site from, as owner/name, and its branch. The app writes one file \
             there, index.html; the rest of the repository is yours.",
            None,
            said,
        );
    }

    /// `SiteSection`.
    pub(super) fn site(&mut self) {
        let (kit, app, forms) = (self.kit, self.app, self.forms);
        let Some(site) = site::shown(app) else { return };
        let state = site.state;
        let at = site_publish::shown_at(state);
        let up = match () {
            () if !kotlin::is_blank(&state.deck) && site.stands == Stands::Orphan => {
                format!("\u{201c}{}\u{201d} is up at {at}, though its deck is deleted.", state.title)
            }
            () if !kotlin::is_blank(&state.deck) => format!("\u{201c}{}\u{201d} is up at {at}.", state.title),
            () if !kotlin::is_blank(&state.repo) => format!("Nothing of yours is up at {at}."),
            () if site.unread => site.problem.unwrap_or_default().to_string(),
            () => "Not set up.".to_string(),
        };
        let up = kit.words(&up, false, false);
        self.row(
            "Your site",
            "One guide at a time on your own site, such as example.com: the reader's Publish puts the guide you choose \
             there, in place of the one before. Nothing goes up, changes or comes down but by your click, and never your \
             notes or Heavy Swarm's chapters.",
            None,
            up,
        );

        self.repository(&site);

        let empty = forms.says(app, &TOKEN).is_empty();
        let placeholder = if site.has_token { "Saved \u{b7} type to change" } else { "None yet" };
        let mut token = vec![
            self.field(&TOKEN, "Token", placeholder, (160.0, 240.0)),
            self.action(SAVE, "Save", PLAIN, empty.then_some("Type a token first")),
        ];
        if site.has_token && empty {
            token.push(self.action(REMOVE, "Remove", PLAIN, None));
        }
        let goes = ActionStyle { goes: true, ..PLAIN };
        if !site.has_token {
            token.push(self.action(MAKE, "Make one", goes, None));
        }
        let token = Node::flow_across(self.px(8.0), Bias::CENTER, self.px(4.0), token);
        self.row(
            "Token",
            "A fine-grained GitHub token for that one repository, with Contents: read and write and nothing else. It is \
             kept with the app's secrets on this device: never synced, never in a backup.",
            None,
            token,
        );

        let off = site.problem.or(site.working);
        let help = help(&site);
        let mut does = Vec::new();
        if !kotlin::is_blank(&state.deck) {
            // Update is the one to press while the guide has changed since it went up.
            if site.stands != Stands::Orphan {
                does.push(self.action(
                    UPDATE,
                    "Update",
                    ActionStyle { primary: matches!(site.stands, Stands::Behind | Stands::OtherList), ..PLAIN },
                    off,
                ));
            }
            does.push(self.action(
                DOWN,
                "Take down",
                ActionStyle { primary: site.stands == Stands::Orphan, ..PLAIN },
                off,
            ));
        }
        if !kotlin::is_blank(&state.address) {
            does.push(self.action(OPEN, "Open", goes, None));
        }
        let does = Node::row(self.px(8.0), Bias::CENTER, does).outside(vec![kit.flush_start()]);
        self.row("The guide that is up", help, None, does);
    }
}

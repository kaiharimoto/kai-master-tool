//! The page handed to the system's screen reader (AccessKit): what [`neue_kit::reader`] says stands on it, in the words every
//! system's own accessibility has for it, and what a reader asks of it, in ours. Which system hears it is the window's: the
//! desktop's through winit, Android's through its view.
//!
//! Nothing here is made while no reader listens.

use accesskit::{
    Action, ActionData, ActionRequest, Affine, CustomAction, HasPopup, Live, Node, NodeId, Rect, Role, TextPosition,
    TextSelection, Toggled, TreeId, TreeInfo, TreeUpdate,
};
use neue_kit::reader::{Does, PAGE, Said, What};
use neue_pages::desk::Ask;

/// The one action of a thing's own a system lists beside its press: a right-click's.
const OTHER: i32 = 1;

/// What a reader asked, as the page takes it.
#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    /// Something of a thing.
    Of(Does, Ask),
    /// These words in a field, in place of what it says.
    Write(Does, String),
}

/// Where the caret of a field stands: the field's number, what is written in it, and what is chosen of that, as byte offsets, the
/// caret last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// The field.
    pub id: u64,
    /// Its words.
    pub text: String,
    /// From where to where it is chosen; twice the caret where nothing is.
    pub chosen: (usize, usize),
}

/// The whole of `page` as AccessKit has it, the keys on `focus` or on nothing, in a window called `title`; `written` is the field
/// being written in.
pub fn tree(page: &Said, focus: Option<u64>, title: &str, written: Option<&Written>) -> TreeUpdate {
    let mut nodes = Vec::new();
    told(page, title, written, &mut nodes);
    let on = focus.filter(|id| page.find(*id).is_some()).unwrap_or(PAGE);
    let info = TreeInfo { toolkit_name: Some("Neue UI".to_string()), ..TreeInfo::new(NodeId(PAGE)) };
    TreeUpdate { nodes, tree: Some(info), tree_id: TreeId::ROOT, focus: NodeId(on) }
}

/// The field `field` told to be at `row` of what it is searching, which is what is heard as the arrows move while it keeps the keys.
pub fn follows(told: &mut TreeUpdate, field: u64, row: u64) {
    if let Some((_, node)) = told.nodes.iter_mut().find(|(id, _)| *id == NodeId(field)) {
        node.set_active_descendant(NodeId(row));
    }
}

/// `told` as it stands in a view whose page begins at `x`, `y`: Android's, whose page keeps clear of the system's bars.
pub fn standing(mut told: TreeUpdate, (x, y): (i32, i32)) -> TreeUpdate {
    if let Some((_, root)) = told.nodes.iter_mut().find(|(id, _)| *id == NodeId(PAGE)) {
        root.set_transform(Affine::translate((f64::from(x), f64::from(y))));
    }
    told
}

/// Whether a dialog is told its words. Orca puts them together by itself without the title, and says them again where they are told.
const DESCRIBES: bool = cfg!(windows);

/// Whether a system's reader counts the rows it is given and goes by nothing else: a Mac's says "2 of 30" of a list of 233, for AccessKit
/// has no word there for how many there are.
const COUNTS: bool = cfg!(target_os = "macos");

/// How many there are in `list`, where not all of them are laid out.
fn more_than_told(list: &Said) -> Option<usize> {
    let rows = || list.inside.iter().filter_map(|inner| inner.place);
    rows().next().map(|(_, of)| of).filter(|of| *of > rows().count())
}

fn role(said: &Said) -> Role {
    match said.what {
        _ if said.id == PAGE => Role::Window,
        What::Words => Role::Label,
        What::Heading => Role::Heading,
        What::Picture => Role::Image,
        What::Button | What::Opens => Role::Button,
        What::Switch => Role::Switch,
        What::Choice => Role::RadioButton,
        What::MenuItem => Role::MenuItem,
        What::Field => Role::TextInput,
        What::Item => Role::ListBoxOption,
        // To VoiceOver no list, so that it counts nothing: each row of it says its own place.
        What::List if COUNTS && more_than_told(said).is_some() => Role::ScrollView,
        What::List if said.inside.iter().any(|inner| inner.what == What::Item) => Role::ListBox,
        What::List if said.scrolled.is_some() => Role::ScrollView,
        What::List => Role::Group,
        What::Dialog => Role::Dialog,
        What::Menu => Role::Menu,
        What::Note => Role::Status,
    }
}

/// The lines of a field, each a node of its own under it with its letters counted, which is what a reader reads them and follows the
/// caret by: a value alone is heard on Windows and not on Linux, and nowhere letter by letter. The field's `node` is told where the
/// caret is.
fn lines(said: &Said, node: &mut Node, written: Option<&Written>) -> Vec<(NodeId, Node)> {
    let value = said.value.as_deref().unwrap_or_default();
    let number = |i: usize| NodeId(said.id ^ (i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let mut of: Vec<&str> = value.split_inclusive('\n').collect();
    // One line where nothing is written, and one more after the last break.
    if value.is_empty() || value.ends_with('\n') {
        of.push("");
    }
    let place = |at: usize| {
        let mut left = at.min(value.len());
        for (i, line) in of.iter().enumerate() {
            if left < line.len() || i + 1 == of.len() {
                let character_index = line.char_indices().take_while(|(from, _)| *from < left).count();
                return TextPosition { node: number(i), character_index };
            }
            left -= line.len();
        }
        TextPosition { node: number(0), character_index: 0 }
    };
    // What stands in a field that hides it is not what is written there, and its caret is not told.
    if let Some(written) = written.filter(|w| w.id == said.id && w.text == value) {
        let (anchor, focus) = (place(written.chosen.0), place(written.chosen.1));
        node.set_text_selection(TextSelection { anchor, focus });
    }
    let [x0, y0, x1, y1] = said.at.map(f64::from);
    let run = |(i, line): (usize, &&str)| {
        let mut run = Node::new(Role::TextRun);
        run.set_bounds(Rect { x0, y0, x1, y1 });
        run.set_value(*line);
        // A letter is four bytes at most.
        run.set_character_lengths(line.chars().map(|c| c.len_utf8() as u8).collect::<Vec<_>>());
        (number(i), run)
    };
    of.iter().enumerate().map(run).collect()
}

fn told(said: &Said, title: &str, written: Option<&Written>, nodes: &mut Vec<(NodeId, Node)>) {
    let mut node = Node::new(role(said));
    let [x0, y0, x1, y1] = said.at.map(f64::from);
    node.set_bounds(Rect { x0, y0, x1, y1 });
    match said.what {
        _ if said.id == PAGE => node.set_label(title),
        // Words on their own are their value: a label would name them by themselves.
        What::Words => node.set_value(said.name.as_str()),
        _ if !said.name.is_empty() => node.set_label(said.name.as_str()),
        _ => {}
    }
    if let Some(more) = &said.more {
        node.set_description(more.as_str());
    }
    if DESCRIBES && said.what == What::Dialog && said.more.is_none() {
        // Its own words: NVDA would put them together of whatever stands in it, its title again among them (B1515).
        let words = said.words();
        if !words.is_empty() {
            node.set_description(words);
        }
    }
    match (said.what, said.on) {
        (What::Item, Some(true)) => node.set_selected(true),
        // One that is not says nothing of it: NVDA would say "not selected" of each card of a hand (B1512).
        (What::Item, Some(false)) => {}
        (_, Some(on)) => node.set_toggled(if on { Toggled::True } else { Toggled::False }),
        _ => {}
    }
    match said.what {
        What::Opens => node.set_has_popup(HasPopup::Menu),
        What::Field => node.set_value(said.value.as_deref().unwrap_or_default()),
        What::Dialog | What::Menu => node.set_modal(),
        What::Note => {
            // Said whole, its action after its words: what is new in a tree is told in no order (B1513).
            let words = std::iter::once(said.name.as_str()).chain(said.inside.iter().map(|own| own.name.as_str()));
            let words: Vec<&str> = words.map(|words| words.trim_end_matches('.')).collect();
            if words.len() > 1 {
                node.set_label(words.join(". "));
            }
            node.set_live(Live::Polite);
        }
        _ => {}
    }
    if let Some(level) = said.level {
        // AccessKit counts from 0.
        node.set_level(usize::from(level).saturating_sub(1));
    }
    if matches!(said.does, Does::Stands(_)) {
        node.add_action(Action::ScrollIntoView);
    }
    if said.off {
        node.set_disabled();
    }
    if let Some((at, _)) = said.place {
        node.set_position_in_set(at);
    }
    // How many there are is the list's to say, also of those it has not laid out.
    if let Some((_, of)) = said.inside.iter().find_map(|inner| inner.place) {
        node.set_size_of_set(of);
    }
    if let Some((by, most)) = said.scrolled {
        node.set_clips_children();
        node.set_scroll_y(f64::from(by));
        node.set_scroll_y_min(0.0);
        node.set_scroll_y_max(f64::from(most));
        if by < most {
            node.add_action(Action::ScrollDown);
        }
        if by > 0 {
            node.add_action(Action::ScrollUp);
        }
    }
    if matches!(said.does, Does::Press(_) | Does::Hands(_)) && !said.off {
        node.add_action(Action::Click);
        node.add_action(Action::Focus);
        if matches!(said.does, Does::Press(_)) {
            node.add_action(Action::ScrollIntoView);
        }
        if said.what == What::Field {
            node.add_action(Action::SetValue);
        }
        if let Some(also) = &said.also {
            node.add_action(Action::ShowContextMenu);
            node.add_action(Action::CustomAction);
            node.set_custom_actions(vec![CustomAction { id: OTHER, description: also.clone() }]);
        }
    }
    let runs = if said.what == What::Field { lines(said, &mut node, written) } else { Vec::new() };
    let inside = said.inside.iter().map(|inner| NodeId(inner.id));
    node.set_children(runs.iter().map(|(id, _)| *id).chain(inside).collect::<Vec<_>>());
    nodes.push((NodeId(said.id), node));
    nodes.extend(runs);
    for inner in &said.inside {
        let at = nodes.len();
        told(inner, title, written, nodes);
        if said.what == What::Note
            && let Some((_, own)) = nodes.get_mut(at)
        {
            own.set_live(Live::Off);
        }
        if COUNTS
            && let (Some(_), Some((at, of))) = (more_than_told(said), inner.place)
            && let Some((_, own)) = nodes.iter_mut().rfind(|(id, _)| id.0 == inner.id)
        {
            own.set_label(format!("{}, {} of {of}", inner.name, at + 1));
        }
    }
}

/// What `request` asks of `page`; none for what is not there any more, or cannot be asked of it.
pub fn asked(page: &Said, request: &ActionRequest) -> Option<Asked> {
    let said = page.find(request.target_node.0)?;
    let does = said.does.clone();
    if said.off || does == Does::Nothing {
        return None;
    }
    let ask = match (request.action, &request.data) {
        (Action::Click, _) => Ask::Press,
        (Action::ShowContextMenu, _) | (Action::CustomAction, Some(ActionData::CustomAction(OTHER))) => Ask::Other,
        (Action::Focus, _) => {
            // A card is looked at where it is: only its press picks it out.
            if matches!(does, Does::Hands(_)) && said.what != What::Field {
                return None;
            }
            Ask::Focus
        }
        (Action::ScrollIntoView, _) => Ask::Show,
        (Action::ScrollDown, _) => Ask::On,
        (Action::ScrollUp, _) => Ask::Back,
        (Action::SetValue, Some(ActionData::Value(words))) if said.what == What::Field => {
            return Some(Asked::Write(does, words.to_string()));
        }
        _ => return None,
    };
    Some(Asked::Of(does, ask))
}

/// A page with nothing on it.
pub fn nothing() -> Said {
    Said { id: PAGE, ..Said::default() }
}

/// The number of what the page's own hands know as `name`.
pub fn handled(page: &Said, name: &str) -> Option<u64> {
    page.all().into_iter().find(|said| said.does == Does::Hands(name.to_string())).map(|said| said.id)
}

//! The page handed to the system's screen reader (AccessKit): what [`neue_kit::reader`] says stands on it, in the words every
//! system's own accessibility has for it, and what a reader asks of it, in ours. Which system hears it is the window's: the
//! desktop's through winit, Android's through its view.
//!
//! Nothing here is made while no reader listens.

use accesskit::{
    Action, ActionData, ActionRequest, Affine, CustomAction, HasPopup, Live, Node, NodeId, Rect, Role, Toggled, TreeId,
    TreeInfo, TreeUpdate,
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

/// The whole of `page` as AccessKit has it, the keys on `focus` or on nothing, in a window called `title`.
pub fn tree(page: &Said, focus: Option<u64>, title: &str) -> TreeUpdate {
    let mut nodes = Vec::new();
    told(page, title, &mut nodes);
    let on = focus.filter(|id| page.find(*id).is_some()).unwrap_or(PAGE);
    let info = TreeInfo { toolkit_name: Some("Neue UI".to_string()), ..TreeInfo::new(NodeId(PAGE)) };
    TreeUpdate { nodes, tree: Some(info), tree_id: TreeId::ROOT, focus: NodeId(on) }
}

/// `told` as it stands in a view whose page begins at `x`, `y`: Android's, whose page keeps clear of the system's bars.
pub fn standing(mut told: TreeUpdate, (x, y): (i32, i32)) -> TreeUpdate {
    if let Some((_, root)) = told.nodes.iter_mut().find(|(id, _)| *id == NodeId(PAGE)) {
        root.set_transform(Affine::translate((f64::from(x), f64::from(y))));
    }
    told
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
        What::List if said.inside.iter().any(|inner| inner.what == What::Item) => Role::ListBox,
        What::List if said.scrolled.is_some() => Role::ScrollView,
        What::List => Role::Group,
        What::Dialog => Role::Dialog,
        What::Menu => Role::Menu,
        What::Note => Role::Status,
    }
}

fn told(said: &Said, title: &str, nodes: &mut Vec<(NodeId, Node)>) {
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
    match (said.what, said.on) {
        (What::Item, Some(on)) => node.set_selected(on),
        (_, Some(on)) => node.set_toggled(if on { Toggled::True } else { Toggled::False }),
        _ => {}
    }
    match said.what {
        What::Opens => node.set_has_popup(HasPopup::Menu),
        What::Field => node.set_value(said.value.as_deref().unwrap_or_default()),
        What::Dialog | What::Menu => node.set_modal(),
        What::Note => node.set_live(Live::Polite),
        _ => {}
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
    node.set_children(said.inside.iter().map(|inner| NodeId(inner.id)).collect::<Vec<_>>());
    nodes.push((NodeId(said.id), node));
    for inner in &said.inside {
        told(inner, title, nodes);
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

/// The number of what the keys are on, by the name of its press or what the page's own hands know it by; else the newest thing
/// open over the page, which is where the reader is until the keys stand somewhere in it.
pub fn focused(page: &Said, name: Option<&str>) -> Option<u64> {
    let all = page.all();
    let on = name.and_then(|name| {
        all.iter().find(|said| matches!(&said.does, Does::Press(own) | Does::Hands(own) if own == name))
    });
    let open = || all.iter().rfind(|said| matches!(said.what, What::Dialog | What::Menu));
    on.or_else(open).map(|said| said.id)
}

//! `core/world/desk/BrowserTabs.kt`: the World's Browser's tabs, a value kept in `desk.json`.
//!
//! Parity lanes: `world-tabs`, `world-desk`.

use crate::ai::first_min;
use crate::kotlinx_class;

use super::super::world::{AI, YOU};
use super::world_address::{self, HOME, WorldAddress};

kotlinx_class! {
    /// `Tab`: a page, its history either way, and who opened it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Tab {
        /// Its id, `t<n>`.
        "id" => pub id: String,
        /// The page it shows.
        "address" => pub address: String = HOME.to_string(),
        /// Where it was, the last one last.
        "back" => pub back: Vec<String> = Vec::new(),
        /// Where it came back from, the nearest first.
        "forward" => pub forward: Vec<String> = Vec::new(),
        /// Who opened it.
        "by" => pub by: String = YOU.to_string(),
        /// In which of Ai's turns.
        "turn" => pub turn: i32 = 0,
        /// Whether the person kept it.
        "kept" => pub kept: bool = false,
        /// Ai changed it while it was not selected.
        "mark" => pub mark: bool = false,
        /// When it was opened.
        "opened" => pub opened: i64 = 0,
        /// What made it, so related pages sit together.
        "group" => pub group: Option<String> = None,
    }
}

impl Tab {
    /// `Tab(id, address)`, the rest at their defaults.
    #[must_use]
    pub fn new(id: String, address: &str) -> Self {
        Self {
            id,
            address: address.to_string(),
            back: Vec::new(),
            forward: Vec::new(),
            by: YOU.to_string(),
            turn: 0,
            kept: false,
            mark: false,
            opened: 0,
            group: None,
        }
    }

    /// `byAi`.
    #[must_use]
    pub fn by_ai(&self) -> bool {
        self.by == AI
    }

    /// `parsed`.
    #[must_use]
    pub fn parsed(&self) -> WorldAddress {
        world_address::parse(&self.address)
    }
}

kotlinx_class! {
    /// `BrowserTabs`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct BrowserTabs {
        /// The tabs, in the strip's order.
        "tabs" => pub tabs: Vec<Tab> = Vec::new(),
        /// The selected one's id.
        "selected" => pub selected: Option<String> = None,
        /// The next tab's number, so a closed tab's id is never used again.
        "next" => pub next: i32 = 1,
    }
}

impl Default for BrowserTabs {
    fn default() -> Self {
        Self { tabs: Vec::new(), selected: None, next: 1 }
    }
}

/// `BrowserTabs.MAX_TABS`.
pub const MAX_TABS: usize = 20;
/// `BrowserTabs.MAX_HISTORY`: how many steps back and forward a tab keeps.
pub const MAX_HISTORY: usize = 50;

/// `open`'s settings: who opened the tab, in which turn, whether it is selected, and what made it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opening<'a> {
    /// `at`.
    pub at: i64,
    /// `by`.
    pub by: &'a str,
    /// `turn`.
    pub turn: i32,
    /// `select`.
    pub select: bool,
    /// `group`.
    pub group: Option<&'a str>,
}

/// `(back + address).takeLast(MAX_HISTORY)`.
fn kept_last(back: &[String], address: &str) -> Vec<String> {
    let mut out = back.to_vec();
    out.push(address.to_string());
    out.drain(..out.len().saturating_sub(MAX_HISTORY));
    out
}

impl BrowserTabs {
    fn at(&self, id: &str) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    fn selected_at(&self) -> Option<usize> {
        self.selected.as_deref().and_then(|s| self.at(s))
    }

    /// `current`: the selected tab.
    #[must_use]
    pub fn current(&self) -> Option<&Tab> {
        self.selected.as_deref().and_then(|s| self.tab(s))
    }

    /// `tab(id)`.
    #[must_use]
    pub fn tab(&self, id: &str) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == id)
    }

    /// `showing(address)`: the tab on it, if one is.
    #[must_use]
    pub fn showing(&self, address: &str) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.address == address)
    }

    /// `open(address, …)`: a new tab beside the selected one, or after the last of its group; the 21st closes the oldest
    /// that may go.
    #[must_use]
    pub fn open(&self, address: &str, how: &Opening) -> Self {
        let t = Tab {
            by: how.by.to_string(),
            turn: how.turn,
            mark: !how.select && self.selected.is_some() && how.by == AI,
            opened: how.at,
            group: how.group.map(str::to_string),
            ..Tab::new(format!("t{}", self.next), address)
        };
        let id = t.id.clone();
        let mut tabs = self.tabs.clone();
        tabs.insert(self.place(how.group).map_or(self.tabs.len(), |i| i + 1), t);
        let selected = if how.select || self.selected.is_none() { Some(id) } else { self.selected.clone() };
        Self { tabs, selected, next: self.next.wrapping_add(1) }.trim()
    }

    /// `show(board, …)`: a board's page in a tab. One already on it is selected or marked in place; `how.select` is
    /// Kotlin's `raise`.
    #[must_use]
    pub fn show(&self, board: &str, how: &Opening) -> Self {
        let address = WorldAddress::Board(board.to_string()).format();
        let Some(there) = self.showing(&address) else { return self.open(&address, how) };
        let id = there.id.clone();
        if how.select {
            self.select(&id)
        } else if self.selected.as_ref() == Some(&id) {
            self.clone()
        } else {
            self.edit(&id, |t| t.mark = true)
        }
    }

    /// `go(id, address)`: where it was goes on its back stack, and forward is cleared.
    #[must_use]
    pub fn go(&self, id: &str, address: &str) -> Self {
        self.edit(id, |t| {
            if t.address != address {
                t.back = kept_last(&t.back, &t.address);
                t.address = address.to_string();
                t.forward.clear();
            }
        })
    }

    /// `back(id)`.
    #[must_use]
    pub fn back(&self, id: &str) -> Self {
        self.edit(id, |t| {
            if let Some(to) = t.back.pop() {
                t.forward.insert(0, std::mem::replace(&mut t.address, to));
                t.forward.truncate(MAX_HISTORY);
            }
        })
    }

    /// `forward(id)`.
    #[must_use]
    pub fn forward(&self, id: &str) -> Self {
        self.edit(id, |t| {
            if !t.forward.is_empty() {
                let to = t.forward.remove(0);
                t.back = kept_last(&t.back, &t.address);
                t.address = to;
            }
        })
    }

    /// `close(id)`: the tab to its right is selected, else the one to its left.
    #[must_use]
    pub fn close(&self, id: &str) -> Self {
        let Some(i) = self.at(id) else { return self.clone() };
        let rest: Vec<Tab> = self.tabs.iter().filter(|t| t.id != id).cloned().collect();
        let selected = if self.selected.as_deref() == Some(id) {
            rest.get(i).or_else(|| i.checked_sub(1).and_then(|j| rest.get(j))).map(|t| t.id.clone())
        } else {
            self.selected.clone()
        };
        Self { tabs: rest, selected, next: self.next }
    }

    /// `select(id)`: its mark goes.
    #[must_use]
    pub fn select(&self, id: &str) -> Self {
        if self.tab(id).is_none() {
            return self.clone();
        }
        Self { selected: Some(id.to_string()), ..self.edit(id, |t| t.mark = false) }
    }

    /// `step(steps)`: the tab that many along from the selected one, wrapping.
    #[must_use]
    pub fn step(&self, steps: i32) -> Self {
        let Ok(size) = i32::try_from(self.tabs.len()) else { return self.clone() };
        if size == 0 {
            return self.clone();
        }
        let i = self.selected_at().and_then(|i| i32::try_from(i).ok()).unwrap_or(0);
        let to = (i.wrapping_add(steps) % size + size) % size;
        self.select(&self.tabs[usize::try_from(to).unwrap_or(0)].id)
    }

    /// The tab a new one opens after: the last of its group when that is open, else the selected one; none at the end.
    fn place(&self, group: Option<&str>) -> Option<usize> {
        group.and_then(|g| self.tabs.iter().rposition(|t| t.group.as_deref() == Some(g))).or_else(|| self.selected_at())
    }

    /// `jump(n)`: the `n`th tab from 1 to 8, and 9 the last.
    #[must_use]
    pub fn jump(&self, n: i32) -> Self {
        let t = match n {
            9 => self.tabs.last(),
            1..=8 => usize::try_from(n - 1).ok().and_then(|i| self.tabs.get(i)),
            _ => None,
        };
        t.map_or_else(|| self.clone(), |t| self.select(&t.id))
    }

    /// `startsGroup(i)`: whether a divider stands before the tab at `i`.
    #[must_use]
    pub fn starts_group(&self, i: usize) -> bool {
        i > 0 && i < self.tabs.len() && self.tabs[i].group != self.tabs[i - 1].group
    }

    /// `move(id, to)`: dragged to stand there.
    #[must_use]
    pub fn move_to(&self, id: &str, to: i32) -> Self {
        let Some(t) = self.tab(id).cloned() else { return self.clone() };
        let mut tabs: Vec<Tab> = self.tabs.iter().filter(|t| t.id != id).cloned().collect();
        let at = usize::try_from(to).unwrap_or(0).min(tabs.len());
        tabs.insert(at, t);
        Self { tabs, ..self.clone() }
    }

    /// `keep(id, kept)`.
    #[must_use]
    pub fn keep(&self, id: &str, kept: bool) -> Self {
        self.edit(id, |t| t.kept = kept)
    }

    /// `changed(address)`: the tabs on it are marked, but the selected one.
    #[must_use]
    pub fn changed(&self, address: &str) -> Self {
        let mut out = self.clone();
        for t in &mut out.tabs {
            if t.address == address && Some(&t.id) != self.selected.as_ref() {
                t.mark = true;
            }
        }
        out
    }

    fn edit(&self, id: &str, f: impl Fn(&mut Tab)) -> Self {
        let mut out = self.clone();
        out.tabs.iter_mut().filter(|t| t.id == id).for_each(f);
        out
    }

    /// At most [`MAX_TABS`]: Ai's oldest unkept, unselected tab closes first, then anyone's.
    fn trim(self) -> Self {
        let mut t = self;
        while t.tabs.len() > MAX_TABS {
            let loose = || t.tabs.iter().filter(|x| !x.kept && Some(&x.id) != t.selected.as_ref());
            let victim =
                first_min(loose().filter(|x| x.by_ai()), |x| x.opened).or_else(|| first_min(loose(), |x| x.opened));
            let Some(id) = victim.map(|v| v.id.clone()) else { break };
            t = t.close(&id);
        }
        t
    }
}

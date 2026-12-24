//! Tabs told apart at a glance (`browser/TabStripView.kt`, `docs/world/READABILITY.md` §4): each its number, the card it is
//! about and the words that tell it from its neighbours; past the room, whole tabs and a count. A pointer that rests on one, or
//! a finger held there, shows its page, small. The count opens every tab as a picture: found, closed and reordered there.

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlin;
use neue_core::world::desk::browser_tabs::Tab;
use neue_core::world::desk::{tab_strip, tab_titles};
use neue_kit::grounds::Ground;
use neue_kit::kit::{ActionStyle, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use super::boards::Paints;
use super::view::View;
use super::{World, pages};
use crate::shell::{Drawn, keys};
use crate::world::Worlds;

/// `<id>`: a tab, in the strip or a phone's list; its `×`; its picture; the page under the strip.
pub(super) const TAB: &str = "world:browser:tab:";
pub(super) const SHUT: &str = "world:browser:shut:";
pub(super) const PICTURE: &str = "world:browser:picture:";
pub(super) const PEEK: &str = "world:browser:peek:";
pub(super) const NEW: &str = "world:browser:new";
/// Every tab, as pictures, and back to the page.
pub(super) const ALL: &str = "world:browser:all";
pub(super) const DONE: &str = "world:browser:done";
/// The line a tab is found by.
pub(super) const FIND: &str = "world:field:tabs";
/// What the pictures scroll in.
pub(super) const OVERVIEW: &str = "scroll:world:pictures";
/// The strip, where Ai stands as it opens one.
pub(super) const STRIP: &str = "world:tabstrip";

/// How tall the strip is, dp.
pub(super) const TAB_H: f32 = 36.0;
/// About how wide a letter is, dp.
const LETTER: f32 = 7.1;
/// How long a pointer rests on a tab before its page is shown, ms.
const PEEK_AFTER: i64 = 450;
/// How wide the page under the strip is, and a picture, dp.
const PEEK_W: f32 = 300.0;
const CARD_W: f32 = 236.0;

/// `TabFace`: what is said of a tab.
pub(super) struct TabFace {
    pub title: String,
    card: Option<String>,
    pub source: String,
}

impl View<'_> {
    pub(super) fn tab_face(&self, t: &Tab) -> TabFace {
        let a = t.parsed();
        TabFace {
            title: pages::page_title(self.worlds, &a),
            card: pages::lead(self.worlds, t),
            source: pages::page_source(self, &a),
        }
    }

    /// The card a page is about, `width` dp wide.
    pub(super) fn lead(&self, face: &TabFace, width: f32, at: usize) -> Option<Node> {
        let name = face.card.as_ref()?;
        let paints = Paints { kit: self.kit, app: self.app, worlds: self.worlds, pictures: &self.page.pictures };
        Some(paints.chip_of(name, at, width))
    }

    /// A tab's `×`.
    pub(super) fn shut(&self, t: &Tab) -> Node {
        self.kit.glyph("\u{d7}", false, false).pressing(Press::labelled(format!("{SHUT}{}", t.id), "Close tab"))
    }

    /// How many tabs are in sight, how wide each is, and the first of them.
    fn fits(&self, width: i32) -> (tab_strip::Fit, usize) {
        let all = self.worlds.tabs();
        let count = i32::try_from(all.tabs.len()).unwrap_or(i32::MAX);
        let fit = tab_strip::fit(f64::from(width as f32 / self.kit.density), count);
        let on = all.selected.as_ref().and_then(|on| all.tabs.iter().position(|t| t.id == *on));
        let on = on.and_then(|i| i32::try_from(i).ok()).unwrap_or(-1);
        let first = tab_strip::follow(self.page.surf.first.get(), on, fit.shown, count);
        self.page.surf.first.set(first);
        (fit, usize::try_from(first).unwrap_or(0))
    }

    /// `BrowserTabStrip`.
    pub(super) fn tab_strip(&self, width: i32) -> Node {
        let (kit, all) = (self.kit, self.worlds.tabs());
        let (fit, first) = self.fits(width);
        let titles: Vec<String> = all.tabs.iter().map(|t| pages::page_title(self.worlds, &t.parsed())).collect();
        let shown = all.tabs.iter().enumerate().skip(first).take(usize::try_from(fit.shown).unwrap_or(0));
        let mut row: Vec<Node> = shown.map(|(i, t)| self.tab_cell((i, t), fit.width as f32, &titles)).collect();
        let new = Press::labelled(NEW, "New tab").tip("A new tab", keys(DeskAction::WorldTabNew).as_deref());
        row.push(
            kit.glyph("+", false, false)
                .outside(vec![Modifier::Width(self.px(tab_strip::NEW_W as f32)), Modifier::Press(new)]),
        );
        row.push(Node::space().weighted(1.0, true));
        let (words, tip) = if fit.hidden > 0 {
            (format!("+{}", fit.hidden), format!("{} more \u{2014} every tab, as pictures", fit.hidden))
        } else {
            (all.tabs.len().to_string(), "Every tab, as pictures".to_string())
        };
        let press = Press::new(ALL).caption("All tabs").tip(&tip, None);
        let count = self.act(&words, ActionStyle { opens: true, ..ActionStyle::default() }, press);
        row.push(
            Node::stack((Bias::CENTER, Bias::CENTER), vec![count])
                .outside(vec![Modifier::Width(self.px(tab_strip::LIST_W as f32)), Modifier::FillMaxHeight]),
        );
        Node::row(0, Bias::CENTER, row).outside(vec![
            Modifier::Width(width),
            Modifier::Height(self.px(TAB_H)),
            Modifier::Named(STRIP.into()),
        ])
    }

    /// `TabCell`.
    fn tab_cell(&self, (i, t): (usize, &Tab), width: f32, titles: &[String]) -> Node {
        let (kit, all) = (self.kit, self.worlds.tabs());
        let on = all.selected.as_deref() == Some(t.id.as_str());
        let face = self.tab_face(t);
        let hot = self.page.surf.hot.as_ref().is_some_and(|(id, _)| *id == t.id);
        let closes = hot || on || self.phone();
        // Another run's pages begin here: a gutter before the tab.
        let lead = if all.starts_group(i) && !on { 20.0 } else { 8.0 };
        let less = [(i < 9, 16.0), (t.mark, 12.0), (face.card.is_some(), 19.0), (closes, 24.0)];
        let room = width - lead - 4.0 - less.into_iter().filter(|(is, _)| *is).map(|(_, dp)| dp).sum::<f32>();
        let mut others = titles.to_vec();
        if let Some(own) = others.iter().position(|title| *title == face.title) {
            others.remove(own);
        }
        let short = tab_titles::short(&face.title, (room / LETTER) as usize, &others);
        let (role, ink) = if on { (Role::TextMedium, kit.colors.ink) } else { (Role::Text, kit.colors.quiet) };
        let mut said = Vec::new();
        if i < 9 {
            said.push(kit.label(&(i + 1).to_string(), true).outside(vec![Modifier::Width(self.px(10.0))]));
        }
        if t.mark {
            said.push(kit.label("\u{2022}", false));
        }
        said.extend(self.lead(&face, 13.0, i));
        said.push(kit.nu_text(&short, role, ink, Some(1), TextAlign::Left).weighted(1.0, true));
        if closes {
            said.push(self.shut(t));
        }
        let press = Press { label: Some(face.title.clone()), ..Press::new(format!("{TAB}{}", t.id)) };
        let press = press.tip(&format!("{} \u{b7} {}", face.title, face.source), None).with_menu();
        Node::row(self.px(6.0), Bias::CENTER, said).outside(vec![
            Modifier::Width(self.px(width)),
            Modifier::FillMaxHeight,
            Modifier::Press(if on { press } else { press.caption("Show") }),
            Modifier::Padding(self.px(lead), 0, self.px(4.0), 0),
        ])
    }

    /// `TabPeek`: a tab's page, small, under it, held inside the window.
    pub(super) fn peek(&self, width: i32) -> Option<Node> {
        let (kit, all) = (self.kit, self.worlds.tabs());
        let id = self.worlds.browser.peek.as_ref().filter(|id| all.selected.as_ref() != Some(*id))?;
        let (i, t) = all.tabs.iter().enumerate().find(|(_, t)| t.id == *id)?;
        let (fit, first) = self.fits(width);
        let before = i.checked_sub(first).filter(|k| i32::try_from(*k).is_ok_and(|k| k < fit.shown)).unwrap_or(0);
        let x = i32::try_from(before).unwrap_or(0) * self.px(fit.width as f32);
        let x = x.min(width - self.px(PEEK_W)).max(0);
        let face = self.tab_face(t);
        let title = kit.nu_text(&face.title, Role::Text, kit.colors.ink, Some(3), TextAlign::Left);
        let mut named: Vec<Node> = self.lead(&face, 18.0, i).into_iter().collect();
        named.push(title.weighted(1.0, true));
        let said =
            vec![Node::row(self.px(8.0), Bias::CENTER, named), kit.words_line(&face.source, true, TextAlign::Left)];
        let (across, down) = (self.px(16.0), self.px(10.0));
        let said = Node::column(0, Bias::START, said)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(across, down, across, down)]);
        let page = self.page_small(&t.parsed(), (PEEK_W, PEEK_W * 0.6), 0.4);
        let over = Node::column(0, Bias::START, vec![page, said]).outside(vec![
            Modifier::Width(self.px(PEEK_W)),
            Modifier::Ground(Ground::Over(kit.colors.paper)),
            Modifier::Press(Press::new(format!("{PEEK}{id}")).caption("Show")),
        ]);
        Some(Node::place(vec![(x, self.px(TAB_H) + 2)], vec![over]))
    }

    /// `TabOverview`: every tab as a picture.
    pub(super) fn overview(&self, (width, height): (i32, i32)) -> Node {
        let (kit, all) = (self.kit, self.worlds.tabs());
        let faces: Vec<TabFace> = all.tabs.iter().map(|t| self.tab_face(t)).collect();
        let query = self.page.drafts.get(FIND).map_or("", String::as_str);
        let needle = kotlin::lowercase(kotlin::trim(query));
        let blank = kotlin::is_blank(query);
        let shown: Vec<usize> = (0..all.tabs.len())
            .filter(|i| {
                let has = |text: &str| kotlin::lowercase(text).contains(&needle);
                let face = &faces[*i];
                needle.is_empty()
                    || has(&face.title)
                    || has(&all.tabs[*i].address)
                    || face.card.as_ref().is_some_and(|card| has(card))
            })
            .collect();
        let (pad, gap, down) = (self.px(16.0), self.px(16.0), self.px(10.0));
        let find = self.field(FIND, None, "Find a tab by its title, its card or its address");
        let done = Press::labelled(DONE, "Back to the page");
        let head = vec![
            kit.label(&format!("{} tabs", all.tabs.len()), true),
            find.weighted(1.0, true),
            kit.glyph("\u{d7}", false, false).pressing(done),
        ];
        let head = Node::row(gap, Bias::CENTER, head)
            .outside(vec![Modifier::Width(width), Modifier::Padding(pad, down, self.px(4.0), down)]);
        let tall =
            neue_kit::layout::measure(&head, neue_kit::layout::Constraints::up_to(width, neue_kit::layout::INFINITY));
        let room = (height - tall.bounds.height).max(0);
        let dp = width as f32 / kit.density;
        let across = (((dp - 32.0) / (CARD_W + 16.0)) as usize).max(1);
        let mut rows = Vec::new();
        if shown.is_empty() {
            let words = format!("No tab has \u{201c}{}\u{201d} in its title, card or address.", kotlin::trim(query));
            rows.push(kit.words(&words, false, true));
        }
        // What one thing made stands together, in the tabs' order; what was found stands as it was found.
        let mut groups: Vec<Vec<usize>> = Vec::new();
        for i in shown {
            match groups.last_mut().filter(|_| !blank || !all.starts_group(i)) {
                Some(group) => group.push(i),
                None => groups.push(vec![i]),
            }
        }
        for group in groups {
            if blank && all.tabs[group[0]].group.is_some() {
                rows.push(kit.label(&group_label(&faces[group[0]].source, group.len()), false));
            }
            for row in group.chunks(across) {
                let cards = row.iter().map(|i| self.picture(*i, &faces[*i], blank)).collect();
                rows.push(Node::row(gap, Bias::START, cards));
            }
        }
        let list = Node::column(gap, Bias::START, rows).outside(vec![
            Modifier::Width(width),
            Modifier::Height(room),
            Modifier::Named(OVERVIEW.into()),
            Modifier::VerticalScrolled(0, self.app.scrolled(OVERVIEW)),
            Modifier::Padding(pad, pad, pad, pad),
        ]);
        Node::column(0, Bias::START, vec![head, list])
    }

    /// `OverviewCard`: a tab's page, its number and its name; carried, only its room.
    fn picture(&self, i: usize, face: &TabFace, moves: bool) -> Node {
        let t = &self.worlds.tabs().tabs[i];
        let card = self.card(i, face);
        if self.page.hands.picture().is_some_and(|carried| carried.id == t.id) {
            // It is drawn under the hand; its place is kept for it.
            let tall = neue_kit::layout::measure(
                &card,
                neue_kit::layout::Constraints::up_to(self.px(CARD_W), neue_kit::layout::INFINITY),
            );
            return Node::space().outside(vec![Modifier::Width(self.px(CARD_W)), Modifier::Height(tall.bounds.height)]);
        }
        let press = Press::new(format!("{PICTURE}{}", t.id));
        let press = if moves { press.caption("Show, or drag to move").handed() } else { press.caption("Show") };
        card.outside(vec![Modifier::Press(press)])
    }

    fn card(&self, i: usize, face: &TabFace) -> Node {
        let (kit, all) = (self.kit, self.worlds.tabs());
        let t = &all.tabs[i];
        let on = all.selected.as_deref() == Some(t.id.as_str());
        let mut row = Vec::new();
        if i < 9 {
            row.push(kit.label(&(i + 1).to_string(), true));
        }
        if t.mark {
            row.push(kit.label("\u{2022}", false));
        }
        row.extend(self.lead(face, 14.0, i));
        row.push(Node::space().weighted(1.0, true));
        if t.kept {
            row.push(kit.label("Kept", true));
        }
        row.push(self.shut(t));
        let role = if on { Role::TextMedium } else { Role::Text };
        let said = vec![
            Node::row(self.px(6.0), Bias::CENTER, row),
            kit.nu_text(&face.title, role, kit.colors.ink, Some(2), TextAlign::Left),
            kit.words_line(&face.source, true, TextAlign::Left),
        ];
        let down = self.px(8.0);
        let said = Node::column(0, Bias::START, said)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, down, 0, down)]);
        let page = self.page_small(&t.parsed(), (CARD_W, CARD_W * 0.58), 0.26);
        Node::column(0, Bias::START, vec![page, said]).outside(vec![Modifier::Width(self.px(CARD_W))])
    }

    /// The picture under the hand, on the ground held for it, over the others.
    pub(super) fn carried(&self) -> Option<Node> {
        let carried = self.page.hands.picture()?;
        let i = self.worlds.tabs().tabs.iter().position(|t| t.id == carried.id)?;
        let face = self.tab_face(&self.worlds.tabs().tabs[i]);
        let card = self.card(i, &face).outside(vec![Modifier::Ground(Ground::Over(self.kit.colors.paper))]);
        let (from, by, d) = (carried.from, carried.by, self.kit.density);
        let (x, y) = (from.0 + by.0 * d, from.1 + by.1 * d);
        Some(Node::place(vec![(x.round() as i32, y.round() as i32)], vec![card]))
    }
}

/// `groupLabel`: what made these pages, and how many they are.
fn group_label(source: &str, n: usize) -> String {
    let made = source.split(" \u{b7} ran").next().unwrap_or(source);
    let made = made.split(" \u{b7} pinned").next().unwrap_or(made);
    let made = if kotlin::is_blank(made) { "Pages" } else { made };
    format!("{made} \u{b7} {n} page{}", if n == 1 { "" } else { "s" })
}

impl World {
    /// The pointer over the tabs: the one it rests on, whose page is put away as it leaves. Whether that is another.
    pub(super) fn over_tabs(&mut self, w: &mut Worlds, drawn: &Drawn<'_>, at: Option<(f32, f32)>) -> bool {
        let over = at.and_then(|(x, y)| {
            let wall = drawn.placed.hit(crate::shell::WALL, x, y)?;
            if wall != super::windows::wall(neue_core::world::desk::app_ref::BuiltInApp::Browser.id()) {
                return None;
            }
            let holds = |r: &[f32; 4]| x >= r[0] && y >= r[1] && x < r[2] && y < r[3];
            let on = drawn.placed.presses().into_iter().find(|(p, r)| p.name.starts_with(TAB) && holds(r))?;
            Some(on.0.name[TAB.len()..].to_string())
        });
        let was = self.surf.hot.as_ref().map(|(id, _)| id.clone());
        if was == over {
            return false;
        }
        if w.browser.peek == was {
            w.browser.peek = None;
        }
        self.surf.hot = over.map(|id| (id, Some(w.now() + PEEK_AFTER)));
        true
    }

    /// When the tab under the pointer has been rested on for long enough: none once its page was shown for it.
    pub(super) fn peeks_at(&self) -> Option<i64> {
        self.surf.hot.as_ref().and_then(|(_, at)| *at)
    }

    /// Its page shown once it was, and once alone. Whether it is now.
    pub(super) fn rests(&mut self, w: &mut Worlds) -> bool {
        let now = w.now();
        let Some((id, at)) = self.surf.hot.as_mut() else { return false };
        let rested = at.take_if(|at| *at <= now).is_some();
        if rested {
            w.browser.peek = Some(id.clone());
        }
        rested
    }
}

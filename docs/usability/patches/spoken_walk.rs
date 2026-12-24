//! What a screen reader is told, in order, printed: put in `rust/crates/neue-pages/tests/` and run with
//! `cargo test -p neue-pages --test spoken_walk -- --nocapture`. It holds nothing; `docs/usability/by-ear.md` is what was heard.
mod common;
use common::table::Table;
use common::window::Window;
use neue_kit::reader::{Does, Said, What};
use neue_pages::builder::Form;
use neue_pages::desk::{Ask, Input};
use neue_pages::prep::{Prep, Tab};
use neue_pages::shell::PageId;
fn line(s: &Said, depth: usize) -> String {
    let mut o = format!("{}{:?} {:?}", "  ".repeat(depth), s.what, s.name);
    if let Some(v) = &s.value { o += &format!(" value={v:?}"); }
    if let Some(m) = &s.more { o += &format!(" more={m:?}"); }
    if let Some(on) = s.on { o += if on { " ON" } else { " off" }; }
    if s.off { o += " DISABLED"; }
    if let Some((a, b)) = s.place { o += &format!(" {}/{}", a + 1, b); }
    if let Some(a) = &s.also { o += &format!(" also={a:?}"); }
    if let Some((a, b)) = s.scrolled { o += &format!(" scroll {a}/{b}"); }
    if matches!(s.does, Does::Nothing) && !matches!(s.what, What::Words | What::Heading | What::List | What::Dialog | What::Menu | What::Note) { o += " (does nothing)"; }
    o
}
fn dump(title: &str, s: &Said) {
    println!("\n=== {title}");
    fn go(s: &Said, d: usize) { println!("{}", line(s, d)); for i in &s.inside { go(i, d + 1); } }
    for i in &s.inside { go(i, 0); }
}
fn said(w: &Window) -> Said { w.hands.page.said() }
fn press(w: &mut Window, name: &str) -> bool {
    let page = said(w);
    let Some(x) = page.all().into_iter().find(|s| s.name.starts_with(name) && !matches!(s.does, Does::Nothing)).cloned() else { println!("!!! nothing to press called {name:?}"); return false };
    w.hands.clock += 1000;
    let o = w.hands.dispatch(Input::Asked(&x.does, if x.what == What::Field { Ask::Focus } else { Ask::Press }));
    println!(">>> press {:?} {:?} handled={}", x.what, x.name, o.handled);
    w.hands.lay_out(); w.settled(); true
}
#[test]
fn hand() {
    for (n, form, size, d) in [("desk", Form::Desk, (1920, 1080), 1.0), ("phone", Form::Phone { tall: true }, (1080, 2400), 2.625)] {
        let mut t = Table::bare(form, size, d);
        dump(&format!("{n}: duel, empty"), &said(&t.window));
        press(&mut t.window, "Test hand"); t.still(); t.pass(50);
        dump(&format!("{n}: a test hand"), &said(&t.window));
        let uid = t.hand(0)[0]; let name = t.name(uid); println!("--- the first card is {name:?}");
        press(&mut t.window, &name); t.still(); t.pass(50);
        dump(&format!("{n}: that card pressed"), &said(&t.window));
        press(&mut t.window, "Set"); t.still(); t.pass(50);
        dump(&format!("{n}: Set"), &said(&t.window));
        if n == "phone" { press(&mut t.window, "Table"); dump("phone: Table menu", &said(&t.window)); }
    }
}
#[test]
fn event() {
    for (n, form, size, d) in [("desk", Form::Desk, (1920, 1080), 1.0), ("phone", Form::Phone { tall: true }, (1080, 2400), 2.625)] {
        let mut w = Window::bare(form, size, d);
        w.go(PageId::Prep);
        dump(&format!("{n}: prep, empty"), &said(&w));
        press(&mut w, "New event");
        dump(&format!("{n}: a new event"), &said(&w));
    }
    let mut w = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Builder);
    common::demo::prep(&mut w.hands.app);
    for (tab, n) in [(Tab::Practice, "practice"), (Tab::Day, "day")] {
        w.hands.app.with(|p: &mut Prep, _| p.tab = tab);
        w.go(PageId::Prep); w.settled();
        dump(&format!("desk: {n}"), &said(&w));
        w.go(PageId::Builder);
    }
}
#[test]
fn decks() {
    let mut w = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Decks);
    dump("desk: decks", &said(&w));
    let mut w = Window::over(Form::Phone { tall: true }, (1080, 2400), 2.625, PageId::Decks);
    dump("phone: decks", &said(&w));
    let first = w.ids()[0].clone();
    w.hands.app.with(|webs: &mut neue_pages::webs::Webs, app| webs.side(app, &first, None)); w.settled();
    dump("phone: siding", &said(&w));
}

fn at(w: &Window) { let on=w.hands.shell.reads_on(&w.hands.app,&w.hands.page); println!("    [told on {:?}; field {:?}]", on.map(|n| said(w).all().iter().find(|s| matches!(&s.does, Does::Press(o)|Does::Hands(o) if *o==n)).map(|s| s.name.clone()).unwrap_or(n)), w.hands.shell.field(&w.hands.app)); }
fn notes(w: &Window) { for n in said(w).all() { if matches!(n.what, What::Note) { println!("    NOTE {:?} {:?} inside {:?}", n.name, n.more, n.inside.iter().map(|i| (i.what, i.name.clone())).collect::<Vec<_>>()); } } }
fn key(w: &mut Window, k: &str) { w.hands.clock += 500; let o = w.hands.dispatch(Input::Key(k, false, false, false)); w.hands.lay_out(); w.settled(); println!(">>> key {k} handled={}", o.handled); }
#[test]
fn places() {
    println!("\n##### places");
    let mut w = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Format);
    let first = w.ids()[0].clone();
    w.hands.app.with(|webs: &mut neue_pages::webs::Webs, app| webs.side(app, &first, None)); w.settled();
    at(&w); press(&mut w, "New opponent"); at(&w); dump("New opponent open", &said(&w));
    key(&mut w, "tab"); at(&w); w.hands.dispatch(Input::Typed("Kettle")); w.hands.lay_out(); w.settled(); at(&w);
    dump("Kettle typed", &said(&w));
    key(&mut w, "escape"); at(&w);
    press(&mut w, "Remove"); dump("Remove pressed", &said(&w)); at(&w); notes(&w);
    // practice
    let mut w = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Builder);
    common::demo::prep(&mut w.hands.app);
    w.hands.app.with(|p: &mut Prep, _| p.tab = Tab::Practice); w.go(PageId::Prep); w.settled();
    press(&mut w, "Marsh Choir"); at(&w); press(&mut w, "Won"); at(&w); notes(&w);
    w.hands.app.with(|p: &mut Prep, _| p.tab = Tab::Plan); w.settled();
    press(&mut w, "field,"); dump("the field's menu", &said(&w)); at(&w); key(&mut w, "escape"); at(&w);
    // the table by its keys and its command line
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    press(&mut t.window, "Test hand"); t.still(); t.pass(50); at(&t.window);
    for k in ["down", "right", "enter"] { key(&mut t.window, k); at(&t.window); println!("    focus of the table {:?}", t.duel().focus()); }
    dump("after arrows and Enter", &said(&t.window));
    key(&mut t.window, "escape"); press(&mut t.window, "Type a command"); at(&t.window); dump("the command line", &said(&t.window));
    t.window.hands.dispatch(Input::Typed("s h1")); t.window.hands.lay_out(); t.window.settled(); dump("s h1 typed", &said(&t.window));
    key(&mut t.window, "enter"); t.still(); t.pass(50); at(&t.window); notes(&t.window);
    let p = said(&t.window); let l: Vec<String> = p.all().iter().map(|s| line(s, 0)).collect();
    println!("--- tail after the command"); for x in l.iter().skip(8).take(24) { println!("{x}"); } println!("..."); for x in l.iter().rev().take(14).rev() { println!("{x}"); }
}
#[test]
fn after_set() {
    println!("\n##### after set");
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    press(&mut t.window, "Test hand"); t.still(); t.pass(50);
    for k in ["down", "enter"] { key(&mut t.window, k); }
    press(&mut t.window, "Set E"); t.still(); t.pass(50); notes(&t.window);
    let p = said(&t.window); for s in p.all().iter().skip(5).take(40) { println!("{}", line(s, 0)); }
    println!("--- the log"); let l: Vec<String> = p.all().iter().map(|s| line(s, 0)).collect(); for x in l.iter().rev().take(9).rev() { println!("{x}"); }
}
#[test]
fn hidden() {
    println!("\n##### hidden");
    for sit in [0, 1] {
        let mut t = Table::desk();
        if sit == 1 { t.click("duel:bar:seat"); t.still(); }
        t.pass(50);
        let me = t.duel().bottom; let them = 1 - me;
        let names = |t: &Table, s: i32| t.hand(s).into_iter().map(|u| t.name(u)).collect::<Vec<_>>();
        let (mine, theirs) = (names(&t, me), names(&t, them));
        let p = said(&t.window);
        let pics: Vec<String> = p.all().iter().filter(|s| matches!(s.what, What::Picture)).map(|s| s.name.clone()).collect();
        println!("me {me}: mine {mine:?}\n theirs {theirs:?}\n told {pics:?}");
        for s in p.all().iter().filter(|s| !matches!(s.what, What::Words)).take(60) { if s.name.contains("face") || s.name.contains("card") { println!("{}", line(s, 0)); } }
    }
}
#[test]
fn eyes() {
    println!("\n##### eyes");
    let mut t = Table::desk();
    println!("knowledge by default {:?}", t.window.hands.app.settings().duel.knowledge);
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into()); t.window.settled(); t.still();
    let names = |t: &Table, s: i32| t.hand(s).into_iter().map(|u| t.name(u)).collect::<Vec<_>>();
    println!("mine {:?} theirs {:?}", names(&t, 0), names(&t, 1));
    let p = said(&t.window);
    for s in p.all().iter().filter(|s| matches!(s.what, What::Picture)) { println!("{}", line(s, 0)); }
}
#[test]
fn plays() {
    for (n, form, size, d) in [("PHONE", Form::Phone { tall: true }, (1080, 2400), 2.625), ("DESK", Form::Desk, (1920, 1080), 1.0), ("LYING", Form::Phone { tall: false }, (2048, 1024), 2.625)] {
        println!("\n##### {n} plays");
        let mut t = Table::bare(form, size, d);
        press(&mut t.window, "Test hand"); t.still(); t.pass(50); at(&t.window); notes(&t.window);
        dump("the table", &said(&t.window));
        let first = said(&t.window).all().into_iter().find(|s| s.name.contains("in hand, 2")).map(|s| s.name.clone()).unwrap_or_default();
        press(&mut t.window, &first); t.still(); t.pass(50); at(&t.window); dump("the second card pressed", &said(&t.window));
        if n == "PHONE" { press(&mut t.window, "Read it"); t.still(); at(&t.window); dump("Read it", &said(&t.window)); press(&mut t.window, "Close"); t.still(); at(&t.window); press(&mut t.window, &first); t.still(); t.pass(50); }
        press(&mut t.window, "Set"); t.still(); t.pass(50); at(&t.window); notes(&t.window);
        for s in said(&t.window).all().iter().filter(|s| s.name.contains("Zone") || s.name.contains("in hand") || s.name.contains("sets")) { println!("{}", line(s, 0)); }
        press(&mut t.window, "Undo"); t.still(); t.pass(50); at(&t.window); press(&mut t.window, "Next turn"); t.still(); t.pass(50); at(&t.window); notes(&t.window);
        for s in said(&t.window).all().iter().filter(|s| s.name.contains("Turn") || s.name.contains("in hand") || s.name.contains("draws")) { println!("{}", line(s, 0)); }
    }
}

#[test]
fn drawer() {
    println!("\n##### drawer");
    let mut t = Table::bare(Form::Phone { tall: true }, (1080, 2400), 2.625);
    press(&mut t.window, "Test hand"); t.still(); t.pass(50);
    let second = said(&t.window).all().iter().filter(|s| s.name.contains(", in hand, 2")).map(|s| s.name.clone()).next().unwrap();
    press(&mut t.window, &second); t.still(); at(&t.window);
    press(&mut t.window, "Read it"); t.still(); t.pass(300); at(&t.window); dump("card drawer", &said(&t.window));
    for _ in 0..3 { key(&mut t.window, "tab"); at(&t.window); }
    press(&mut t.window, "Close"); t.still(); t.pass(300); at(&t.window);
    press(&mut t.window, "Log"); t.still(); t.pass(300); at(&t.window); dump("log drawer", &said(&t.window));
    key(&mut t.window, "escape"); t.still(); t.pass(300); at(&t.window); dump("after escape", &said(&t.window));
}

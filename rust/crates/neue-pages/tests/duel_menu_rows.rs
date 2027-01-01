//! What a row of the duel's menus does is drawn at once, and waits for no second press (B1813).

use neue_pages_common as common;

use common::table::Table;
use neue_pages::builder::Form;
use neue_pages::fingers::FingerPhase;

const FORMS: [(Form, (i32, i32), f32); 3] = [
    (Form::Desk, (1440, 900), 1.0),
    (Form::Phone { tall: true }, (1080, 2340), 3.0),
    (Form::Phone { tall: false }, (2340, 1080), 3.0),
];

/// All there is to read and to press.
fn seen(t: &Table) -> (Vec<String>, Vec<String>) {
    let presses = t.window.hands.page.presses().into_iter().map(|(press, at)| format!("{} {at:?}", press.name));
    (t.window.said(), presses.collect())
}

/// A press on what is called `name`, and nothing after it: no second one, no pointer that moves, no time.
fn press(t: &mut Table, name: &str) {
    let at = t.window.at(name);
    if t.window.hands.app.builder.form.touch() {
        t.window.hands.finger(0, FingerPhase::Down, at);
        t.window.hands.clock += 40;
        t.window.hands.finger(0, FingerPhase::Up, at);
    } else {
        t.window.click(name);
    }
}

/// A row of the menu that is open, brought into sight first, as a finger draws it there.
fn choose(t: &mut Table, row: &str) {
    let menu = t.window.hands.app.menu.as_ref().expect("a menu").name.clone();
    let scroll = format!("scroll:menu:{menu}");
    for down in 0..60_u8 {
        t.window.hands.app.scrolls.insert(scroll.clone(), 60.0 * f32::from(down));
        t.window.hands.lay_out();
        let page = &t.window.hands.page;
        let (at, shown) = (page.press_at(row).expect("the row"), page.whole(&scroll).expect("the menu"));
        let (wide, high) = t.window.hands.size;
        let window = [0.0, 0.0, wide as f32, high as f32];
        // Out of sight it has no height; cut by the edge it has less than a finger's.
        let high_enough = at[3] - at[1] >= 20.0 * t.window.hands.kit.density;
        if high_enough && [shown, window].iter().all(|r| at[1] >= r[1] && at[3] <= r[3]) {
            press(t, row);
            assert!(t.window.hands.app.menu.as_ref().is_none_or(|now| now.name != menu), "{row} was not pressed");
            return;
        }
    }
    panic!("{row} is nowhere to be pressed");
}

fn rows(t: &Table) -> Vec<String> {
    let menu = t.window.hands.app.menu.as_ref().expect("a menu");
    let rows = menu.rows.iter().filter(|row| row.does.is_some() && !row.entry.disabled);
    rows.map(|row| format!("menu:{}:{}", menu.name, row.key)).collect()
}

#[test]
fn conceded_from_the_menu_the_next_game_is_offered_at_once() {
    for (form, size, density) in FORMS {
        let mut t = Table::bare(form, size, density).begun();
        t.still();
        press(&mut t, "duel:bar:table");
        choose(&mut t, "menu:dueltable:concede");
        assert!(t.window.has("duel:match:next"), "{form:?}: {:?}", t.window.said());
    }
}

#[test]
fn what_a_row_of_the_menus_does_is_drawn_at_once() {
    for (form, size, density) in FORMS {
        for menu in ["duel:bar:table", "duel:phase:now"] {
            let fresh = || {
                let mut t = Table::bare(form, size, density).begun();
                t.still();
                t
            };
            let mut t = fresh();
            if !t.window.has(menu) {
                continue;
            }
            press(&mut t, menu);
            let all = rows(&t);
            assert!(all.len() > 3, "{form:?} {menu}: {all:?}");
            for row in all {
                let mut t = fresh();
                press(&mut t, menu);
                choose(&mut t, &row);
                let first = seen(&t);
                t.window.hands.lay_out();
                assert_eq!(first, seen(&t), "{form:?}: {row}");
            }
        }
    }
}

/// Where nobody set an Ai up there is none to say anything to, and what is typed is said at the table.
#[test]
fn no_ai_is_offered_at_a_table_where_none_is_set_up() {
    let mut t = Table::desk();
    let asks =
        |t: &Table| [t.window.says("Your move"), t.window.says("Catch up"), t.window.mentions("Say something to Ai")];
    assert_eq!(asks(&t), [false; 3], "{:?}", t.window.said());
    assert!(t.window.mentions("Say something") && !t.window.says("Thinking"));
    t.window.hands.app.update_settings(|s| s.ai.connections = vec![common::effects::connection()]);
    t.still();
    assert_eq!(asks(&t), [true; 3], "{:?}", t.window.said());
    assert!(t.window.says("Thinking"));
}

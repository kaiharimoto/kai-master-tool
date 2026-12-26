//! A field that is typed in is brought over a soft keyboard, in every box that scrolls round it, and left alone after that.

use std::borrow::Cow;

use neue_pages_common as common;

use common::hands::Hands;
use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::shell::{App, Page, PageId, Room, Shell};

const OUTER: &str = "scroll:outer";
const INNER: &str = "scroll:inner";
const FIELD: &str = "field";

/// A page that scrolls, with a list in it that scrolls too, and a field far down in the list.
struct Nested;

fn space(kit: &Kit, tall: f32) -> Node {
    Node::space().outside(vec![Modifier::FillMaxWidth, Modifier::Height(kit.px(tall))])
}

fn scrolls(kit: &Kit, app: &App, name: &str, tall: f32, rows: Vec<Node>) -> Node {
    Node::column(0, Bias::START, rows).outside(vec![
        Modifier::Named(name.into()),
        Modifier::FillMaxWidth,
        Modifier::HeightIn(0, kit.px(tall)),
        Modifier::VerticalScrolled(0, app.scrolled(name)),
    ])
}

impl Page for Nested {
    fn id(&self) -> PageId {
        PageId::Decks
    }

    fn body(&self, kit: &Kit, app: &App, _: Room) -> Node {
        let field = space(kit, 48.0).outside(vec![Modifier::Named(FIELD.into()), Modifier::Press(Press::field(FIELD))]);
        let inner = scrolls(kit, app, INNER, 300.0, vec![space(kit, 600.0), field, space(kit, 600.0)]);
        scrolls(kit, app, OUTER, 500.0, vec![space(kit, 400.0), inner, space(kit, 2_000.0)])
    }

    fn typing_over<'a>(&'a self, _app: &'a App) -> Option<Cow<'a, str>> {
        Some(FIELD.into())
    }
}

#[test]
fn a_page_is_read_away_from_the_field_typed_in_whatever_its_boxes_show() {
    let mut hands = Hands::new(Form::Phone { tall: true }, 1080, 2400, 2.625);
    hands.shell = Shell::new().with_page(Box::new(Nested));
    hands.app.go(PageId::Decks, None);
    let settle = |hands: &mut Hands| {
        for _ in 0..4 {
            hands.dispatch(Input::Tick);
            hands.lay_out();
        }
    };
    settle(&mut hands);
    let field = |hands: &Hands| hands.page.targets(FIELD)[0].1;
    let seen = field(&hands);
    assert!(seen[3] - seen[1] > 120.0, "brought whole into sight in both: {seen:?}");
    // The page drawn on by whoever reads it: the list is cut by its edge, then shows no field, and then is out of sight.
    for by in [900, 600, 900] {
        let at = hands.app.scrolled(OUTER) + by;
        hands.app.scrolls.insert(OUTER.into(), at as f32);
        settle(&mut hands);
        assert_eq!(hands.app.scrolled(OUTER), at, "the page came back to the field");
    }
    // Nor does a keyboard that shows a row more, or one less (B1343); put away and back, it does.
    hands.app.ime = 600;
    settle(&mut hands);
    let brought = hands.app.scrolled(OUTER);
    hands.app.scrolls.insert(OUTER.into(), (brought + 900) as f32);
    settle(&mut hands);
    for tall in [720, 560] {
        hands.app.ime = tall;
        settle(&mut hands);
        assert_eq!(hands.app.scrolled(OUTER), brought + 900, "a keyboard {tall} high drew the page back");
    }
    hands.app.ime = 0;
    settle(&mut hands);
    hands.app.ime = 600;
    settle(&mut hands);
    assert_eq!(hands.app.scrolled(OUTER), brought);
}

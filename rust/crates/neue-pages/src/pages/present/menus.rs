//! The editor's menus: over something on the slide, over the slide, over the camera, over a slide in the list, and those the bar
//! opens. A key and a row that say the same do it by the same function of [`actions`].

use neue_core::input::desk_shortcuts::{self, DeskAction};
use neue_core::kotlin;
use neue_core::present::edit::present_edits;
use neue_core::present::modules;
use neue_core::present::present_model::{Element, Presentation, Slide, shape_name};
use neue_core::present::stage::slide_camera;
use neue_core::present::{slide_layouts, themes};

use super::{Start, cards, export, module};
use crate::menus::Ask;
use crate::present::actions::{self, Said};
use crate::present::holder::{Presentations, Tab};
use crate::present::takes::Takes;
use crate::shell::{App, Menu, Row};

/// A chord as this computer writes it.
pub(super) fn key_of(action: DeskAction) -> Option<String> {
    desk_shortcuts::chord_for(action).map(|chord| desk_shortcuts::kbd(&chord, cfg!(target_os = "macos")))
}

/// `change` made to what is open, and what it has to say said.
pub(super) fn with(app: &mut App, change: impl FnOnce(&mut Presentations) -> Said) {
    if let Some(words) = app.with(|present: &mut Presentations, _| change(present)) {
        app.note(words);
    }
}

/// What is selected copied, here and on the system's clipboard.
pub(super) fn copy(app: &mut App) -> bool {
    let copied = app.with(|present: &mut Presentations, _| actions::copy(present));
    let Some((text, said)) = copied else { return false };
    app.asked.push(Ask::Copy { text, said });
    true
}

/// The same, and then what is selected deleted. With nothing selected the slide is only copied: it is never taken for want of a
/// selection.
pub(super) fn cut(app: &mut App) {
    if copy(app) {
        with(app, |present| if present.selection.is_empty() { None } else { actions::delete(present) });
    }
}

/// What was copied put on the slide; a picture on the system's clipboard when nothing was.
pub(super) fn paste(app: &mut App) {
    if !app.with(|present: &mut Presentations, _| actions::paste(present)) {
        app.asked.push(Ask::PastePicture);
    }
}

/// A row that changes what is open.
fn row(key: &str, words: &str, change: impl Fn(&mut Presentations) -> Said + 'static) -> Row {
    Row::new(key, words, move |app: &mut App| with(app, &change))
}

/// The same, with nothing to say of it.
fn does(key: &str, words: &str, change: impl Fn(&mut Presentations) + 'static) -> Row {
    row(key, words, move |present| {
        change(present);
        None
    })
}

fn keyed(row: Row, action: DeskAction) -> Row {
    match key_of(action) {
        Some(keys) => row.hint(keys),
        None => row,
    }
}

fn paste_row(present: &Presentations) -> Row {
    keyed(Row::new("paste", "Paste", paste), DeskAction::PresentPaste)
        .unless(present.clipboard.is_empty(), "Nothing copied")
}

/// `elementMenu(h)`: over what is selected.
pub(super) fn element(present: &Presentations, at: (f32, f32)) -> Menu {
    let selected = actions::selected(present);
    let locked = selected.iter().any(|e| e.locked);
    let grouped = selected.iter().any(|e| e.group.is_some());
    let mut rows = Vec::new();
    if let [one] = selected[..]
        && [Element::TEXT, Element::SHAPE].contains(&one.kind.as_str())
    {
        let id = one.id.clone();
        rows.push(does("words", "Edit words", move |present| present.writing = Some(id.clone())));
    }
    let after = key_of(DeskAction::PresentDuplicate).unwrap_or_default();
    let order = |key: &str, words: &str, how: &'static str| does(key, words, move |p| actions::reorder(p, how));
    rows.extend([
        keyed(Row::new("cut", "Cut", cut), DeskAction::PresentCut),
        keyed(Row::new("copy", "Copy", |app| _ = copy(app)), DeskAction::PresentCopy),
        paste_row(present),
        does("duplicate", "Duplicate", actions::duplicate).hint(format!("{after}; then drag the copy")),
        order("front", "Bring to front", present_edits::FRONT).apart(true),
        order("forward", "Bring forward", present_edits::FORWARD),
        order("backward", "Send backward", present_edits::BACKWARD),
        order("back", "Send to back", present_edits::BACK),
        does("group", "Group", |p| actions::group(p, true))
            .apart(true)
            .unless(present.selection.len() < 2, "Select two or more"),
        does("ungroup", "Ungroup", |p| actions::group(p, false)).unless(!grouped, "Not grouped"),
        does("lock", if locked { "Unlock" } else { "Lock in place" }, move |p| actions::lock(p, !locked)),
        does("builds", "Builds\u{2026}", |p| p.tab = Tab::Animate).hint("Animate"),
        row("delete", "Delete", actions::delete).apart(true),
    ]);
    Menu::new("slidething", at, rows)
}

/// `canvasMenu(h)`: over the slide.
pub(super) fn canvas(present: &Presentations, at: (f32, f32)) -> Menu {
    let rows = vec![
        paste_row(present),
        keyed(does("all", "Select everything", actions::select_all), DeskAction::PresentSelectAll),
        does("ground", "Background\u{2026}", |p| p.tab = Tab::Slide).apart(true),
        does("theme", "Theme\u{2026}", |p| p.tab = Tab::Theme),
        row("slide", "New slide", |p| actions::add_slide(p, slide_layouts::TITLE_BODY)),
        does("fit", "Fit the slide in the window", |p| p.zoom_by(None)).unless(present.zoom.is_fitted(), "It fits"),
    ];
    Menu::new("slide", at, rows)
}

/// `cameraMenu(h)`: over the camera.
pub(super) fn camera(at: (f32, f32)) -> Menu {
    let place = |present: &mut Presentations, label: &str, place: &'static str| {
        actions::on_slide(present, label, None, |slide| actions::camera_at(slide, place));
    };
    let rows = vec![
        does("always", "Where it always is", move |p| place(p, "Camera", Slide::CAMERA_DEFAULT))
            .hint("the Theme tab's place"),
        does("big", "Big on this slide", |p| {
            actions::on_slide(p, "Big camera", None, |slide| slide_camera::moved(slide, &slide_camera::big()));
        }),
        does("hide", "Hide it on this slide", move |p| {
            place(p, "Hide the camera here", Slide::CAMERA_HIDDEN);
            p.camera_picked = false;
        })
        .apart(true),
    ];
    Menu::new("camera", at, rows)
}

/// `slideMenu(h, p, s)`: over a slide in the list, or over those picked when it is one of them.
pub(super) fn slide(present: &Presentations, id: &str, at: (f32, f32)) -> Option<Menu> {
    let p = present.open()?;
    let slide = p.slide(id)?;
    let picked = present.picked_slides();
    let ids = if picked.len() > 1 && picked.iter().any(|it| it == id) { picked } else { vec![id.to_string()] };
    let n = ids.len();
    let words = |what: &str, one: &str| if n > 1 { format!("{what} {n} slides") } else { one.to_string() };
    let of = |change: fn(&mut Presentations, &str) -> Said| {
        let id = id.to_string();
        move |present: &mut Presentations| change(present, &id)
    };
    let mut rows = vec![row(
        "new",
        "New slide after",
        of(|p, id| {
            p.turn_to(Some(id));
            actions::add_slide(p, slide_layouts::TITLE_BODY)
        }),
    )];
    let all = ids.clone();
    rows.push(does("duplicate", &words("Duplicate", "Duplicate"), move |p| actions::duplicate_slides(p, &all)));
    let one = (n == 1).then(|| id.to_string());
    let turned = one.clone();
    let taken = Row::new("copy", words("Copy", "Copy"), move |app: &mut App| {
        with(app, |p| {
            if turned.is_some() {
                p.turn_to(turned.as_deref());
            }
            p.selection.clear();
            None
        });
        copy(app);
    });
    rows.push(keyed(taken, DeskAction::PresentCopy));
    let hide = !slide.hidden;
    let all = ids;
    rows.push(does("hide", if hide { "Skip when presenting" } else { "Show in the presentation" }, move |present| {
        present.edit(if hide { "Hide slide" } else { "Show slide" }, None, |mut p, _| {
            p.slides.iter_mut().filter(|s| all.contains(&s.id)).for_each(|s| s.hidden = hide);
            p
        });
    }));
    if slide.section.is_some() {
        rows.push(row(
            "section",
            "Rename the section",
            of(|p, id| {
                p.naming_section = Some(id.to_string());
                None
            }),
        ));
        rows.push(row(
            "ends",
            "End the section here",
            of(|p, id| {
                named(p, id, None);
                None
            }),
        ));
    } else {
        rows.push(
            row(
                "section",
                "Start a section here",
                of(|p, id| {
                    named(p, id, Some("New section"));
                    p.naming_section = Some(id.to_string());
                    None
                }),
            )
            .hint("and name it"),
        );
    }
    let from = p.index_of(id).unwrap_or(0);
    let start = Start { at: from, ..Start::default() };
    rows.push(Row::new("present", "Present from here", move |app| super::present(app, start)).apart(true));
    let delete = move |p: &mut Presentations| {
        if one.is_some() {
            p.turn_to(one.as_deref());
            p.picked.clear();
        }
        actions::delete_slides(p)
    };
    let last = n >= p.slides.len();
    let delete = row("delete", &words("Delete", "Delete slide"), delete).apart(true);
    rows.push(delete.unless(last, "A presentation keeps one slide"));
    Some(Menu::new("listed", at, rows))
}

/// The section a slide begins, called `name`; none ends it.
fn named(present: &mut Presentations, id: &str, name: Option<&str>) {
    present.edit("Section", None, |p, _| {
        present_edits::update_slide(p, id, |s| Slide { section: name.map(str::to_string), ..s })
    });
}

// ---- the bar's -------------------------------------------------------------------------------------------------------

/// New slide.
pub(super) fn layouts(at: (f32, f32)) -> Menu {
    let profile = Row::new("profile", "Profile slide", super::profile_slide).hint("Deck or guide");
    let each = slide_layouts::ALL.into_iter().enumerate().map(|(i, layout)| {
        row(layout, slide_layouts::name(layout), move |p| actions::add_slide(p, layout)).apart(i == 0)
    });
    Menu::new("layouts", at, std::iter::once(profile).chain(each).collect())
}

/// Shape.
pub(super) fn shapes(at: (f32, f32)) -> Menu {
    let each = Element::SHAPES.map(|kind| does(kind, shape_name(kind), move |p| actions::insert_shape(p, kind)));
    Menu::new("shapes", at, each.into())
}

/// Insert.
pub(super) fn insert(p: &Presentation, at: (f32, f32)) -> Menu {
    let none = "This presentation has no deck";
    let figure =
        |key: &str, words: &str, kind: &'static str| does(key, words, move |p| actions::insert_figure(p, kind));
    let camera = if p.webcam.enabled { "move it on this slide" } else { "turns the webcam on" };
    let rows = vec![
        Row::new("row", "Cards in a row", |app| cards::open(app, &cards::For::Row)),
        does("deck", "The deck", actions::insert_deck).hint("a picture of it").unless(p.deck.is_none(), none),
        // The camera is one zone: this moves it on this slide, and never draws a second frame.
        row("camera", "Camera", actions::pick_camera).hint(camera),
        figure("number", "Big number", Element::STAT).apart(true),
        figure("table", "Table", Element::TABLE),
        figure("chart", "Chart", Element::CHART),
        does("code", "Deck code (QR)", actions::insert_code).hint("for viewers to scan").unless(p.deck.is_none(), none),
    ];
    Menu::new("insert", at, rows)
}

/// Module.
pub(super) fn modules(at: (f32, f32)) -> Menu {
    let each = modules::ALL.map(|kind| Row::new(kind, modules::name(kind), move |app| module::open(app, kind)));
    Menu::new("modules", at, each.into())
}

/// `styleMenu(h, p)`: the looks, and what a restyle left to undo.
pub(super) fn styles(app: &App, present: &Presentations, p: &Presentation, at: (f32, f32)) -> Menu {
    let mut rows: Vec<Row> = themes::all()
        .iter()
        .map(|theme| {
            let row = does(&theme.id, &theme.name, |present| present.apply_theme(&theme.id));
            if theme.id == p.theme {
                row.hint("In use")
            } else if theme.id == themes::NEUE {
                row.hint("Default")
            } else {
                row
            }
        })
        .collect();
    let before = present.restyle_before.as_ref().is_some_and(|before| before.id == p.id);
    if before {
        let undo = does("undo", "Undo restyle", Presentations::undo_restyle);
        rows.push(undo.hint("the look only; your work since stays").apart(true));
    }
    let ai = &app.settings().ai;
    if ai.enabled {
        let words = format!("Restyle with {}\u{2026}", ai.name);
        let what = format!("Restyling with {}", ai.name);
        let row = Row::new("restyle", words, move |app: &mut App| app.missing(&what));
        rows.push(row.hint("describe a look").apart(!before));
    }
    rows.push(does("colours", "Colours, faces and the camera\u{2026}", |p| p.tab = Tab::Theme).apart(true));
    Menu::new("styles", at, rows)
}

/// Export.
pub(super) fn export(present: &Presentations, p: &Presentation, at: (f32, f32)) -> Menu {
    use export::What;
    let shown = p.slides.iter().filter(|slide| !slide.hidden).count();
    let unsaved = p.deck.as_ref().is_none_or(|deck| deck.deck_id.is_none());
    let here = present.slide_index();
    let as_ = |key: &str, words: &str, hint: &str, what: What| {
        Row::new(key, words, move |app| export::ask(app, what)).hint(hint)
    };
    let rows = vec![
        as_("travel", "Travel copy", "Editable with pictures and notes", What::Travel),
        as_("offline", "Offline slideshow", "Browser \u{b7} with reveals", What::Offline),
        as_("pdf", "PDF of every slide", &format!("{shown} pages"), What::Pdf),
        as_("picture", "This slide as a picture", "1920 \u{d7} 1080", What::Picture(here)),
        as_("pictures", "Every slide as pictures", "a zip", What::Pictures),
        as_("notes", "Speaker notes", "Private \u{b7} text file", What::Notes),
        as_("outline", "Starting outline", "Editable JSON", What::Outline(false))
            .apart(true)
            .unless(unsaved, "This needs a saved deck"),
        as_("brief", "Assistant brief", "Includes guide text and list", What::Outline(true))
            .unless(unsaved, "This needs a saved deck"),
        as_("thumbnail", "YouTube thumbnail of this slide", "1280 \u{d7} 720", What::Thumbnail(here)).apart(true),
    ];
    Menu::new("export", at, rows)
}

/// Ways to present.
pub(super) fn ways(app: &App, present: &Presentations, at: (f32, f32)) -> Menu {
    let here = present.slide_index();
    let from = |key: &str, words: &str, start: Start| Row::new(key, words, move |app| super::present(app, start));
    let start = Start::default();
    let mut rows = vec![
        keyed(from("start", "From the start", start), DeskAction::PresentStart),
        keyed(from("here", "From this slide", Start { at: here, ..start }), DeskAction::PresentFromHere),
        from("rehearse", "Rehearse timings", Start { rehearse: true, ..start })
            .hint("Keeps each slide's time")
            .apart(true),
    ];
    rows.extend(super::show::ways(app, present));
    let able = app.held::<Takes>().is_some_and(Takes::can);
    let not_yet = |key: &str, words: &str, what: &'static str| Row::new(key, words, |app: &mut App| app.missing(what));
    rows.extend([
        keyed(Row::new("record", "Record a take", super::recording::record), DeskAction::PresentRecord)
            .unless(!able, "Recording is not on this device")
            .apart(true),
        keyed(not_yet("takes", "Takes\u{2026}", "The takes recorded"), DeskAction::PresentTakes),
        not_yet("devices", "Camera and microphone\u{2026}", "Recording a take"),
    ]);
    Menu::new("ways", at, rows)
}

/// The words of a presentation's name, or what stands in for them.
pub(super) fn named_or(name: &str) -> &str {
    if kotlin::is_blank(name) { "Untitled presentation" } else { name }
}

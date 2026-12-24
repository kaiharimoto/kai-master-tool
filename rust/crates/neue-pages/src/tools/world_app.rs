//! `world_app` (`ai/AiWorldApps.kt`): the apps Ai makes in its World. A new one's code is typed out for whoever watches, tried, and
//! only then kept; then its window comes up as any of Ai's does, never past the person, and what it shows is told in words.
//!
//! Deleting one is judged as Deleting before it reaches here. An app's state holds what the person typed: it is told as words
//! from outside.

use std::task::Poll;

use neue_core::ai::tool_spec;
use neue_core::json::{Element, Object};
use neue_core::kotlin;
use neue_core::world::apps::app_codec;
use neue_core::world::apps::app_limits::{INIT_MS, VIEW_MS};
use neue_core::world::apps::app_manifest::AppManifest;
use neue_core::world::apps::ui_node::PRESS;
use neue_core::world::desk::app_ref::{AppRef, is_slug};
use neue_core::world::desk::avatar_pilot::AiDoes;
use neue_core::world::desk::geometry::DeskSize;
use neue_core::world::world::AI;

use super::world::{NO_WORLD, SHUT, changed, coming};
use super::{Answer, Reply};
use crate::shell::{App, PageId};
use crate::world::{Worlds, on_worlds};

/// What is still to come of a call: asked each time the window is woken, until it answers.
type Step = Box<dyn FnMut(&mut App) -> Poll<Next>>;

/// What a step came to.
enum Next {
    Says(Answer),
    Then(Step),
}

fn says(answer: Answer) -> Poll<Next> {
    Poll::Ready(Next::Says(answer))
}

fn waits(mut step: Step) -> Reply {
    Reply::Waits(Box::new(move |app| {
        loop {
            match step(app) {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(Next::Says(answer)) => return Poll::Ready(answer.into()),
                Poll::Ready(Next::Then(next)) => step = next,
            }
        }
    }))
}

fn title(w: &Worlds, slug: &str) -> Option<String> {
    manifest(w, slug).map(|m| m.title())
}

fn manifest(w: &Worlds, slug: &str) -> Option<AppManifest> {
    w.desk.apps.iter().find(|m| m.slug == slug).cloned()
}

fn none(slug: &str) -> String {
    format!("There is no app \u{201c}{slug}\u{201d}.")
}

fn none_listed(slug: &str) -> String {
    format!("{} world_state lists the apps.", none(slug))
}

pub(super) fn answer(app: &mut App, i: &Object) -> Reply {
    begun(app, i).unwrap_or_else(|why| Answer::fail(why).into())
}

fn begun(app: &mut App, i: &Object) -> Result<Reply, String> {
    let string = |key: &str| tool_spec::string(i, key);
    if on_worlds(app, |w, _| w.open.is_none()) {
        return Err(NO_WORLD.into());
    }
    let action = string("action").ok_or("world_app needs an action.")?;
    let slug = string("slug").map(|s| kotlin::lowercase(kotlin::trim(s))).ok_or("world_app needs the app's slug.")?;
    if !is_slug(&slug) {
        return Err(format!("An app's slug is a-z, 0-9 and -, at most 32: \u{201c}{slug}\u{201d}."));
    }
    match action {
        "make" => make(app, &slug, i),
        "change" => change(app, &slug, i),
        "back" => {
            let to = tool_spec::int(i, "to").ok_or("back needs to: the version to go back to.")?;
            let m = on_worlds(app, |w, app| w.app_back(app, &slug, to, AI))?;
            let said = format!("Back to v{to}'s code, now v{}; the state kept.\n", m.version);
            let done = format!("Put {} back to v{to}", m.title());
            Ok(waits(screen(slug, move |shown| Answer::ok(format!("{said}{shown}"), done.clone()))))
        }
        "open" => {
            let m = on_worlds(app, |w, _| manifest(w, &slug)).ok_or_else(|| none_listed(&slug))?;
            let title = m.title();
            arrive(app, &slug, &AiDoes::OpenApp(slug.clone(), title.clone()));
            let said = format!("Opened {title} (v{}).\n", m.version);
            Ok(waits(arrived(screen(slug, move |shown| {
                Answer::ok(format!("{said}{shown}"), format!("Opened {title}"))
            }))))
        }
        "close" => {
            on_worlds(app, |w, _| {
                let key = AppRef::Made(slug.clone()).key();
                if w.desk.desk.is_open(&key) {
                    w.desk.close(&key);
                }
                w.close_app(&slug);
            });
            Ok(Answer::ok(format!("Closed {slug}."), format!("Closed {slug}")).into())
        }
        "press" => press(app, &slug, i),
        "state" => {
            let state = on_worlds(app, |w, _| w.app_state_for_ai(&slug)).ok_or_else(|| none(&slug))?;
            Ok(Answer::ok(state, format!("Read {slug}'s state")).into())
        }
        "delete" => {
            let title = on_worlds(app, |w, _| title(w, &slug)).ok_or_else(|| none(&slug))?;
            let said = on_worlds(app, |w, app| w.delete_app(app, &slug, AI))?;
            Ok(Answer::ok(said, format!("Deleted {title}")).into())
        }
        _ => Err("world_app's actions are make, change, back, open, close, press, state and delete.".into()),
    }
}

/// Ai on its way to the app's window.
fn arrive(app: &mut App, slug: &str, does: &AiDoes) {
    on_worlds(app, |w, app| w.arrive_at(app, &AppRef::Made(slug.to_string()), does));
}

/// `then`, once the window Ai goes to stands there.
fn arrived(then: Step) -> Step {
    let mut then = Some(then);
    Box::new(move |app| {
        if coming(app) {
            return Poll::Pending;
        }
        then.take().map_or(Poll::Pending, |then| Poll::Ready(Next::Then(then)))
    })
}

/// `screenNow(slug)`: what the app shows once it has answered whatever it is at, put in words by `says`.
fn screen(slug: String, said: impl Fn(&str) -> Answer + 'static) -> Step {
    let mut until = None;
    Box::new(move |app| {
        on_worlds(app, |w, app| {
            let until = *until.get_or_insert_with(|| w.now() + INIT_MS + VIEW_MS + 3_000);
            let shown = w.app_screen_now(app, &slug);
            let settled = w.apps.live(&slug).is_none_or(|host| host.missing || host.idle());
            match shown {
                Some(shown) if settled || w.now() >= until => says(said(&shown)),
                None if w.now() >= until => says(said("Its screen:\n(not drawn yet)")),
                _ => Poll::Pending,
            }
        })
    })
}

fn press(app: &mut App, slug: &str, i: &Object) -> Result<Reply, String> {
    let id = tool_spec::string(i, "id").ok_or("press needs the widget's id: open the app to see them.")?.to_string();
    let kind = tool_spec::string(i, "type").unwrap_or(PRESS).to_string();
    let value = i.get("value").cloned().unwrap_or(if kind == PRESS { Element::literal("true") } else { Element::Null });
    let title = on_worlds(app, |w, _| title(w, slug)).ok_or_else(|| none(slug))?;
    arrive(app, slug, &AiDoes::Press(slug.to_string(), title, id.clone()));
    let slug = slug.to_string();
    let mut sent = false;
    Ok(waits(arrived(Box::new(move |app| {
        on_worlds(app, |w, app| {
            if !sent {
                // One of its presses at a time: another agent's is answered first.
                if w.apps.is_pressing() {
                    return Poll::Pending;
                }
                w.apps.pressed = None;
                if let Err(why) = w.press_app(app, &slug, &id, &kind, value.clone()) {
                    return says(Answer::fail(why));
                }
                sent = true;
            }
            match w.apps.pressed.take() {
                Some(Ok(said)) => says(Answer::ok(said, format!("Pressed {id} in {slug}"))),
                Some(Err(why)) => says(Answer::fail(why)),
                None if w.apps.is_pressing() => Poll::Pending,
                None => says(Answer::fail(SHUT)),
            }
        })
    }))))
}

/// The app's code typed out, then tried by `begins`, and what was kept of it handed to `then`.
fn tried(
    app: &mut App,
    slug: &str,
    code: &str,
    begins: impl Fn(&mut Worlds, &mut App) -> Result<(), String> + 'static,
    then: impl Fn(&mut App, AppManifest) -> Next + 'static,
) -> Reply {
    on_worlds(app, |w, app| w.type_in_app(app, slug, code));
    let (mut typed, mut trying) = (false, false);
    waits(arrived(Box::new(move |app| {
        let made = on_worlds(app, |w, app| {
            if !typed {
                // Typed out for whoever watches; with the World not on show, it is there at once.
                if app.page() != PageId::World {
                    w.skip(app);
                }
                if w.typed.take().is_none() && w.is_typing() {
                    return Poll::Pending;
                }
                typed = true;
            }
            if !trying {
                if w.apps.is_trying() {
                    return Poll::Pending;
                }
                w.apps.made = None;
                if let Err(why) = begins(w, app) {
                    return Poll::Ready(Err(why));
                }
                trying = true;
            }
            match w.apps.made.take() {
                Some(made) => Poll::Ready(made),
                None if w.apps.is_trying() => Poll::Pending,
                None => Poll::Ready(Err(SHUT.to_string())),
            }
        });
        made.map(|made| match made {
            Ok(made) => then(app, made),
            Err(why) => Next::Says(Answer::fail(why)),
        })
    })))
}

fn size(i: &Object, was: &DeskSize) -> DeskSize {
    let side = |key: &str, was: f64| tool_spec::int(i, key).map_or(was.trunc(), f64::from);
    DeskSize { w: side("w", was.w), h: side("h", was.h) }
}

fn make(app: &mut App, slug: &str, i: &Object) -> Result<Reply, String> {
    let string = |key: &str| tool_spec::string(i, key).map(str::to_string);
    if on_worlds(app, |w, _| manifest(w, slug)).is_some() {
        return Err(format!("There is an app \u{201c}{slug}\u{201d} already: change it, or choose another slug."));
    }
    let code = string("code").ok_or("make needs code: main.js with init, view and on.")?;
    let asked = size(i, &DeskSize { w: 480.0, h: 360.0 });
    let m = AppManifest {
        name: string("name").unwrap_or_else(|| slug.to_string()),
        kind: string("kind").unwrap_or_else(|| "viewer".to_string()),
        glyph: string("glyph"),
        monogram: string("monogram"),
        description: string("description").unwrap_or_default(),
        size: DeskSize { w: asked.w.clamp(320.0, 1200.0), h: asked.h.clamp(240.0, 900.0) },
        ..AppManifest::new(slug)
    };
    let opens = tool_spec::bool(i, "open") != Some(false);
    let (own, typed) = (slug.to_string(), code.clone());
    let begins = move |w: &mut Worlds, app: &mut App| w.make_app(app, &m, &code);
    Ok(tried(app, slug, &typed, begins, move |app, made| {
        let (slug, title) = (own.clone(), made.title());
        let says = {
            let (slug, title) = (slug.clone(), title.clone());
            move |shown: &str| {
                let said = format!(
                    "Made {title} (v1) at world://apps/{slug}, its code at {}.\n{shown}\nTest it with world_app press; tell the \
                     person what it is for in a line.",
                    app_codec::code_path(&slug)
                );
                Answer::ok(said, format!("Made {title}"))
            }
        };
        if !opens {
            return Next::Says(says("(not opened: world_app open shows it)"));
        }
        arrive(app, &slug, &AiDoes::MakeApp(slug.clone(), title));
        Next::Then(arrived(screen(slug, says)))
    }))
}

fn change(app: &mut App, slug: &str, i: &Object) -> Result<Reply, String> {
    let string = |key: &str| tool_spec::string(i, key).map(str::to_string);
    let old = on_worlds(app, |w, _| manifest(w, slug)).ok_or_else(|| none_listed(slug))?;
    let code = if let Some(code) = string("code") {
        code
    } else {
        let edits = tool_spec::objects(i, "edits");
        if edits.is_empty() {
            return Err("change needs code (main.js whole) or edits.".into());
        }
        let had = on_worlds(app, |w, _| w.read(&app_codec::code_path(slug)));
        changed(had.ok_or_else(|| format!("{slug} has no code to edit."))?, &edits, &format!("{slug}'s code"), "")?
    };
    let next = AppManifest {
        name: string("name").unwrap_or_else(|| old.name.clone()),
        kind: string("kind").unwrap_or_else(|| old.kind.clone()),
        glyph: string("glyph").or_else(|| old.glyph.clone()),
        monogram: string("monogram").or_else(|| old.monogram.clone()),
        description: string("description").unwrap_or_else(|| old.description.clone()),
        size: size(i, &old.size),
        ..old
    };
    let (own, typed) = (slug.to_string(), code.clone());
    let begins = move |w: &mut Worlds, app: &mut App| w.change_app(app, &own, &code, Some(next.clone()));
    let own = slug.to_string();
    Ok(tried(app, slug, &typed, begins, move |app, next| {
        let (title, version) = (next.title(), next.version);
        let says = move |shown: &str| {
            let said = format!("Changed {title} to v{version}; the state kept.{shown}");
            Answer::ok(said, format!("Changed {title} to v{version}"))
        };
        if on_worlds(app, |w, _| w.apps.live(&own).is_none()) {
            return Next::Says(says(""));
        }
        Next::Then(screen(own.clone(), move |shown| says(&format!("\n{shown}"))))
    }))
}

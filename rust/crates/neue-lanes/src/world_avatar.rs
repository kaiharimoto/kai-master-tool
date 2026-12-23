//! R7.6a's lanes for Ai's avatar on the World's desktop, in the shapes `ParityWorldAvatar.kt` wrote Kotlin's answers:
//! `world-avatar`, `world-path`, `world-status` and `world-icons`.

use neue_core::json::{self, Element};
use neue_core::kotlin::{double_to_string as dec, float_to_string as flo, to_float_or_null};
use neue_core::motion::{desk_lean, family_ease};
use neue_core::world::apps::app_manifest::AppKind;
use neue_core::world::desk::app_ref::{AppRef, BuiltInApp};
use neue_core::world::desk::avatar_path::{self, AvatarPath};
use neue_core::world::desk::avatar_pilot::{self, AiDoes, AvatarPilot};
use neue_core::world::desk::avatar_status::{self, AiNow, AvatarSign, AvatarStatus, Standing};
use neue_core::world::desk::avatar_target::{Anchor, AvatarTarget, AvatarTargets};
use neue_core::world::desk::desk_codec;
use neue_core::world::desk::desk_model::Desk;
use neue_core::world::desk::geometry::DeskPoint;
use neue_core::world::desk::world_icons::{self, Icon, IconShape};
use neue_core::world::world::BoardKind;
use serde_json::{Value, json};

use crate::input::text;
use crate::world_desk::{
    decision, int, long, many, name, of, opt, or_null, point, real, rect, rect_of, sha, steps, words,
};

fn does(w: &[&str]) -> AiDoes {
    let s = |i: usize| w[i].to_string();
    let o = |i: usize| opt(w[i]).map(str::to_string);
    match w[0] {
        "turn-start" => AiDoes::TurnStart,
        "write" => AiDoes::Write(s(1)),
        "run" => AiDoes::Run(s(1)),
        "tool" => AiDoes::Tool(s(1), o(2)),
        "show" => AiDoes::Show(s(1), o(2)),
        "make" => AiDoes::MakeApp(s(1), s(2)),
        "open" => AiDoes::OpenApp(s(1), s(2)),
        "press" => AiDoes::Press(s(1), s(2), s(3)),
        "read" => AiDoes::Read(AppRef::parse(w[1]).expect("an app"), s(2)),
        "question" => AiDoes::Question,
        "turn-end" => AiDoes::TurnEnd,
        other => panic!("nothing Ai does is {other:?}"),
    }
}

/// A desk with these windows open, in this order.
fn desk(open: &str) -> Desk {
    let windows: Vec<Value> = open.split(' ').filter(|a| !a.is_empty()).map(|a| json!({ "app": a })).collect();
    desk_codec::decode(Some(&json!({ "windows": windows }).to_string()))
}

const ANCHORS: &[Anchor] = &[
    Anchor::Home,
    Anchor::Launch,
    Anchor::Icon,
    Anchor::Cell,
    Anchor::Title,
    Anchor::Caret,
    Anchor::Line,
    Anchor::Tabs,
    Anchor::Tab,
    Anchor::Head,
    Anchor::Widget,
    Anchor::Composer,
    Anchor::Body,
    Anchor::Here,
];

fn status(s: &AvatarStatus) -> String {
    format!(
        "AvatarStatus(kind={}, verb={}, subject={}, named={})",
        name(&s.kind),
        s.verb,
        or_null(s.subject.as_ref()),
        s.named
    )
}

fn target(t: &AvatarTarget) -> String {
    format!(
        "AvatarTarget(anchor={}, app={}, key={}, press={}, follow={}, status={}, dwell={}, doing={})",
        name(&t.anchor),
        or_null(t.app.as_ref()),
        or_null(t.key.as_ref()),
        t.press,
        t.follow,
        t.status,
        or_null(t.dwell),
        or_null(t.doing.as_ref().map(status))
    )
}

/// `world-avatar`.
pub fn world_avatar(input: &Value) -> Value {
    match text(input, "op") {
        "route" => {
            let said = |w: &Vec<&str>| {
                let route = avatar_pilot::route(&does(&w[2..]), &desk(w[0]), decision(w[1]));
                route.iter().map(target).collect::<Vec<_>>().join("; ")
            };
            steps(input, "asked").iter().map(said).collect()
        }
        "waits" => {
            let all = [(true, true), (true, false), (false, true), (false, false)];
            all.iter().map(|(f, s)| avatar_pilot::arrive_wait(*f, *s).to_string()).collect()
        }
        "walk" => {
            let mut p = AvatarPilot::default();
            let stands = |p: &AvatarPilot| {
                let doing = or_null(p.doing().map(status));
                format!("{}|{}|{doing}|{}|{}", or_null(p.current().map(target)), p.status(), p.asleep(), p.behind())
            };
            let mut seen = Vec::new();
            for w in steps(input, "steps") {
                let mut answer = String::new();
                match w[0] {
                    "on" => p.on(&does(&w[3..]), &desk(w[1]), decision(w[2])),
                    "skip" => p.skip(),
                    _ => answer = or_null(p.next(long(w[1]), w[2] == "true").map(target)),
                }
                let at = or_null(p.current().map(|t| name(&t.anchor)));
                let held = sha(&format!("{answer}{}", stands(&p)));
                seen.push(format!("{at} {} {} {} {held}", p.status(), p.asleep(), p.behind()));
            }
            seen.push(stands(&p));
            json!(seen)
        }
        "targets" => {
            let mut t = AvatarTargets::default();
            let mut seen = Vec::new();
            for w in steps(input, "steps") {
                let place = || (opt(w[1]), of(ANCHORS, w[2]), opt(w[3]));
                let mut said = String::new();
                match w[0] {
                    "report" => {
                        let (app, anchor, key) = place();
                        t.report(app, anchor, rect_of(&w[4..]), key);
                    }
                    "forget" => t.forget(w[1]),
                    "drop" => {
                        let (app, anchor, key) = place();
                        t.unreport(app, anchor, key);
                    }
                    _ => {
                        let (app, anchor, key) = place();
                        let to = AvatarTarget { key: key.map(str::to_string), ..AvatarTarget::new(anchor, app, "") };
                        let from = DeskPoint::new(real(w[4]), real(w[5]));
                        let there = or_null(t.rect(app, anchor, key).map(|r| rect(&r)));
                        said = format!("{there} {}", or_null(t.point(&to, from, real(w[6])).map(point)));
                    }
                }
                seen.push(said);
            }
            json!(seen)
        }
        other => panic!("no op {other:?}"),
    }
}

fn float(w: &str) -> f32 {
    to_float_or_null(w).expect("a Float")
}

/// `world-path`.
pub fn world_path(input: &Value) -> Value {
    match text(input, "op") {
        "ease" => words(input, "at").into_iter().map(|t| flo(family_ease::ease(float(t)))).collect(),
        "approach" => {
            let said = |w: &Vec<&str>| flo(desk_lean::approach(float(w[0]), float(w[1]), float(w[2]), float(w[3])));
            steps(input, "asked").iter().map(said).collect()
        }
        "measures" => {
            let said = |d: &str| format!("{} {}", avatar_path::duration(real(d)), dec(avatar_path::lift(real(d))));
            words(input, "of").into_iter().map(said).collect()
        }
        "walk" => {
            let start = words(input, "start");
            let mut a = AvatarPath::new(DeskPoint::new(real(start[0]), real(start[1])), start[2] == "true");
            let mut seen = Vec::new();
            for w in steps(input, "steps") {
                let to = || DeskPoint::new(real(w[1]), real(w[2]));
                let at = long(
                    w[match w[0] {
                        "hop" | "follow" => 3,
                        "hop-near" => 2,
                        _ => 1,
                    }],
                );
                match w[0] {
                    "hop" => a.hop_to(to(), at, opt(w[4]).map(long)),
                    "hop-near" => a.hop_to(a.position().plus(DeskPoint::new(real(w[1]), 0.0)), at, None),
                    "follow" => a.follow(to(), at),
                    "skip" => a.skip(at),
                    _ => {
                        a.step(at);
                    }
                }
                seen.push(format!(
                    "{} {} {} {} {} {} {} {}",
                    point(a.position()),
                    point(a.target()),
                    or_null(a.landed_at()),
                    a.wants_frames(at),
                    dec(a.progress(at)),
                    flo(a.alpha(at)),
                    flo(a.lean(at)),
                    point(a.direction(at))
                ));
            }
            json!(seen)
        }
        other => panic!("no op {other:?}"),
    }
}

fn full(s: Option<&AvatarStatus>) -> String {
    or_null(s.map(|s| {
        let (face, sign) = (s.kind.expression().id(), name(&s.kind.sign()));
        let held = avatar_status::hold(s);
        format!("{} {face} {sign} {} {} {} {held}", status(s), s.text(), s.pulses(), s.speaks_up())
    }))
}

fn ended(w: &[&str]) -> Option<AvatarStatus> {
    (!w.is_empty()).then(|| avatar_status::ran(w[0], w[1] == "true", w[2]))
}

fn resolved(input: &Value) -> Value {
    let (said, ends) = (steps(input, "said"), steps(input, "ends"));
    let one = |w: &Vec<&str>| {
        let at = |i: usize| usize::try_from(int(w[i])).expect("a place");
        let ai: Vec<&str> = w[4].split(' ').collect();
        let now = AiNow {
            running: ai[0] == "1",
            tool: opt(ai[1]).map(str::to_string),
            asking: ai[2] == "1",
            answering: ai[3] == "1",
        };
        let doing = Some(&said[at(0)]).filter(|d| !d.is_empty()).and_then(|d| avatar_status::of(&does(d)));
        let end = ended(&ends[at(1)]);
        let what = avatar_status::resolve(
            doing.as_ref().map(|d| (d, long(w[2]))),
            end.as_ref().map(|e| (e, 100)),
            &now,
            long(w[3]),
        );
        let what = or_null(what.map(|s| format!("{} {}", name(&s.kind), s.text())));
        format!("{what} {}", or_null(avatar_status::expires(end.as_ref(), 100)))
    };
    steps(input, "asked").iter().map(one).collect()
}

fn plated(w: &[&str]) -> String {
    let n = int(w[1]);
    let bit = |i: i32| (n >> i) & 1 == 1;
    let s = opt(w[0]).and_then(|k| avatar_status::of(&does(&[k, "a.js"])));
    let at = Standing { avatar_on: bit(0), asleep: bit(1), at_home: bit(2), recede: bit(3), person_took_over: bit(4) };
    name(&avatar_status::plate(s.as_ref(), at))
}

fn names(input: &Value) -> Value {
    let asked = steps(input, "asked");
    let room = |w: &Vec<&str>| avatar_status::short_name(w[0], usize::try_from(int(w[1])).unwrap_or(0));
    let mut each: Vec<&str> = Vec::new();
    for w in &asked {
        if !each.contains(&w[0]) {
            each.push(w[0]);
        }
    }
    let like = each.into_iter().map(|n| avatar_status::looks_like_file(n).to_string());
    asked.iter().map(room).chain(like).collect()
}

/// `world-status`.
pub fn world_status(input: &Value) -> Value {
    let own = || [avatar_status::think(), avatar_status::answer(), avatar_status::waiting(), avatar_status::done()];
    match text(input, "op") {
        "of" => {
            let did = |w: &Vec<&str>| full(avatar_status::of(&does(w)).as_ref());
            steps(input, "asked").iter().map(did).chain(own().iter().map(|s| full(Some(s)))).collect()
        }
        "ran" => steps(input, "asked").iter().map(|w| full(ended(w).as_ref())).collect(),
        "tools" => {
            let said =
                |t: &str| format!("{}{}", full(Some(&avatar_status::for_tool(t))), avatar_status::is_world_tool(t));
            words(input, "tools").into_iter().map(said).collect()
        }
        "resolve" => resolved(input),
        "plate" => steps(input, "asked").iter().map(|w| plated(w)).collect(),
        "place" => {
            let said = |w: &Vec<&str>| {
                let on = opt(w[5]).map(|_| rect_of(&w[5..]));
                let at = DeskPoint::new(real(w[0]), real(w[1]));
                let s = avatar_status::place(at, real(w[2]), real(w[3]), real(w[4]), on.as_ref());
                let page = |size| avatar_status::on_page(at, on.as_ref(), size);
                format!("Spot(x={}, y={}, right={}) {} {}", dec(s.x), dec(s.y), s.right, page(0.0), page(28.0))
            };
            steps(input, "asked").iter().map(said).collect()
        }
        "edges" => {
            let on = rect_of(&words(input, "bounds"));
            let said = |w: &Vec<&str>| {
                let at = DeskPoint::new(real(w[0]), real(w[1]));
                let page = |size| avatar_status::on_page(at, Some(&on), size);
                format!("({}, {})", page(0.0), page(28.0))
            };
            steps(input, "at").iter().map(said).collect()
        }
        "breath" => words(input, "at").into_iter().map(|t| flo(avatar_status::breath(long(t)))).collect(),
        "names" => names(input),
        "files" => words(input, "of").into_iter().map(|f| avatar_status::looks_like_file(f).to_string()).collect(),
        "words" => {
            let said = |w: &Vec<&str>| {
                let s = avatar_status::of(&does(&w[1..]));
                or_null(s.map(|s| {
                    let c = s.words(usize::try_from(int(w[0])).expect("a room"));
                    let subject = or_null(c.subject.as_ref());
                    format!("Words(verb={}, subject={subject}, named={}) {}", c.verb, c.named, c.text())
                }))
            };
            steps(input, "asked").iter().map(said).collect()
        }
        "grouped" => words(input, "of").into_iter().map(|n| avatar_status::grouped(long(n))).collect(),
        "instrument" => {
            let said = |w: &Vec<&str>| {
                let args = opt(w[1]).map(|a| json::parse(a).expect("JSON"));
                avatar_status::instrument(w[0], args.as_ref().and_then(Element::as_object))
            };
            steps(input, "asked").iter().map(said).collect()
        }
        other => panic!("no op {other:?}"),
    }
}

fn shape(s: &IconShape) -> String {
    match s {
        IconShape::Path(points, closed) => {
            let at = many(points.iter().map(|(x, y)| format!("IconPt(x={x}, y={y})")));
            format!("Path(points={at}, closed={closed})")
        }
        IconShape::Box { x, y, w, h, filled } => format!("Box(x={x}, y={y}, w={w}, h={h}, filled={filled})"),
        IconShape::Arc { cx, cy, r, start, sweep } => {
            format!("Arc(cx={cx}, cy={cy}, r={r}, start={start}, sweep={sweep})")
        }
    }
}

const SIGNS: [AvatarSign; 12] = [
    AvatarSign::Write,
    AvatarSign::Run,
    AvatarSign::Read,
    AvatarSign::Browse,
    AvatarSign::Show,
    AvatarSign::App,
    AvatarSign::Press,
    AvatarSign::Think,
    AvatarSign::Say,
    AvatarSign::Ask,
    AvatarSign::Done,
    AvatarSign::Failed,
];

/// `world-icons`.
pub fn world_icons(input: &Value) -> Value {
    match text(input, "op") {
        "all" => {
            let drawn = |i: &Icon| format!("{}: {}", i.name, i.shapes.iter().map(shape).collect::<Vec<_>>().join("; "));
            let named = |i: Icon| i.name.to_string();
            let mut out: Vec<String> = world_icons::ALL.iter().map(drawn).collect();
            out.extend(world_icons::GLYPHS.iter().map(|(k, v)| format!("{k} {}", v.name)));
            out.extend(BuiltInApp::ENTRIES.map(|a| named(world_icons::built_in(a))));
            let kinds = BoardKind::ENTRIES.iter().copied().map(Some).chain([None]);
            out.extend(kinds.map(|k| named(world_icons::page(k))));
            out.extend(SIGNS.map(|s| named(world_icons::sign(s))));
            out.extend(AppKind::ENTRIES.map(|k| world_icons::default_glyph(k).to_string()));
            out.push(shape(&world_icons::TILE_FRAME));
            json!(out)
        }
        "tiles" => {
            let said = |w: &Vec<&str>| {
                let t = world_icons::tile(w[0], AppKind::of(w[1]), opt(w[2]), opt(w[3]));
                format!("{} {}", t.glyph.name, t.monogram)
            };
            steps(input, "asked").iter().map(said).collect()
        }
        "kinds" => words(input, "of").into_iter().chain([""]).map(|k| AppKind::of(k).id()).collect(),
        other => panic!("no op {other:?}"),
    }
}

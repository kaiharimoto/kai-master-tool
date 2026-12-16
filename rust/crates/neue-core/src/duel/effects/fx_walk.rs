//! `core/duel/effects/FxWalk.kt`: every step an effect holds however deep, whether anything in it is a word this build
//! cannot read or nests past what the engine walks, and what an activation includes, read off its steps.
//!
//! Parity lane: `fx-book`.

use super::card_script::{Area, Cond, Dest, Effect, Filter, Includes, Kind, Num, Op, Opt, Pick, Proc, Step};
use super::fx_steps::MOST_DEPTH;

/// `DEEPEST`: a filter or a condition nested past this is never read.
pub const DEEPEST: i32 = 32;

/// `steps(list)`: every step of `list`, nested ones after their parent, in order.
#[must_use]
pub fn steps(list: &[Step]) -> Vec<&Step> {
    fn walk<'a>(list: &'a [Step], out: &mut Vec<&'a Step>) {
        for s in list {
            out.push(s);
            match &s.op {
                Op::Choose(c) => c.options.iter().for_each(|o| walk(o, out)),
                Op::If(i) => {
                    walk(&i.then, out);
                    walk(&i.otherwise, out);
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(list, &mut out);
    out
}

/// `steps(e)`: every step of `e`, its cost, then what it does.
#[must_use]
pub fn effect_steps(e: &Effect) -> Vec<&Step> {
    let mut out = steps(&e.cost);
    out.extend(steps(&e.does));
    out
}

/// `depth(steps, cap)`: how deep `list` nests, 1 for a flat list, counted no further than `cap`.
#[must_use]
pub fn depth(list: &[Step], cap: i32) -> i32 {
    if list.is_empty() {
        return 0;
    }
    if cap <= 0 {
        return 1;
    }
    1 + list
        .iter()
        .map(|s| match &s.op {
            Op::Choose(c) => c.options.iter().map(|o| depth(o, cap - 1)).max().unwrap_or(0),
            Op::If(i) => depth(&i.then, cap - 1).max(depth(&i.otherwise, cap - 1)),
            _ => 0,
        })
        .max()
        .unwrap_or(0)
}

fn deep_filter(x: Option<&Filter>, d: i32) -> bool {
    x.is_some_and(|x| {
        d > DEEPEST
            || match x {
                Filter::All(a) => a.all.iter().any(|f| deep_filter(Some(f), d + 1)),
                Filter::AnyOf(a) => a.any.iter().any(|f| deep_filter(Some(f), d + 1)),
                Filter::Not(n) => deep_filter(Some(&n.not), d + 1),
                _ => false,
            }
    })
}

fn deep_num(x: &Num, d: i32) -> bool {
    matches!(x, Num::Count(c) if deep_filter(Some(&c.where_), d + 1))
}

fn deep_cond(x: Option<&Cond>, d: i32) -> bool {
    x.is_some_and(|x| {
        d > DEEPEST
            || match x {
                Cond::All(a) => a.all.iter().any(|c| deep_cond(Some(c), d + 1)),
                Cond::AnyOf(a) => a.any.iter().any(|c| deep_cond(Some(c), d + 1)),
                Cond::Not(n) => deep_cond(Some(&n.not), d + 1),
                Cond::Controls(c) => deep_filter(Some(&c.where_), d + 1) || deep_num(&c.n, d + 1),
                Cond::Count(c) => deep_filter(Some(&c.where_), d + 1) || deep_num(&c.n, d + 1),
                Cond::Newest(n) => deep_filter(n.about.as_ref(), d + 1),
                _ => false,
            }
    })
}

fn deep_pick(x: &Pick) -> bool {
    deep_filter(Some(&x.where_), 0)
}

fn deep_steps(list: &[Step], d: i32) -> bool {
    d > MOST_DEPTH
        || list.iter().any(|st| match &st.op {
            Op::Choose(c) => c.options.iter().any(|o| deep_steps(o, d + 1)),
            Op::If(i) => deep_cond(Some(&i.cond), 0) || deep_steps(&i.then, d + 1) || deep_steps(&i.otherwise, d + 1),
            Op::Move(o) => deep_pick(&o.pick),
            Op::Add(o) | Op::Send(o) | Op::Discard(o) | Op::Destroy(o) | Op::Tribute(o) | Op::Reveal(o) => {
                deep_pick(&o.pick)
            }
            Op::Banish(o) => deep_pick(&o.pick),
            Op::Return(o) => deep_pick(&o.pick),
            Op::SpecialSummon(o) => deep_pick(&o.pick),
            Op::Attach(o) => deep_pick(&o.pick),
            Op::Counter(o) => deep_pick(&o.pick),
            Op::ChangeLevel(o) => deep_pick(&o.pick),
            Op::NegateEffects(o) => deep_pick(&o.pick),
            Op::FusionSummon(o) => deep_filter(Some(&o.fusion), 0),
            Op::RitualSummon(o) => deep_filter(Some(&o.ritual), 0),
            Op::SynchroSummon(o) | Op::XyzSummon(o) | Op::LinkSummon(o) => deep_filter(Some(&o.f), 0),
            Op::NormalSummonAgain(o) => deep_filter(Some(&o.filter), 0),
            Op::Declare(o) => deep_filter(o.among.as_ref(), 0),
            Op::Restrict(o) => deep_filter(o.restriction.except.as_ref(), 0),
            _ => false,
        })
}

/// `tooDeep(e)`: whether `e` nests deeper than the engine walks, checked without going deeper than that itself.
#[must_use]
pub fn too_deep(e: &Effect) -> bool {
    deep_steps(&e.cost, 1)
        || deep_steps(&e.does, 1)
        || deep_cond(e.condition.as_ref(), 0)
        || deep_filter(e.trigger.as_ref().and_then(|t| t.about.as_ref()), 0)
        || deep_filter(e.respond.as_ref().and_then(|r| r.about.as_ref()), 0)
        || e.targets.iter().any(deep_pick)
        || e.leaves.iter().any(|r| deep_filter(r.except.as_ref(), 0))
}

/// `unread(f, d)`: whether a filter holds a word this build cannot read, or nests past [`DEEPEST`].
#[must_use]
pub fn unread_filter(f: Option<&Filter>, d: i32) -> bool {
    match f {
        Some(Filter::Unknown(_)) => true,
        Some(Filter::All(a)) => d >= DEEPEST || a.all.iter().any(|x| unread_filter(Some(x), d + 1)),
        Some(Filter::AnyOf(a)) => d >= DEEPEST || a.any.iter().any(|x| unread_filter(Some(x), d + 1)),
        Some(Filter::Not(n)) => d >= DEEPEST || unread_filter(Some(&n.not), d + 1),
        None | Some(_) => false,
    }
}

/// `unread(n)`.
#[must_use]
pub fn unread_num(n: Option<&Num>) -> bool {
    match n {
        Some(Num::Unknown(_)) => true,
        Some(Num::Count(c)) => unread_filter(Some(&c.where_), 0),
        _ => false,
    }
}

/// `unread(c, d)`.
#[must_use]
pub fn unread_cond(c: Option<&Cond>, d: i32) -> bool {
    match c {
        Some(Cond::Unknown(_)) => true,
        Some(Cond::Controls(x)) => unread_filter(Some(&x.where_), 0) || unread_num(Some(&x.n)),
        Some(Cond::Count(x)) => unread_filter(Some(&x.where_), 0) || unread_num(Some(&x.n)),
        Some(Cond::Newest(x)) => unread_filter(x.about.as_ref(), 0),
        Some(Cond::Lp(x)) => unread_num(Some(&x.n)),
        Some(Cond::Compare(x)) => unread_num(Some(&x.left)) || unread_num(Some(&x.right)),
        Some(Cond::All(x)) => d >= DEEPEST || x.all.iter().any(|y| unread_cond(Some(y), d + 1)),
        Some(Cond::AnyOf(x)) => d >= DEEPEST || x.any.iter().any(|y| unread_cond(Some(y), d + 1)),
        Some(Cond::Not(x)) => d >= DEEPEST || unread_cond(Some(&x.not), d + 1),
        None | Some(_) => false,
    }
}

/// `unread(p)`.
#[must_use]
pub fn unread_pick(p: &Pick) -> bool {
    unread_filter(Some(&p.where_), 0)
}

/// `unread(op)`.
#[must_use]
pub fn unread_op(op: &Op) -> bool {
    match op {
        Op::Unknown(_) => true,
        Op::Move(o) => unread_pick(&o.pick),
        Op::Add(o) | Op::Send(o) | Op::Discard(o) | Op::Destroy(o) | Op::Tribute(o) | Op::Reveal(o) => {
            unread_pick(&o.pick)
        }
        Op::Banish(o) => unread_pick(&o.pick),
        Op::Return(o) => unread_pick(&o.pick),
        Op::SpecialSummon(o) => unread_pick(&o.pick),
        Op::FusionSummon(o) => unread_filter(Some(&o.fusion), 0),
        Op::RitualSummon(o) => unread_filter(Some(&o.ritual), 0),
        Op::SynchroSummon(o) | Op::XyzSummon(o) | Op::LinkSummon(o) => unread_filter(Some(&o.f), 0),
        Op::Attach(o) => unread_pick(&o.pick),
        Op::ChangeLevel(o) => unread_pick(&o.pick) || unread_num(o.to.as_ref()) || unread_num(o.by.as_ref()),
        Op::NegateEffects(o) => unread_pick(&o.pick),
        Op::Lp(o) => unread_num(Some(&o.delta)),
        Op::PayLp(o) => unread_num(Some(&o.n)),
        Op::Counter(o) => unread_pick(&o.pick),
        Op::NormalSummonAgain(o) => unread_filter(Some(&o.filter), 0),
        Op::Choose(o) => o.options.iter().any(|opt| opt.iter().any(|s| unread_op(&s.op))),
        Op::If(o) => unread_cond(Some(&o.cond), 0) || o.then.iter().chain(&o.otherwise).any(|s| unread_op(&s.op)),
        Op::Restrict(o) => unread_filter(o.restriction.except.as_ref(), 0),
        Op::Declare(o) => unread_filter(o.among.as_ref(), 0),
        Op::Draw(_) | Op::Shuffle(_) | Op::Detach(_) | Op::Token(_) | Op::Negate(_) => false,
    }
}

/// `unread(p)` of a procedure.
#[must_use]
pub fn unread_proc(p: &Proc) -> bool {
    match p {
        Proc::Unknown(_) => true,
        Proc::Fusion(f) => f.materials.iter().any(|m| unread_filter(Some(&m.where_), 0)),
        Proc::Synchro(s) => unread_filter(Some(&s.tuner.where_), 0) || unread_filter(Some(&s.others.where_), 0),
        Proc::Xyz(x) => unread_filter(Some(&x.each), 0),
        Proc::Link(l) => unread_filter(Some(&l.each), 0) || unread_filter(l.also.as_ref(), 0),
        Proc::Ritual => false,
        Proc::Inherent(i) => {
            let as_effect = Effect {
                condition: i.condition.clone(),
                cost: i.cost.clone(),
                ..Effect::of(super::card_script::FxTag::PROC, Kind::Ignition)
            };
            too_deep(&as_effect)
                || unread_cond(i.condition.as_ref(), 0)
                || matches!(i.opt, Some(Opt::Unknown(_)))
                || i.cost.iter().any(|s| unread_op(&s.op))
        }
    }
}

/// `unread(e)`: whether anything in `e` is a word this build cannot read; such an effect is never used.
#[must_use]
pub fn unread_effect(e: &Effect) -> bool {
    too_deep(e)
        || matches!(e.opt, Some(Opt::Unknown(_)))
        || unread_cond(e.condition.as_ref(), 0)
        || unread_filter(e.trigger.as_ref().and_then(|t| t.about.as_ref()), 0)
        || unread_filter(e.respond.as_ref().and_then(|r| r.about.as_ref()), 0)
        || e.targets.iter().any(unread_pick)
        || effect_steps(e).iter().any(|s| unread_op(&s.op))
        || e.leaves.iter().any(|r| unread_filter(r.except.as_ref(), 0))
}

/// `includes(e)`: what an activation of `e` includes, read off what it does, in the order first found.
#[must_use]
pub fn includes(e: &Effect) -> Vec<Includes> {
    let mut out: Vec<Includes> = Vec::new();
    let mut add = |i: Includes| {
        if !out.contains(&i) {
            out.push(i);
        }
    };
    let from_deck = |p: &Pick| p.from.iter().any(|s| s.area == Area::Deck) || p.top;
    for s in steps(&e.does) {
        match &s.op {
            Op::Add(o) => {
                if o.pick.from.iter().any(|s| s.area == Area::Deck) {
                    add(Includes::Search);
                }
                if o.pick.from.iter().any(|s| matches!(s.area, Area::Gy | Area::Banished)) {
                    add(Includes::Salvage);
                }
            }
            Op::Send(o) if from_deck(&o.pick) => add(Includes::SendFromDeck),
            Op::Move(o) if o.to == Dest::Gy && from_deck(&o.pick) => add(Includes::SendFromDeck),
            Op::SpecialSummon(_)
            | Op::FusionSummon(_)
            | Op::RitualSummon(_)
            | Op::SynchroSummon(_)
            | Op::XyzSummon(_)
            | Op::LinkSummon(_)
            | Op::Token(_) => add(Includes::SpecialSummon),
            Op::Draw(_) => add(Includes::Draw),
            Op::Destroy(_) => add(Includes::Destroy),
            Op::Banish(_) => add(Includes::Banish),
            Op::Return(_) => add(Includes::Return),
            Op::Negate(_) | Op::NegateEffects(_) => add(Includes::Negate),
            Op::Discard(_) => add(Includes::Discard),
            _ => {}
        }
    }
    out
}

//! Rewrites the changed lines of a crate so that every small mistake they could hold is there, switched off: each asks
//! `crate::mutate::on(id)`, and the driver switches one on at a time. See the README beside it.
use proc_macro2::Span;
use quote::{ToTokens, quote};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use syn::spanned::Spanned;
use syn::visit_mut::{self, VisitMut};
use syn::*;

struct V {
    next: u32,
    file: String,
    out: String,
    lines: Vec<(usize, usize)>,
    skip: HashSet<u32>,
    regex: bool,
    in_static: bool,
    enums: HashMap<String, Vec<Vec<String>>>,
}

/// Every enum of the crate whose variants carry nothing, by its name: one variant is written for another.
fn plain_enums(src: &std::path::Path, into: &mut HashMap<String, Vec<Vec<String>>>) {
    struct Enums<'a>(&'a mut HashMap<String, Vec<Vec<String>>>);
    impl VisitMut for Enums<'_> {
        fn visit_item_enum_mut(&mut self, e: &mut ItemEnum) {
            if e.variants.len() > 1 && e.variants.iter().all(|v| matches!(v.fields, Fields::Unit)) {
                self.0
                    .entry(e.ident.to_string())
                    .or_default()
                    .push(e.variants.iter().map(|v| v.ident.to_string()).collect());
            }
        }
    }
    let mut found: Vec<_> = std::fs::read_dir(src).unwrap().map(|e| e.unwrap().path()).collect();
    found.sort();
    for path in found {
        if path.is_dir() {
            plain_enums(&path, into);
        } else if path.extension().is_some_and(|e| e == "rs") {
            Enums(into).visit_file_mut(&mut parse_file(&std::fs::read_to_string(&path).unwrap()).unwrap());
        }
    }
}

impl V {
    fn wanted(&self, s: Span) -> bool {
        let l = s.start().line;
        self.lines.iter().any(|(a, b)| *a <= l && l <= *b)
    }
    fn id(&mut self, s: Span, what: &str) -> Option<u32> {
        if !self.wanted(s) {
            return None;
        }
        self.next += 1;
        let id = self.next;
        writeln!(
            self.out,
            "{id}\t{}:{}\t{}\t{}",
            self.file,
            s.start().line,
            if self.in_static { "S" } else { "-" },
            what.replace(['\n', '\t'], " ")
        )
        .unwrap();
        if self.skip.contains(&id) { None } else { Some(id) }
    }
    fn on(id: u32) -> Expr {
        parse_quote!(crate::mutate::on(#id))
    }
    fn wrap(inst: Expr, alts: Vec<(u32, Expr)>) -> Expr {
        let mut e = inst;
        for (id, m) in alts.into_iter().rev() {
            let on = Self::on(id);
            e = parse_quote!((if #on { #m } else { #e }));
        }
        e
    }
    fn text(e: &impl ToTokens) -> String {
        let mut s = e.to_token_stream().to_string();
        if s.len() > 90 {
            let mut n = 90;
            while !s.is_char_boundary(n) {
                n -= 1
            }
            s.truncate(n);
        }
        s
    }
}

fn has_let(e: &Expr) -> bool {
    match e {
        Expr::Let(_) => true,
        Expr::Binary(b) if matches!(b.op, BinOp::And(_)) => has_let(&b.left) || has_let(&b.right),
        Expr::Paren(p) => has_let(&p.expr),
        _ => false,
    }
}

fn last_seg(e: &Expr) -> String {
    if let Expr::Path(p) = e {
        p.path.segments.last().map(|s| s.ident.to_string()).unwrap_or_default()
    } else {
        String::new()
    }
}

fn cond(v: &mut V, e: &mut Expr) {
    // a condition: forced true, forced false
    if has_let(e) {
        v.visit_expr_mut(e);
        return;
    }
    let sp = e.span();
    let t = v.id(sp, &format!("if TRUE: {}", V::text(e)));
    let f = v.id(sp, &format!("if FALSE: {}", V::text(e)));
    v.visit_expr_mut(e);
    let mut alts = vec![];
    if let Some(t) = t {
        alts.push((t, parse_quote!(true)));
    }
    if let Some(f) = f {
        alts.push((f, parse_quote!(false)));
    }
    *e = V::wrap(e.clone(), alts);
}

fn simple(e: &Expr) -> bool {
    match e {
        Expr::Path(_) => true,
        Expr::Field(f) => simple(&f.base),
        Expr::Tuple(t) => t.elems.iter().all(simple),
        Expr::Reference(r) => simple(&r.expr),
        Expr::Unary(u) => simple(&u.expr),
        Expr::MethodCall(m) => {
            m.args.is_empty()
                && simple(&m.receiver)
                && ["as_str", "as_deref", "as_ref", "len", "first", "last", "as_slice"]
                    .contains(&m.method.to_string().as_str())
        }
        _ => false,
    }
}

fn binds(p: &Pat) -> bool {
    struct B(bool);
    impl VisitMut for B {
        fn visit_pat_ident_mut(&mut self, i: &mut PatIdent) {
            let s = i.ident.to_string();
            if s.chars().next().unwrap().is_lowercase() {
                self.0 = true;
            }
        }
    }
    let mut b = B(false);
    b.visit_pat_mut(&mut p.clone());
    b.0
}

fn regex_variants(s: &str) -> Vec<String> {
    let mut out = vec![];
    if let Some(r) = s.strip_prefix('^') {
        out.push(r.to_string());
    }
    if let Some(r) = s.strip_suffix('$') {
        out.push(r.to_string());
    }
    let cs: Vec<char> = s.chars().collect();
    // each alternative dropped
    for (i, c) in cs.iter().enumerate() {
        if *c == '|' {
            let mut j = i + 1;
            let mut d = 0;
            while j < cs.len() {
                match cs[j] {
                    '(' => d += 1,
                    ')' if d == 0 => break,
                    ')' => d -= 1,
                    '|' if d == 0 => break,
                    _ => {}
                }
                j += 1;
            }
            out.push(cs[..i].iter().chain(&cs[j..]).collect());
            // the one before
            let mut j = i;
            let mut d = 0;
            while j > 0 {
                match cs[j - 1] {
                    ')' => d += 1,
                    '(' if d == 0 => break,
                    '(' => d -= 1,
                    '|' if d == 0 => break,
                    _ => {}
                }
                j -= 1;
            }
            if !(j >= 1 && cs.get(j) == Some(&'?')) {
                out.push(cs[..j].iter().chain(&cs[i + 1..]).collect());
            }
        }
        if *c == '+' && i > 0 && cs[i - 1] != '[' && cs[i - 1] != '\\' {
            let mut v = cs.clone();
            v[i] = '*';
            out.push(v.iter().collect());
            let mut v = cs.clone();
            v.remove(i);
            out.push(v.iter().collect());
        }
        if *c == '*' && i > 0 && cs[i - 1] != '\\' {
            let mut v = cs.clone();
            v[i] = '+';
            out.push(v.iter().collect());
        }
        if *c == '?' && i > 0 && cs[i - 1] != '(' && cs[i - 1] != '\\' {
            let mut v = cs.clone();
            v.remove(i);
            out.push(v.iter().collect());
        }
    }
    out.retain(|x| x != s);
    out
}

impl VisitMut for V {
    fn visit_attribute_mut(&mut self, _: &mut Attribute) {}
    fn visit_pat_mut(&mut self, _: &mut Pat) {}
    fn visit_type_mut(&mut self, _: &mut Type) {}
    fn visit_item_const_mut(&mut self, _: &mut ItemConst) {}
    fn visit_impl_item_const_mut(&mut self, _: &mut ImplItemConst) {}
    fn visit_item_static_mut(&mut self, s: &mut ItemStatic) {
        self.in_static = true;
        struct C<'a>(&'a mut V);
        impl VisitMut for C<'_> {
            fn visit_expr_closure_mut(&mut self, c: &mut ExprClosure) {
                self.0.visit_expr_mut(&mut c.body);
            }
            fn visit_type_mut(&mut self, _: &mut Type) {}
        }
        C(self).visit_expr_mut(&mut s.expr);
        self.in_static = false;
    }
    fn visit_item_mod_mut(&mut self, m: &mut ItemMod) {
        if m.ident != "tests" {
            visit_mut::visit_item_mod_mut(self, m);
        }
    }
    fn visit_item_fn_mut(&mut self, f: &mut ItemFn) {
        if f.sig.constness.is_none() {
            self.visit_block_mut(&mut f.block);
        }
    }
    fn visit_impl_item_fn_mut(&mut self, f: &mut ImplItemFn) {
        if f.sig.constness.is_none() {
            self.visit_block_mut(&mut f.block);
        }
    }
    fn visit_generic_argument_mut(&mut self, _: &mut GenericArgument) {}
    fn visit_item_macro_mut(&mut self, _: &mut ItemMacro) {}

    fn visit_block_mut(&mut self, b: &mut Block) {
        let n = b.stmts.len();
        for (i, st) in b.stmts.iter_mut().enumerate() {
            match st {
                Stmt::Expr(e, Some(_)) => {
                    let id = if matches!(e, Expr::Return(_) | Expr::Break(_) | Expr::Continue(_)) && i + 1 == n {
                        None
                    } else {
                        self.id(e.span(), &format!("dropped: {}", V::text(e)))
                    };
                    self.visit_expr_mut(e);
                    if let Some(id) = id {
                        let on = Self::on(id);
                        let e2 = e.clone();
                        *st = parse_quote!(if !#on { #e2; });
                    }
                }
                Stmt::Expr(e, None) if i + 1 < n && matches!(e, Expr::If(_) | Expr::ForLoop(_) | Expr::While(_)) => {
                    let id = self.id(e.span(), &format!("dropped: {}", V::text(e)));
                    self.visit_expr_mut(e);
                    if let Some(id) = id {
                        let on = Self::on(id);
                        let e2 = e.clone();
                        *st = parse_quote!(if !#on { #e2 });
                    }
                }
                Stmt::Local(l) => {
                    if let Some(i) = &mut l.init {
                        self.visit_expr_mut(&mut i.expr);
                        if let Some((_, d)) = &mut i.diverge {
                            self.visit_expr_mut(d);
                        }
                    }
                }
                Stmt::Macro(_) => {}
                _ => self.visit_stmt_mut(st),
            }
        }
    }

    fn visit_expr_closure_mut(&mut self, c: &mut ExprClosure) {
        self.visit_expr_mut(&mut c.body);
    }

    fn visit_expr_mut(&mut self, e: &mut Expr) {
        let sp = e.span();
        let was = e.clone();
        match e {
            Expr::Repeat(r) => {
                self.visit_expr_mut(&mut r.expr);
            }
            Expr::If(i) => {
                cond(self, &mut i.cond);
                self.visit_block_mut(&mut i.then_branch);
                if let Some((_, x)) = &mut i.else_branch {
                    if let Expr::Block(b) = &mut **x {
                        self.visit_block_mut(&mut b.block);
                    } else {
                        let mut y = (**x).clone();
                        self.visit_expr_mut(&mut y);
                        if matches!(y, Expr::If(_) | Expr::Block(_)) {
                            **x = y;
                        } else {
                            **x = parse_quote!({ #y });
                        }
                    }
                }
            }
            Expr::While(w) => {
                if !has_let(&w.cond) {
                    let id = self.id(w.cond.span(), &format!("while FALSE: {}", V::text(&w.cond)));
                    self.visit_expr_mut(&mut w.cond);
                    if let Some(id) = id {
                        let on = Self::on(id);
                        let c = (*w.cond).clone();
                        w.cond = parse_quote!((!#on && #c));
                    }
                } else {
                    self.visit_expr_mut(&mut w.cond);
                }
                self.visit_block_mut(&mut w.body);
            }
            Expr::Match(m) => {
                let scrut = (*m.expr).clone();
                self.visit_expr_mut(&mut m.expr);
                let catchall = m.arms.last().is_some_and(|a| a.guard.is_none() && (matches!(&a.pat, Pat::Wild(_)) || matches!(&a.pat, Pat::Ident(i) if i.subpat.is_none() && i.ident.to_string().chars().next().unwrap().is_lowercase())));
                let n = m.arms.len();
                for (k, arm) in m.arms.iter_mut().enumerate() {
                    if let Some((_, g)) = &mut arm.guard {
                        let mut x = (**g).clone();
                        cond(self, &mut x);
                        **g = x;
                    }
                    let mut drops: Vec<Expr> = vec![];
                    if catchall && k + 1 < n {
                        let alts: Vec<Pat> = if let Pat::Or(o) = &arm.pat {
                            o.cases.iter().cloned().collect()
                        } else {
                            vec![arm.pat.clone()]
                        };
                        if alts.len() == 1 {
                            if let Some(id) = self.id(arm.pat.span(), &format!("arm dropped: {}", V::text(&arm.pat))) {
                                let on = Self::on(id);
                                drops.push(parse_quote!(!#on));
                            }
                        } else if simple(&scrut) {
                            for a in &alts {
                                if !binds(a) {
                                    if let Some(id) = self.id(a.span(), &format!("alternative dropped: {}", V::text(a)))
                                    {
                                        let on = Self::on(id);
                                        drops.push(parse_quote!(!(#on && matches!(#scrut, #a))));
                                    }
                                }
                            }
                        }
                    }
                    for d in drops {
                        let g = arm.guard.take();
                        arm.guard = Some(match g {
                            Some((i, g)) => {
                                (i, if has_let(&g) { parse_quote!(#d && #g) } else { parse_quote!(#d && (#g)) })
                            }
                            None => (Default::default(), Box::new(d)),
                        });
                    }
                    self.visit_expr_mut(&mut arm.body);
                    if arm.comma.is_none() {
                        arm.comma = Some(Default::default());
                    }
                }
            }
            Expr::Binary(b) => {
                let (l, r) = ((*b.left).clone(), (*b.right).clone());
                let mut alts: Vec<(u32, Expr)> = vec![];
                match b.op {
                    BinOp::And(_) if has_let(&was) => {
                        for side in [&mut b.left, &mut b.right] {
                            if !has_let(side) {
                                let id = self.id(side.span(), &format!("clause dropped: {}", V::text(side)));
                                self.visit_expr_mut(side);
                                if let Some(id) = id {
                                    let on = Self::on(id);
                                    let c = (**side).clone();
                                    **side = parse_quote!((#on || #c));
                                }
                            } else {
                                self.visit_expr_mut(side);
                            }
                        }
                        return;
                    }
                    BinOp::And(_) | BinOp::Or(_) => {
                        if let Some(i) = self.id(sp, &format!("only right of: {}", V::text(&was))) {
                            alts.push((i, r.clone()));
                        }
                        if let Some(i) = self.id(sp, &format!("only left of: {}", V::text(&was))) {
                            alts.push((i, l.clone()));
                        }
                        if let Some(i) = self.id(sp, &format!("&& || swapped: {}", V::text(&was))) {
                            alts.push((
                                i,
                                if matches!(b.op, BinOp::And(_)) {
                                    parse_quote!((#l) || (#r))
                                } else {
                                    parse_quote!((#l) && (#r))
                                },
                            ));
                        }
                    }
                    BinOp::Lt(_) => {
                        if let Some(i) = self.id(sp, &format!("< as <=: {}", V::text(&was))) {
                            alts.push((i, parse_quote!((#l) <= (#r))));
                        }
                    }
                    BinOp::Le(_) => {
                        if let Some(i) = self.id(sp, &format!("<= as <: {}", V::text(&was))) {
                            alts.push((i, parse_quote!((#l) < (#r))));
                        }
                    }
                    BinOp::Gt(_) => {
                        if let Some(i) = self.id(sp, &format!("> as >=: {}", V::text(&was))) {
                            alts.push((i, parse_quote!((#l) >= (#r))));
                        }
                    }
                    BinOp::Ge(_) => {
                        if let Some(i) = self.id(sp, &format!(">= as >: {}", V::text(&was))) {
                            alts.push((i, parse_quote!((#l) > (#r))));
                        }
                    }
                    BinOp::Eq(_) => {
                        if let Some(i) = self.id(sp, &format!("== as !=: {}", V::text(&was))) {
                            alts.push((i, parse_quote!((#l) != (#r))));
                        }
                    }
                    BinOp::Ne(_) => {
                        if let Some(i) = self.id(sp, &format!("!= as ==: {}", V::text(&was))) {
                            alts.push((i, parse_quote!((#l) == (#r))));
                        }
                    }
                    BinOp::Add(_) => {
                        if let Some(i) = self.id(sp, &format!("+ as -: {}", V::text(&was))) {
                            alts.push((i, parse_quote!((#l) - (#r))));
                        }
                    }
                    BinOp::Sub(_) => {
                        if let Some(i) = self.id(sp, &format!("- as +: {}", V::text(&was))) {
                            alts.push((i, parse_quote!((#l) + (#r))));
                        }
                    }
                    BinOp::Mul(_) => {
                        if let Some(i) = self.id(sp, &format!("* left out: {}", V::text(&was))) {
                            alts.push((i, l.clone()));
                        }
                    }
                    BinOp::Div(_) => {
                        if let Some(i) = self.id(sp, &format!("/ left out: {}", V::text(&was))) {
                            alts.push((i, l.clone()));
                        }
                    }
                    _ => {}
                }
                visit_mut::visit_expr_binary_mut(self, b);
                if matches!(b.op, BinOp::AddAssign(_) | BinOp::SubAssign(_)) {
                    return;
                }
                *e = V::wrap(e.clone(), alts);
            }
            Expr::Unary(u) if matches!(u.op, UnOp::Not(_)) => {
                let inner = (*u.expr).clone();
                let id = self.id(sp, &format!("! left out: {}", V::text(&was)));
                self.visit_expr_mut(&mut u.expr);
                if let Some(i) = id {
                    *e = V::wrap(e.clone(), vec![(i, inner)]);
                }
            }
            Expr::Lit(l) => {
                let mut alts = vec![];
                match &l.lit {
                    Lit::Int(n) => {
                        if let Ok(k) = n.base10_parse::<u64>() {
                            let sfx = n.suffix();
                            let mk = |k: u64| -> Expr {
                                let x = syn::LitInt::new(&format!("{k}{sfx}"), Span::call_site());
                                parse_quote!(#x)
                            };
                            if let Some(i) = self.id(sp, &format!("{k} as {}", k + 1)) {
                                alts.push((i, mk(k + 1)));
                            }
                            if k > 0
                                && let Some(i) = self.id(sp, &format!("{k} as {}", k - 1))
                            {
                                alts.push((i, mk(k - 1)));
                            }
                        }
                    }
                    Lit::Float(f) => {
                        let x: f64 = f.base10_parse().unwrap();
                        let y = x * 1.07 + 0.013;
                        if let Some(i) = self.id(sp, &format!("{x} as {y}")) {
                            alts.push((i, parse_quote!(#y)));
                        }
                    }
                    Lit::Bool(b) => {
                        let v = !b.value;
                        if let Some(i) = self.id(sp, &format!("{} as {v}", b.value)) {
                            alts.push((i, parse_quote!(#v)));
                        }
                    }
                    Lit::Char(c) => {
                        if let Some(i) = self.id(sp, &format!("char {:?}", c.value())) {
                            alts.push((i, parse_quote!('\u{1}')));
                        }
                    }
                    Lit::Str(s) => {
                        let v = s.value();
                        if self.regex || s.token().to_string().starts_with('r') {
                            for r in regex_variants(&v) {
                                if let Some(i) = self.id(sp, &format!("regex {v:?} as {r:?}")) {
                                    alts.push((i, parse_quote!(#r)));
                                }
                            }
                        } else {
                            let r = if v.is_empty() {
                                "~".to_string()
                            } else {
                                let mut c = v.clone();
                                c.pop();
                                c
                            };
                            if let Some(i) = self.id(sp, &format!("text {v:?} as {r:?}")) {
                                alts.push((i, parse_quote!(#r)));
                            }
                        }
                    }
                    _ => {}
                }
                *e = V::wrap(e.clone(), alts);
            }
            Expr::Path(p) => {
                let segs: Vec<String> = p.path.segments.iter().map(|s| s.ident.to_string()).collect();
                if segs.len() >= 2 {
                    let (en, var) = (&segs[segs.len() - 2], &segs[segs.len() - 1]);
                    let known = self.enums.get(en).and_then(|es| es.iter().find(|vs| vs.contains(var))).cloned();
                    if let Some(vs) = known
                        && let Some(at) = vs.iter().position(|v| v == var)
                    {
                        let to = &vs[(at + 1) % vs.len()];
                        let mut q = p.clone();
                        q.path.segments.last_mut().unwrap().ident = Ident::new(to, Span::call_site());
                        if let Some(i) = self.id(sp, &format!("{en}::{var} as {to}")) {
                            *e = V::wrap(e.clone(), vec![(i, Expr::Path(q))]);
                        }
                    }
                }
            }
            Expr::Struct(s) => {
                for f in &mut s.fields {
                    let skip = matches!(&f.expr, Expr::Lit(_)) || last_seg(&f.expr) == "None";
                    let id = if skip { None } else { self.id(f.span(), &format!("field left out: {}", V::text(f))) };
                    self.visit_expr_mut(&mut f.expr);
                    if let Some(i) = id {
                        f.expr = V::wrap(f.expr.clone(), vec![(i, parse_quote!(Default::default()))]);
                        f.colon_token = Some(Default::default());
                    }
                }
                if let Some(r) = &mut s.rest {
                    self.visit_expr_mut(r);
                }
            }
            Expr::Call(c) => {
                let f = last_seg(&c.func);
                let mut alts = vec![];
                if f == "Some" && c.args.len() == 1 {
                    if let Some(i) = self.id(sp, &format!("None for: {}", V::text(&was))) {
                        alts.push((i, parse_quote!(None)));
                    }
                }
                if ["trim", "distinct"].contains(&f.as_str()) && c.args.len() == 1 {
                    let a = &c.args[0];
                    if let Some(i) = self.id(sp, &format!("{f} left out: {}", V::text(&was))) {
                        alts.push((
                            i,
                            if f == "trim" {
                                parse_quote!({ let t: &str = #a; t })
                            } else {
                                parse_quote!((#a).into_iter().collect())
                            },
                        ));
                    }
                }
                if ["lowercase", "capital", "uppercase"].contains(&f.as_str()) && c.args.len() == 1 {
                    let a = &c.args[0];
                    if let Some(i) = self.id(sp, &format!("{f} left out: {}", V::text(&was))) {
                        alts.push((i, parse_quote!((#a).to_string())));
                    }
                }
                if ["is_blank"].contains(&f.as_str()) && c.args.len() == 1 {
                    let a = &c.args[0];
                    if let Some(i) = self.id(sp, &format!("is_blank as is_empty: {}", V::text(&was))) {
                        alts.push((i, parse_quote!((#a).is_empty())));
                    }
                }
                let re = f == "new" && c.func.to_token_stream().to_string().contains("Regex");
                let old = self.regex;
                if re {
                    self.regex = true;
                }
                visit_mut::visit_expr_call_mut(self, c);
                self.regex = old;
                *e = V::wrap(e.clone(), alts);
            }
            Expr::MethodCall(m) => {
                let name = m.method.to_string();
                let mut alts = vec![];
                let swap = |to: &str| {
                    let mut q = m.clone();
                    q.method = Ident::new(to, Span::call_site());
                    Expr::MethodCall(q)
                };
                let to = match name.as_str() {
                    "any" => "all",
                    "all" => "any",
                    "min" => "max",
                    "max" => "min",
                    "first" => "last",
                    "last" => "first",
                    "starts_with" => "ends_with",
                    "ends_with" => "starts_with",
                    "is_some" => "is_none",
                    "is_none" => "is_some",
                    "split_first" => "split_last",
                    "find" => "rfind",
                    "position" => "rposition",
                    _ => "",
                };
                if !to.is_empty() {
                    let q = swap(to);
                    if let Some(i) = self.id(sp, &format!(".{name} as .{to}: {}", V::text(&was))) {
                        alts.push((i, q));
                    }
                }
                if name == "or_else" || name == "or" {
                    let r = (*m.receiver).clone();
                    if let Some(i) = self.id(sp, &format!(".{name} left out: {}", V::text(&was))) {
                        alts.push((i, r));
                    }
                }
                if ["filter", "retain", "take_while", "skip_while"].contains(&name.as_str()) && m.args.len() == 1 {
                    if let Expr::Closure(c) = &mut m.args[0] {
                        let id = self.id(c.span(), &format!(".{name} letting all through: {}", V::text(&c.body)));
                        self.visit_expr_mut(&mut c.body);
                        if let Some(i) = id {
                            let on = Self::on(i);
                            let b = (*c.body).clone();
                            c.body = parse_quote!((#on || #b));
                        }
                        self.visit_expr_mut(&mut m.receiver);
                    } else {
                        visit_mut::visit_expr_method_call_mut(self, m);
                    }
                } else if (name == "take" || name == "skip") && m.args.len() == 1 {
                    let id = self.id(sp, &format!(".{name} left out: {}", V::text(&was)));
                    visit_mut::visit_expr_method_call_mut(self, m);
                    if let Some(i) = id {
                        let on = Self::on(i);
                        let a = m.args[0].clone();
                        m.args[0] = if name == "take" {
                            parse_quote!((if #on { usize::MAX } else { #a }))
                        } else {
                            parse_quote!((if #on { 0 } else { #a }))
                        };
                    }
                } else if (name == "then" || name == "then_some") && !has_let(&m.receiver) {
                    let t = self.id(sp, &format!(".{name} always: {}", V::text(&was)));
                    visit_mut::visit_expr_method_call_mut(self, m);
                    if let Some(i) = t {
                        let on = Self::on(i);
                        let a = (*m.receiver).clone();
                        m.receiver = parse_quote!((#on || #a));
                    }
                } else {
                    visit_mut::visit_expr_method_call_mut(self, m);
                }
                *e = V::wrap(e.clone(), alts);
            }
            Expr::Macro(m) => {
                let name = m.mac.path.segments.last().unwrap().ident.to_string();
                if name == "matches" {
                    struct M(Expr, Pat, Option<Expr>);
                    impl parse::Parse for M {
                        fn parse(i: parse::ParseStream) -> Result<Self> {
                            let e = i.parse()?;
                            i.parse::<Token![,]>()?;
                            let p = Pat::parse_multi_with_leading_vert(i)?;
                            let g = if i.peek(Token![if]) {
                                i.parse::<Token![if]>()?;
                                Some(i.parse()?)
                            } else {
                                None
                            };
                            let _ = i.parse::<Option<Token![,]>>()?;
                            Ok(M(e, p, g))
                        }
                    }
                    if let Ok(M(x, p, g)) = m.mac.parse_body::<M>() {
                        let mut alts: Vec<(u32, Expr)> = vec![];
                        let gt = g.as_ref().map(|g| quote!(if #g));
                        if let Pat::Or(o) = &p {
                            for k in 0..o.cases.len() {
                                let mut q = o.clone();
                                let gone = q.cases[k].clone();
                                q.cases = o
                                    .cases
                                    .iter()
                                    .enumerate()
                                    .filter(|(j, _)| *j != k)
                                    .map(|(_, c)| c.clone())
                                    .collect();
                                if let Some(i) =
                                    self.id(gone.span(), &format!("matches! alternative dropped: {}", V::text(&gone)))
                                {
                                    alts.push((i, parse_quote!(matches!(#x, #q #gt))));
                                }
                            }
                        }
                        if let Some(i) = self.id(sp, &format!("matches! turned round: {}", V::text(&was))) {
                            alts.push((i, parse_quote!(!matches!(#x, #p #gt))));
                        }
                        if g.is_some()
                            && let Some(i) = self.id(sp, &format!("matches! guard dropped: {}", V::text(&was)))
                        {
                            alts.push((i, parse_quote!(matches!(#x, #p))));
                        }
                        let mut x2 = x.clone();
                        self.visit_expr_mut(&mut x2);
                        let inst: Expr = if let Some(g) = g {
                            let mut g2 = g.clone();
                            if !has_let(&g) {
                                self.visit_expr_mut(&mut g2);
                            }
                            parse_quote!(matches!(#x2, #p if #g2))
                        } else {
                            parse_quote!(matches!(#x2, #p))
                        };
                        *e = V::wrap(inst, alts);
                    }
                } else if name == "format" {
                    struct F(LitStr, Vec<Expr>);
                    impl parse::Parse for F {
                        fn parse(i: parse::ParseStream) -> Result<Self> {
                            let s = i.parse()?;
                            let mut v = vec![];
                            while i.peek(Token![,]) {
                                i.parse::<Token![,]>()?;
                                if i.is_empty() {
                                    break;
                                }
                                v.push(i.parse()?);
                            }
                            Ok(F(s, v))
                        }
                    }
                    if let Ok(F(s, args)) = m.mac.parse_body::<F>() {
                        let v = s.value();
                        let named = args.iter().any(|a| matches!(a, Expr::Assign(_)));
                        let mut alts: Vec<(u32, Expr)> = vec![];
                        // text at the front left out; text at the back left out
                        let mut c = v.clone();
                        let front = if v.starts_with("{") {
                            format!("~{v}")
                        } else {
                            c.remove(0);
                            c
                        };
                        let fl = LitStr::new(&front, Span::call_site());
                        if let Some(i) = self.id(sp, &format!("format {v:?} as {front:?}")) {
                            alts.push((i, parse_quote!(format!(#fl #(, #args)*))));
                        }
                        let mut a2 = args.clone();
                        if !named {
                            for a in &mut a2 {
                                self.visit_expr_mut(a);
                            }
                        }
                        *e = V::wrap(parse_quote!(format!(#s #(, #a2)*)), alts);
                    }
                } else if name == "vec" {
                    if let Ok(list) = m.mac.parse_body_with(punctuated::Punctuated::<Expr, Token![,]>::parse_terminated)
                    {
                        let mut v: Vec<Expr> = list.into_iter().collect();
                        for x in &mut v {
                            self.visit_expr_mut(x);
                        }
                        *e = parse_quote!(vec![#(#v),*]);
                    }
                }
            }
            _ => visit_mut::visit_expr_mut(self, e),
        }
    }
}

/// `instrument <crate source> <list> <skip> <table>`: every line of `list` is a file, where its copy goes, its name and
/// its line ranges; `skip` holds the mistakes that do not compile; `table` gets a line a mistake.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let list = std::fs::read_to_string(&a[2]).unwrap();
    let skip: HashSet<u32> =
        std::fs::read_to_string(&a[3]).unwrap_or_default().split_whitespace().map(|x| x.parse().unwrap()).collect();
    let mut enums = HashMap::from([("Ordering".to_string(), vec![vec!["Less".to_string(), "Greater".to_string()]])]);
    plain_enums(std::path::Path::new(&a[1]), &mut enums);
    let mut next = 0;
    let mut table = String::new();
    for l in list.lines() {
        let p: Vec<&str> = l.split('\t').collect();
        let mut f = parse_file(&std::fs::read_to_string(p[0]).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", p[0]));
        let range = |r: &str| r.split_once('-').map(|(x, y)| (x.parse().unwrap(), y.parse().unwrap())).unwrap();
        let mut v = V {
            next,
            file: p[2].to_string(),
            out: String::new(),
            lines: p[3].split(',').map(range).collect(),
            skip: skip.clone(),
            regex: false,
            in_static: false,
            enums: enums.clone(),
        };
        v.visit_file_mut(&mut f);
        next = v.next;
        table += &v.out;
        std::fs::write(p[1], prettyplease::unparse(&f)).unwrap();
    }
    std::fs::write(&a[4], table).unwrap();
    println!("{next}");
}

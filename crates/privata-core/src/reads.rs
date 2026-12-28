//! Resolve qualified accesses only when the receiver is a module in this scope.
use crate::{
    ast_utils::{dotted_name, lineno_at, names_from_target},
    bindings::{imports, Names},
    interfaces::Interfaces,
    models::Module,
};
use ruff_python_ast::{
    visitor::{walk_body, walk_expr, walk_stmt, Visitor},
    Comprehension, Expr, ExprContext, Parameters, Pattern, Stmt,
};
use std::collections::{HashMap, HashSet};
type Aliases = HashMap<String, String>;
#[derive(Default)]
struct Locals {
    names: Names,
    lexical: bool,
    globals: Names,
    nonlocals: Names,
}
impl<'a> Visitor<'a> for Locals {
    fn visit_stmt(&mut self, s: &'a Stmt) {
        match s {
            Stmt::AnnAssign(a) if a.value.is_none() && !self.lexical => return,
            Stmt::If(i) => {
                self.visit_expr(&i.test);
                return;
            }
            Stmt::Import(_) | Stmt::ImportFrom(_) => return,
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) => {
                self.names.extend(crate::exports::bound_names(s));
                return;
            }
            Stmt::Global(g) => self
                .globals
                .extend(g.names.iter().map(|n| n.id.to_string())),
            Stmt::Nonlocal(n) => self
                .nonlocals
                .extend(n.names.iter().map(|n| n.id.to_string())),
            Stmt::Try(t) => {
                for h in &t.handlers {
                    let ruff_python_ast::ExceptHandler::ExceptHandler(h) = h;
                    if let Some(n) = &h.name {
                        self.names.insert(n.id.to_string());
                    }
                }
            }
            _ => (),
        }
        walk_stmt(self, s);
    }
    fn visit_pattern(&mut self, p: &'a Pattern) {
        let name = match p {
            Pattern::MatchAs(a) => a.name.as_ref(),
            Pattern::MatchStar(a) => a.name.as_ref(),
            Pattern::MatchMapping(m) => m.rest.as_ref(),
            _ => None,
        };
        if let Some(n) = name {
            self.names.insert(n.id.to_string());
        }
        ruff_python_ast::visitor::walk_pattern(self, p);
    }
    fn visit_expr(&mut self, e: &'a Expr) {
        match e {
            Expr::Name(n) if n.ctx != ExprContext::Load => {
                self.names.insert(n.id.to_string());
            }
            Expr::Lambda(_) => (),
            _ => walk_expr(self, e),
        }
    }
    fn visit_comprehension(&mut self, c: &'a Comprehension) {
        self.visit_expr(&c.iter);
        for e in &c.ifs {
            self.visit_expr(e);
        }
    }
}
struct Reader<'a> {
    m: &'a Module,
    interfaces: &'a Interfaces,
    aliases: Aliases,
    globals: Aliases,
    closure: Option<Aliases>,
    found: HashSet<(String, String, u32)>,
    private: bool,
}
impl Reader<'_> {
    fn record(&mut self, module: String, name: String, offset: ruff_text_size::TextSize) {
        let line = lineno_at(self.m.line_index.as_ref().unwrap(), offset);
        if !self.m.ignored_lines.contains(&line) {
            self.found.insert((module, name, line));
        }
    }
    fn bind(&self, body: &[Stmt], mut aliases: Aliases, params: Option<&Parameters>) -> Aliases {
        let mut locals = Locals {
            lexical: params.is_some(),
            ..Default::default()
        };
        walk_body(&mut locals, body);
        for s in body {
            for (_, name, path) in imports(s, self.m) {
                let shadowed = matches!(s, Stmt::ImportFrom(_))
                    && path.rsplit_once('.').is_some_and(|(base, n)| {
                        self.interfaces.bindings.get(base).is_some_and(|b| {
                            b.defined.contains(n) || b.sources.get(n).is_some_and(|t| t != &path)
                        })
                    });
                if !shadowed && self.interfaces.known.contains(&path) {
                    aliases.insert(name, path);
                } else {
                    aliases.remove(&name);
                }
            }
        }
        if let Some(p) = params {
            locals
                .names
                .extend(p.iter().map(|p| p.name().id.to_string()));
        }
        for name in locals.names.difference(&locals.nonlocals) {
            aliases.remove(name);
        }
        for name in locals.globals {
            if let Some(path) = self.globals.get(&name) {
                aliases.insert(name, path.clone());
            }
        }
        aliases
    }
    fn scope(&mut self, body: &[Stmt], params: Option<&Parameters>, class: bool) {
        let base = self.closure.take();
        let outer = base.as_ref().unwrap_or(&self.aliases).clone();
        let inner = self.bind(body, outer.clone(), params);
        let saved = std::mem::replace(&mut self.aliases, inner);
        self.closure = class.then_some(outer);
        walk_body(self, body);
        self.aliases = saved;
        self.closure = base;
    }
    fn comprehension(&mut self, generators: &[Comprehension], elts: &[&Expr]) {
        let Some(first) = generators.first() else {
            return;
        };
        self.visit_expr(&first.iter);
        let saved = self.aliases.clone();
        if let Some(c) = &self.closure {
            self.aliases = c.clone();
        }
        for g in generators {
            for name in names_from_target(&g.target) {
                self.aliases.remove(&name);
            }
        }
        for (i, g) in generators.iter().enumerate() {
            if i > 0 {
                self.visit_expr(&g.iter);
            }
            for e in &g.ifs {
                self.visit_expr(e);
            }
        }
        for e in elts {
            self.visit_expr(e);
        }
        self.aliases = saved;
    }
}
impl<'a> Visitor<'a> for Reader<'_> {
    fn visit_stmt(&mut self, s: &'a Stmt) {
        match s {
            Stmt::FunctionDef(f) => {
                for d in &f.decorator_list {
                    self.visit_expr(&d.expression);
                }
                self.visit_parameters(&f.parameters);
                if let Some(e) = &f.returns {
                    self.visit_expr(e);
                }
                self.scope(&f.body, Some(&f.parameters), false);
            }
            Stmt::ClassDef(c) => {
                for d in &c.decorator_list {
                    self.visit_expr(&d.expression);
                }
                if let Some(args) = &c.arguments {
                    self.visit_arguments(args);
                }
                self.scope(&c.body, None, true);
            }
            Stmt::AnnAssign(a) if a.value.is_none() => {
                self.visit_expr(&a.annotation);
                match &*a.target {
                    Expr::Attribute(attr) => self.visit_expr(&attr.value),
                    Expr::Subscript(sub) => {
                        self.visit_expr(&sub.value);
                        self.visit_expr(&sub.slice);
                    }
                    _ => (),
                }
            }
            Stmt::If(i) => {
                self.visit_expr(&i.test);
                let saved = self.aliases.clone();
                self.aliases = self.bind(&i.body, saved.clone(), None);
                walk_body(self, &i.body);
                let mut merged = self.aliases.clone();
                for arm in &i.elif_else_clauses {
                    self.aliases = self.bind(&arm.body, saved.clone(), None);
                    if let Some(t) = &arm.test {
                        self.visit_expr(t);
                    }
                    walk_body(self, &arm.body);
                    merged.retain(|name, target| self.aliases.get(name) == Some(target));
                }
                self.aliases = merged;
            }
            Stmt::ImportFrom(_) if !self.private => {
                for (a, _, path) in imports(s, self.m) {
                    if let Some((base, name)) = path.rsplit_once('.') {
                        self.record(base.into(), name.into(), a.range.start());
                    }
                }
            }
            _ => walk_stmt(self, s),
        }
    }
    fn visit_expr(&mut self, e: &'a Expr) {
        match e {
            Expr::Attribute(a) if self.private || a.ctx == ExprContext::Load => {
                if let Some(path) = dotted_name(&a.value) {
                    let (root, suffix) = path.split_once('.').unwrap_or((&path, ""));
                    if let Some(base) = self.aliases.get(root) {
                        let target = if suffix.is_empty() {
                            base.clone()
                        } else {
                            format!("{base}.{suffix}")
                        };
                        let hidden = self.private
                            && (self.interfaces.shadowed.contains(&target)
                                || target
                                    .match_indices('.')
                                    .any(|(i, _)| self.interfaces.shadowed.contains(&target[..i])));
                        if !hidden && self.interfaces.known.contains(&target) {
                            self.record(target, a.attr.id.to_string(), a.range.start());
                        }
                    }
                }
            }
            Expr::Lambda(l) => {
                let saved = self.aliases.clone();
                if let Some(p) = &l.parameters {
                    self.visit_parameters(p);
                    for n in p {
                        self.aliases.remove(n.name().id.as_str());
                    }
                }
                self.visit_expr(&l.body);
                self.aliases = saved;
                return;
            }
            Expr::ListComp(c) => return self.comprehension(&c.generators, &[&c.elt]),
            Expr::SetComp(c) => return self.comprehension(&c.generators, &[&c.elt]),
            Expr::Generator(c) => return self.comprehension(&c.generators, &[&c.elt]),
            Expr::DictComp(c) => {
                return self.comprehension(
                    &c.generators,
                    &c.key
                        .as_deref()
                        .into_iter()
                        .chain([&*c.value])
                        .collect::<Vec<_>>(),
                )
            }
            _ => (),
        }
        walk_expr(self, e);
    }
}
pub fn reads(m: &Module, interfaces: &Interfaces, private: bool) -> HashSet<(String, String, u32)> {
    let Some(tree) = &m.tree else {
        return HashSet::new();
    };
    let mut r = Reader {
        m,
        interfaces,
        aliases: Aliases::new(),
        globals: Aliases::new(),
        closure: None,
        found: HashSet::new(),
        private,
    };
    r.aliases = r.bind(&tree.body, Aliases::new(), None);
    r.globals = r.aliases.clone();
    walk_body(&mut r, &tree.body);
    r.found
}

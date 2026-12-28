//! Names a module defines locally and the origins of imported names.
use crate::{
    ast_utils::{dotted_name, lineno_at, names_from_target},
    imports::resolve_import_source,
    models::Module,
};
use ruff_python_ast::{
    visitor::{walk_pattern, walk_stmt, Visitor},
    Alias, Expr, Pattern, Stmt,
};
use std::collections::{HashMap, HashSet};

pub type Names = HashSet<String>;
pub type Modules = HashMap<String, Module>;
pub fn prefixes<'a>(names: impl Iterator<Item = &'a String>) -> Names {
    let mut known = Names::new();
    for name in names {
        known.insert(name.clone());
        for (i, _) in name.match_indices('.') {
            known.insert(name[..i].into());
        }
    }
    known
}
pub fn imports<'a>(s: &'a Stmt, m: &Module) -> Vec<(&'a Alias, String, String)> {
    let (names, from) = match s {
        Stmt::Import(i) => (&i.names, None),
        Stmt::ImportFrom(i) => {
            let source = resolve_import_source(
                &m.package_parts,
                i.level,
                i.module.as_ref().map(|x| x.id.as_str()),
            );
            if source.as_deref() == Some("__future__") {
                return vec![];
            }
            (&i.names, Some(source.unwrap_or_default()))
        }
        _ => return vec![],
    };
    names
        .iter()
        .map(|a| {
            let name = a.name.id.as_str();
            let local = a
                .asname
                .as_ref()
                .map(|x| x.id.as_str())
                .unwrap_or_else(|| name.split('.').next().unwrap());
            let origin = match &from {
                Some(base) => format!("{base}.{name}"),
                None if a.asname.is_none() => local.into(),
                None => name.into(),
            };
            (a, local.into(), origin)
        })
        .collect()
}
#[derive(Default)]
pub struct Bindings {
    pub defined: Names,
    pub sources: HashMap<String, String>,
    pub explicit: HashSet<(String, u32)>,
    pub dynamic: bool,
}
struct Collector<'a> {
    module: &'a Module,
    result: Bindings,
    aliases: HashMap<String, String>,
    type_only: Names,
    typing: bool,
    nested: bool,
}
impl Collector<'_> {
    fn bind(&mut self, name: String) {
        if self.typing {
            self.type_only.insert(name);
            return;
        }
        if !self.nested {
            self.result.sources.remove(&name);
            self.aliases.remove(&name);
        }
        self.result.defined.insert(name);
    }
}
impl<'a> Visitor<'a> for Collector<'_> {
    fn visit_expr(&mut self, _: &'a Expr) {}
    fn visit_pattern(&mut self, p: &'a Pattern) {
        if let Pattern::MatchAs(a) = p {
            if let Some(n) = &a.name {
                self.bind(n.id.to_string());
            }
        }
        walk_pattern(self, p);
    }
    fn visit_stmt(&mut self, s: &'a Stmt) {
        if matches!(s, Stmt::Import(_) | Stmt::ImportFrom(_)) {
            if self.typing {
                return;
            }
            for (a, name, path) in imports(s, self.module) {
                if !self.nested {
                    self.result.defined.remove(&name);
                    self.aliases.remove(&name);
                }
                let line = lineno_at(self.module.line_index.as_ref().unwrap(), a.range.start());
                if a.asname.as_ref().is_some_and(|n| n.id == a.name.id)
                    && !self.module.ignored_lines.contains(&line)
                {
                    self.result.explicit.insert((name.clone(), line));
                }
                self.result.sources.insert(name, path);
            }
            return;
        }
        if let Stmt::AnnAssign(a) = s {
            if a.value.is_none() {
                return;
            }
        }
        if let Stmt::Assign(a) = s {
            if let Expr::Name(n) = &*a.value {
                if a.targets.len() == 1 && matches!(&a.targets[0],Expr::Name(t) if t.id==n.id) {
                    return;
                }
            }
        }
        if let Stmt::AugAssign(a) = s {
            for name in names_from_target(&a.target) {
                self.bind(name)
            }
        }
        for name in crate::exports::bound_names(s) {
            self.bind(name)
        }
        match s {
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) => return,
            Stmt::For(f) => {
                for n in names_from_target(&f.target) {
                    self.bind(n)
                }
            }
            Stmt::With(w) => {
                for i in &w.items {
                    if let Some(t) = &i.optional_vars {
                        for n in names_from_target(t) {
                            self.bind(n)
                        }
                    }
                }
            }
            Stmt::Try(t) => {
                for h in &t.handlers {
                    let ruff_python_ast::ExceptHandler::ExceptHandler(h) = h;
                    if let Some(n) = &h.name {
                        self.bind(n.id.to_string())
                    }
                }
            }
            _ => (),
        }
        if !self.typing {
            let value = match s {
                Stmt::Assign(a) => Some(&*a.value),
                Stmt::AnnAssign(a) => a.value.as_deref(),
                _ => None,
            };
            if let Some(alias) = value.and_then(dotted_name) {
                for n in crate::exports::bound_names(s) {
                    self.aliases.insert(n, alias.clone());
                }
            }
        }
        let old = self.nested;
        self.nested = true;
        if let Stmt::If(i) = s {
            let typing = self.typing;
            let guard = crate::exports::type_guard(&i.test);
            self.typing |= guard == Some(true);
            for node in &i.body {
                self.visit_stmt(node)
            }
            self.typing = typing || guard == Some(false);
            for c in &i.elif_else_clauses {
                for node in &c.body {
                    self.visit_stmt(node)
                }
            }
            self.typing = typing;
        } else {
            walk_stmt(self, s)
        }
        self.nested = old;
    }
}
pub fn bindings(m: &Module, known: &Names, shadowed: &Names) -> Bindings {
    let Some(tree) = &m.tree else {
        return Bindings::default();
    };
    let mut c = Collector {
        module: m,
        result: Bindings::default(),
        aliases: HashMap::new(),
        type_only: Names::new(),
        typing: false,
        nested: false,
    };
    for s in &tree.body {
        c.visit_stmt(s)
    }
    let mut result = c.result;
    result.dynamic = crate::exports::has_getattr(&tree.body);
    loop {
        let mut changed = false;
        c.aliases.retain(|local, path| {
            let (head, tail) = path.split_once('.').unwrap_or((path, ""));
            let Some(base) = result.sources.get(head) else {
                return true;
            };
            let target = if tail.is_empty() {
                base.clone()
            } else {
                let parent = tail
                    .rsplit_once('.')
                    .map_or_else(|| base.clone(), |(prefix, _)| format!("{base}.{prefix}"));
                if !known.contains(&parent) || shadowed.contains(base) {
                    return true;
                }
                format!("{base}.{tail}")
            };
            result.sources.insert(local.clone(), target);
            result.defined.remove(local);
            changed = true;
            false
        });
        if !changed {
            break;
        }
    }
    result.defined.extend(
        c.type_only
            .into_iter()
            .filter(|n| !result.sources.contains_key(n)),
    );
    result
}

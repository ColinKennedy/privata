//! Check Tach declarations and follow explicit re-exports to their source.
use crate::{
    ast_utils::lineno_at,
    bindings::{bindings, prefixes, Bindings, Modules, Names},
    config::Config,
    models::UnparsableModule,
};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    path::{Path, PathBuf},
};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub module: String,
    pub path: PathBuf,
    pub name: String,
    pub kind: &'static str,
    pub lineno: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Indirect {
    pub module: String,
    pub name: String,
    pub path: PathBuf,
    pub imported_by: String,
    pub imported_by_path: PathBuf,
    pub lineno: u32,
    pub defined_in: Option<String>,
}
#[derive(Default)]
pub struct Interfaces {
    pub known: Names,
    pub shadowed: Names,
    pub bindings: HashMap<String, Bindings>,
}
impl Interfaces {
    #[must_use]
    pub fn new(modules: &Modules) -> Self {
        let known = prefixes(modules.keys());
        let mut parents = HashMap::new();
        let mut shadowed = Names::new();
        for path in &known {
            let Some((parent, n)) = path.rsplit_once('.') else {
                continue;
            };
            let Some(m) = modules.get(parent) else {
                continue;
            };
            let b = parents
                .entry(parent)
                .or_insert_with(|| bindings(m, &known, &Names::new()));
            if b.defined.contains(n) || b.sources.get(n).is_some_and(|p| p != path) {
                shadowed.insert(path.clone());
            }
        }
        let bindings = modules
            .iter()
            .map(|(k, m)| (k.clone(), bindings(m, &known, &shadowed)))
            .collect();
        Self {
            known,
            shadowed,
            bindings,
        }
    }
    #[must_use]
    pub fn tach(&self, root: &Path, errors: &[UnparsableModule]) -> Vec<Issue> {
        let broken: Names = errors.iter().map(|m| m.module.clone()).collect();
        let unknown = prefixes(broken.iter());
        let mut missing = BTreeSet::new();
        for (source, exposed) in crate::entrypoints::literal_interfaces(root) {
            if broken.contains(&source) {
                continue;
            }
            if !self.known.contains(&source) && !unknown.contains(&source) {
                missing.insert(("missing_module", source, String::new()));
                continue;
            }
            let full = format!("{source}.{exposed}");
            if exposed.is_empty() || self.known.contains(&full) || unknown.contains(&full) {
                continue;
            }
            let Some((module, name)) = full.rsplit_once('.') else {
                continue;
            };
            if broken.contains(module) {
                continue;
            }
            if !self.known.contains(module) {
                if !unknown.contains(module) {
                    missing.insert(("missing_module", module.into(), String::new()));
                }
            } else if !self.bindings.get(module).is_some_and(|b| {
                b.dynamic
                    || b.sources.contains_key("*")
                    || b.sources.contains_key(name)
                    || b.defined.contains(name)
            }) {
                missing.insert(("missing_symbol", module.into(), name.into()));
            }
        }
        missing
            .into_iter()
            .map(|(kind, module, name)| Issue {
                kind,
                module,
                name,
                path: root.join("tach.toml"),
                lineno: 0,
            })
            .collect()
    }
    #[must_use]
    pub fn reexports(
        &self,
        root: &Path,
        modules: &Modules,
        errors: &[UnparsableModule],
        config: &Config,
        strict: bool,
    ) -> Vec<Issue> {
        let mut issues = vec![];
        let path = root.join("pyproject.toml");
        for k in config.allow.keys() {
            if !modules.contains_key(k) && !errors.iter().any(|m| &m.module == k) {
                issues.push(Issue {
                    module: k.clone(),
                    path: path.clone(),
                    name: String::new(),
                    kind: "unknown_allowlist_module",
                    lineno: 0,
                });
            }
        }
        for (k, m) in modules {
            if config.generated.contains(&m.path) {
                continue;
            }
            let b = &self.bindings[k];
            let mut add = |name: &str, kind, lineno| {
                issues.push(Issue {
                    module: k.clone(),
                    path: if lineno == 0 {
                        path.clone()
                    } else {
                        m.path.clone()
                    },
                    name: name.into(),
                    kind,
                    lineno,
                });
            };
            let all: HashSet<_> = m
                .exports
                .iter()
                .filter(|n| {
                    !b.defined.contains(*n)
                        && (b.sources.contains_key(*n) || b.sources.contains_key("*"))
                })
                .collect();
            let empty = Names::new();
            let allowed = match config.allow.get(k) {
                Some(None) => {
                    if all.is_empty() && b.explicit.is_empty() {
                        add("", "stale_allowlist_module", 0);
                    }
                    continue;
                }
                Some(Some(names)) => {
                    if names.is_empty() {
                        add("", "stale_allowlist_module", 0);
                    }
                    for n in names {
                        if !all.contains(n) && !b.explicit.iter().any(|(name, _)| n == name) {
                            add(n, "stale_allowlist", 0);
                        }
                    }
                    names
                }
                None => &empty,
            };
            for (name, line) in &b.explicit {
                if !allowed.contains(name) {
                    add(name, "self_reexport", *line);
                }
            }
            if !all.is_empty() {
                let (Some(tree), Some(index)) = (&m.tree, &m.line_index) else {
                    continue;
                };
                let decl = crate::declaration::declaration(tree, strict);
                let line = lineno_at(index, decl.offset.unwrap_or_default());
                for name in all {
                    if !allowed.contains(name) {
                        add(name, "all_reexport", line);
                    }
                }
            }
        }
        issues.sort_by(|a, b| {
            (&a.path, a.lineno, &a.module, a.kind, &a.name)
                .cmp(&(&b.path, b.lineno, &b.module, b.kind, &b.name))
        });
        issues
    }
    fn origin(&self, module: &str, name: &str) -> Option<String> {
        let mut seen = Names::new();
        let mut path = self.bindings.get(module)?.sources.get(name)?;
        while seen.insert(path.clone()) {
            let (target, n) = path.rsplit_once('.')?;
            let b = self.bindings.get(target)?;
            if target != module && b.defined.contains(n) {
                return Some(target.into());
            }
            path = b.sources.get(n)?;
        }
        None
    }
    #[must_use]
    pub fn indirect(&self, modules: &Modules) -> Vec<Indirect> {
        let mut issues = vec![];
        for m in modules.values() {
            for (module, name, lineno) in crate::reads::reads(m, self, false) {
                let Some(b) = self.bindings.get(&module) else {
                    continue;
                };
                let names = if name == "*" {
                    modules[&module].exports.clone()
                } else {
                    HashSet::from([name])
                };
                for name in names {
                    let full = format!("{module}.{name}");
                    if matches!(
                        name.as_str(),
                        "__all__"
                            | "__annotations__"
                            | "__builtins__"
                            | "__cached__"
                            | "__dict__"
                            | "__doc__"
                            | "__file__"
                            | "__loader__"
                            | "__name__"
                            | "__package__"
                            | "__path__"
                            | "__spec__"
                    ) || b.defined.contains(&name)
                        || self.known.contains(&full)
                            && b.sources.get(&name).is_none_or(|s| s == &full)
                        || b.dynamic && !b.sources.contains_key(&name)
                    {
                        continue;
                    }
                    issues.push(Indirect {
                        defined_in: self.origin(&module, &name),
                        path: modules[&module].path.clone(),
                        module: module.clone(),
                        name,
                        imported_by: m.name.clone(),
                        imported_by_path: m.path.clone(),
                        lineno,
                    });
                }
            }
        }
        issues.sort_by(|a, b| {
            (&a.imported_by_path, a.lineno, &a.module, &a.name).cmp(&(
                &b.imported_by_path,
                b.lineno,
                &b.module,
                &b.name,
            ))
        });
        issues.dedup();
        issues
    }
}

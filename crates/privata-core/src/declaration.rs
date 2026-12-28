//! Classify module-level writes to __all__ without descending into local scopes.
use crate::ast_utils::string_literal_set;
use ruff_python_ast::{
    visitor::{walk_stmt, Visitor},
    Expr, ModModule, Stmt,
};
use ruff_text_size::{Ranged, TextSize};
use std::collections::HashSet;

#[derive(Default)]
pub(crate) struct Declaration {
    pub names: Option<HashSet<String>>,
    pub offset: Option<TextSize>,
}

fn targets_all(e: &Expr) -> bool {
    match e {
        Expr::Name(n) => n.id == "__all__",
        Expr::Subscript(s) => targets_all(&s.value),
        Expr::Starred(s) => targets_all(&s.value),
        Expr::Attribute(a) => targets_all(&a.value),
        Expr::List(l) => l.elts.iter().any(targets_all),
        Expr::Tuple(t) => t.elts.iter().any(targets_all),
        _ => false,
    }
}
fn mutates_all(e: &Expr) -> bool {
    let Expr::Call(c) = e else { return false };
    matches!(&*c.func,Expr::Attribute(a) if targets_all(&a.value) && matches!(a.attr.id.as_str(),
    "add"|"append"|"clear"|"difference_update"|"discard"|"extend"|"insert"|"intersection_update"|"pop"|"remove"|"reverse"|"sort"|"symmetric_difference_update"|"update"))
}
#[derive(Default)]
struct Writes {
    decl: Declaration,
    annotation: Option<TextSize>,
    nested: bool,
    strict: bool,
}
impl<'a> Visitor<'a> for Writes {
    fn visit_stmt(&mut self, s: &'a Stmt) {
        if self.decl.offset.is_some() && (!self.strict || self.decl.names.is_none()) {
            return;
        }
        let direct = |e: &Expr| matches!(e, Expr::Name(n) if n.id=="__all__");
        let import =
            |a: &ruff_python_ast::Alias| a.asname.as_ref().unwrap_or(&a.name).id == "__all__";
        let value = match s {
            Stmt::Assign(a) if a.targets.iter().any(direct) => {
                if self.strict && a.targets.iter().filter(|t| targets_all(t)).count() != 1 {
                    None
                } else {
                    Some(&*a.value)
                }
            }
            Stmt::AnnAssign(a) if direct(&a.target) => {
                if a.value.is_none() {
                    self.annotation.get_or_insert(s.start());
                    return;
                }
                a.value.as_deref()
            }
            _ if !self.strict => return,
            Stmt::Assign(a) if a.targets.iter().any(targets_all) => None,
            Stmt::AnnAssign(a) if targets_all(&a.target) => None,
            Stmt::AugAssign(a) if targets_all(&a.target) => None,
            Stmt::Delete(d) if d.targets.iter().any(targets_all) => None,
            Stmt::Expr(e) if mutates_all(&e.value) => None,
            Stmt::Import(i) if i.names.iter().any(import) => None,
            Stmt::ImportFrom(i) if i.names.iter().any(import) => None,
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) => return,
            _ => {
                let outer = self.nested;
                self.nested = true;
                walk_stmt(self, s);
                self.nested = outer;
                return;
            }
        };
        self.decl.names = value
            .filter(|v| {
                !self.strict
                    || (!self.nested && self.decl.offset.is_none() && !matches!(v, Expr::Set(_)))
            })
            .and_then(string_literal_set);
        self.decl.offset = Some(s.start());
    }
    fn visit_expr(&mut self, _: &'a Expr) {}
}
pub(crate) fn declaration(tree: &ModModule, strict: bool) -> Declaration {
    let mut writes = Writes {
        strict,
        ..Default::default()
    };
    for s in &tree.body {
        writes.visit_stmt(s)
    }
    if strict && writes.decl.offset.is_none() {
        writes.decl.offset = writes.annotation
    }
    writes.decl
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_rejects_mutation_but_ignores_function_scope() {
        let tree = ruff_python_parser::parse_module(
            "__all__: list[str] = ['x']\ndef f(): __all__ = []\nif cond: __all__.append('y')",
        )
        .unwrap()
        .into_syntax();
        assert!(declaration(&tree, false).names.unwrap().contains("x"));
        assert!(declaration(&tree, true).names.is_none());
    }
}

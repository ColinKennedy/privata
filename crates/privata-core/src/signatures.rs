//! Follow references in annotations without treating function bodies as API.
use crate::{
    ast_utils::dotted_name,
    bindings::{imports, Modules, Names},
    exports::bound_names,
};
use ruff_python_ast::{Expr, Operator, Stmt, TypeParam, TypeParams};
use std::collections::{HashMap, HashSet};
type Symbols = HashSet<(String, String)>;
#[derive(Default)]
struct Types {
    aliases: HashMap<String, String>,
    dictionaries: Names,
}
impl Types {
    fn type_expr(&self, e: &Expr, literal: bool) -> bool {
        match e {
            Expr::Name(_)
            | Expr::StringLiteral(_)
            | Expr::NoneLiteral(_)
            | Expr::EllipsisLiteral(_) => true,
            Expr::Attribute(a) => self.type_expr(&a.value, false),
            Expr::Starred(a) => self.type_expr(&a.value, false),
            Expr::Subscript(a) => {
                let k = self.kind(&a.value);
                if k == "Annotated" {
                    if let Expr::Tuple(t) = &*a.slice {
                        return t.elts.first().is_some_and(|e| self.type_expr(e, false));
                    }
                }
                self.type_expr(&a.value, false) && self.type_expr(&a.slice, k == "Literal")
            }
            Expr::BinOp(a) => {
                a.op == Operator::BitOr
                    && self.type_expr(&a.left, false)
                    && self.type_expr(&a.right, false)
            }
            Expr::List(l) => l.elts.iter().all(|v| self.type_expr(v, literal)),
            Expr::Tuple(t) => t.elts.iter().all(|v| self.type_expr(v, literal)),
            Expr::NumberLiteral(_) | Expr::BooleanLiteral(_) | Expr::UnaryOp(_) => literal,
            _ => false,
        }
    }
    fn alias_is_type(
        &self,
        value: &Expr,
        refs: &Names,
        defs: &HashMap<String, Vec<&Stmt>>,
    ) -> bool {
        if !self.type_expr(value, false) {
            return false;
        }
        let mut todo: Vec<_> = refs.iter().cloned().collect();
        let mut seen = Names::new();
        while let Some(name) = todo.pop() {
            if !seen.insert(name.clone()) {
                continue;
            }
            for s in defs.get(&name).into_iter().flatten() {
                match s {
                    Stmt::ClassDef(_) | Stmt::TypeAlias(_) => (),
                    Stmt::AnnAssign(a) if self.kind(&a.annotation) == "TypeAlias" => (),
                    Stmt::Assign(a) if self.type_factory(&a.value) => (),
                    Stmt::Assign(a)
                        if matches!(
                            &*a.value,
                            Expr::Name(_) | Expr::BinOp(_) | Expr::Subscript(_)
                        ) && self.type_expr(&a.value, false) =>
                    {
                        todo.extend(self.refs(s, true));
                    }
                    _ => return false,
                }
            }
        }
        true
    }
    fn type_factory(&self, value: &Expr) -> bool {
        let Expr::Call(call) = value else {
            return false;
        };
        matches!(
            self.kind(&call.func).as_str(),
            "TypedDict"
                | "NamedTuple"
                | "TypeVar"
                | "ParamSpec"
                | "TypeVarTuple"
                | "NewType"
                | "ForwardRef"
        )
    }

    fn kind(&self, e: &Expr) -> String {
        let path = dotted_name(e).unwrap_or_default();
        let (head, tail) = path.split_once('.').unwrap_or((&path, ""));
        let head = self.aliases.get(head).map_or(head, String::as_str);
        if tail.is_empty() {
            head.into()
        } else if matches!(head, "typing" | "typing_extensions") {
            tail.into()
        } else {
            String::new()
        }
    }
    fn names(&self, e: &Expr, out: &mut Names, depth: u8) {
        match e {
            Expr::Name(n) => {
                out.insert(n.id.to_string());
            }
            Expr::StringLiteral(s) if depth > 0 => {
                if let Ok(p) = ruff_python_parser::parse_expression(s.value.to_str()) {
                    self.names(&p.syntax().body, out, depth - 1);
                }
            }
            Expr::Attribute(a) => self.names(&a.value, out, depth),
            Expr::Starred(a) => self.names(&a.value, out, depth),
            Expr::BinOp(a) if a.op == Operator::BitOr => {
                self.names(&a.left, out, depth);
                self.names(&a.right, out, depth);
            }
            Expr::Subscript(a) => {
                self.names(&a.value, out, depth);
                let kind = self.kind(&a.value);
                if kind == "Annotated" {
                    if let Expr::Tuple(t) = &*a.slice {
                        if let Some(first) = t.elts.first() {
                            self.names(first, out, depth);
                            return;
                        }
                    }
                }
                self.names(&a.slice, out, if kind == "Literal" { 0 } else { depth });
            }
            Expr::Tuple(t) => {
                for v in &t.elts {
                    self.names(v, out, depth);
                }
            }
            Expr::List(t) => {
                for v in &t.elts {
                    self.names(v, out, depth);
                }
            }
            _ => (),
        }
    }
    fn constructor(&self, c: &ruff_python_ast::ExprCall, out: &mut Names) {
        let kind = self.kind(&c.func);
        let args = &c.arguments.args;
        let mut add = |e: &Expr| self.names(e, out, 2);
        match kind.as_str() {
            "NewType" | "TypeVar" => {
                for a in args.iter().skip(1) {
                    add(a);
                }
            }
            "ForwardRef" => {
                if let Some(e) = args.first() {
                    add(e);
                }
            }
            "TypedDict" | "NamedTuple" => {
                if let Some(fields) = args.get(1) {
                    let pairs = match fields {
                        Expr::Dict(d) => {
                            for i in &d.items {
                                add(&i.value);
                            }
                            &[][..]
                        }
                        Expr::List(l) => &l.elts,
                        Expr::Tuple(t) => &t.elts,
                        _ => &[][..],
                    };
                    for p in pairs {
                        if let Expr::Tuple(t) = p {
                            if let Some(v) = t.elts.get(1) {
                                add(v);
                            }
                        }
                    }
                }
            }
            "ParamSpec" | "TypeVarTuple" => (),
            _ => return,
        }
        for kw in &c.arguments.keywords {
            let Some(k) = &kw.arg else { continue };
            if match kind.as_str() {
                "TypedDict" => !matches!(k.id.as_str(), "total" | "closed"),
                "NamedTuple" => true,
                "TypeVar" => matches!(k.id.as_str(), "bound" | "default"),
                "NewType" => k.id == "tp",
                "ForwardRef" => k.id == "arg",
                _ => k.id == "default",
            } {
                add(&kw.value);
            }
        }
    }
    fn refs(&self, s: &Stmt, as_type: bool) -> Names {
        let mut out = Names::new();
        let params: Option<&TypeParams> = match s {
            Stmt::FunctionDef(f) => {
                for a in f
                    .parameters
                    .iter()
                    .filter_map(ruff_python_ast::AnyParameterRef::annotation)
                    .chain(f.returns.as_deref())
                {
                    self.names(a, &mut out, 2);
                }
                f.type_params.as_deref()
            }
            Stmt::ClassDef(c) => {
                if let Some(args) = &c.arguments {
                    for b in &args.args {
                        self.names(b, &mut out, 2);
                    }
                }
                for item in &c.body {
                    match item {
                        Stmt::AnnAssign(a) if matches!(&*a.target,Expr::Name(n) if !n.id.starts_with('_')||self.dictionaries.contains(c.name.id.as_str())) =>
                        {
                            self.names(&a.annotation, &mut out, 2);
                        }
                        Stmt::FunctionDef(f)
                            if !f.name.id.starts_with('_')
                                || f.name.id.starts_with("__") && f.name.id.ends_with("__") =>
                        {
                            out.extend(self.refs(item, true));
                        }
                        _ => (),
                    }
                }
                c.type_params.as_deref()
            }
            Stmt::TypeAlias(t) => {
                self.names(&t.value, &mut out, 2);
                t.type_params.as_deref()
            }
            Stmt::AnnAssign(a) => {
                self.names(&a.annotation, &mut out, 2);
                if let Some(v) = &a.value {
                    if out.iter().any(|n| {
                        n == "TypeAlias" || self.aliases.get(n).is_some_and(|a| a == "TypeAlias")
                    }) || self.kind(&a.annotation) == "TypeAlias"
                    {
                        self.names(v, &mut out, 2);
                    }
                }
                None
            }
            Stmt::Assign(a) => {
                match &*a.value {
                    Expr::Call(c) => self.constructor(c, &mut out),
                    Expr::Subscript(_) | Expr::BinOp(_) => self.names(&a.value, &mut out, 2),
                    Expr::Name(_) if as_type => self.names(&a.value, &mut out, 2),
                    _ => (),
                }
                None
            }
            _ => None,
        };
        if let Some(p) = params {
            for t in &p.type_params {
                if let TypeParam::TypeVar(v) = t {
                    if let Some(b) = &v.bound {
                        self.names(b, &mut out, 2);
                    }
                }
                if let Some(d) = t.default() {
                    self.names(d, &mut out, 2);
                }
            }
            for t in &p.type_params {
                out.remove(t.name().id.as_str());
            }
        }
        out
    }
}
#[must_use]
pub fn reachable(modules: &Modules, used: &Symbols, exempt: bool) -> Symbols {
    let mut reached = Symbols::new();
    for (module, m) in modules {
        let Some(tree) = &m.tree else { continue };
        let mut types = Types::default();
        let mut defs: HashMap<String, Vec<&Stmt>> = HashMap::new();
        for s in &tree.body {
            if matches!(s, Stmt::Import(_) | Stmt::ImportFrom(_)) {
                for (_, local, path) in imports(s, m) {
                    let (base, name) = path.split_once('.').unwrap_or((&path, &path));
                    if matches!(base, "typing" | "typing_extensions") {
                        types.aliases.insert(local, name.to_owned());
                    }
                }
                continue;
            }
            if let Stmt::ClassDef(c) = s {
                if c.arguments.as_ref().is_some_and(|args| {
                    args.args.iter().any(|e| {
                        let base = match e {
                            Expr::Subscript(a) => &*a.value,
                            _ => e,
                        };
                        let k = types.kind(base);
                        k == "TypedDict" || types.dictionaries.contains(&k)
                    })
                }) {
                    types.dictionaries.insert(c.name.id.to_string());
                }
            }
            for n in bound_names(s) {
                defs.entry(n).or_default().push(s);
            }
        }
        let candidates: HashSet<_> = m.symbols.iter().map(|s| s.name.as_str()).collect();
        let mut pending: Vec<_> = defs
            .keys()
            .filter(|n| {
                !n.starts_with('_')
                    && n.as_str() != "logger"
                    && (used.contains(&(module.clone(), (*n).clone()))
                        || exempt && !candidates.contains(n.as_str()))
            })
            .map(|n| (n.clone(), false))
            .collect();
        let mut seen = HashSet::new();
        while let Some((name, as_type)) = pending.pop() {
            if !seen.insert((name.clone(), as_type)) {
                continue;
            }
            let Some(nodes) = defs.get(&name) else {
                continue;
            };
            if !name.starts_with('_') {
                reached.insert((module.clone(), name));
            }
            for node in nodes {
                let refs = types.refs(node, as_type);
                if !as_type {
                    if let Stmt::Assign(a) = node {
                        if matches!(&*a.value, Expr::Subscript(_) | Expr::BinOp(_))
                            && !types.alias_is_type(&a.value, &refs, &defs)
                        {
                            continue;
                        }
                    }
                }
                pending.extend(refs.into_iter().map(|n| (n, true)));
            }
        }
    }
    reached
}

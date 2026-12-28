//! Opaque snapshots keep the parsed Rust tree available to Python collectors.
use super::{
    ExportIssue, Method, ModuleCollision, PrivateModuleImport, PrivateSymbolImport, Symbol,
};
use privata_core::{imports, methods, models, modules};
use pyo3::prelude::*;
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};
type Symbols = HashSet<(String, String)>;
type Modules = HashMap<String, Module>;

#[pyclass(frozen)]
#[derive(Clone)]
struct Module(models::Module);
#[pymethods]
impl Module {
    #[new]
    #[pyo3(signature=(name,path,package_parts,*,tree=None))]
    fn new(
        name: String,
        path: PathBuf,
        package_parts: Vec<String>,
        tree: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        if tree.is_some() {
            return Err(pyo3::exceptions::PyTypeError::new_err(
                "Use collect_modules to parse source files",
            ));
        }
        Ok(Self(models::Module::new(name, path, package_parts)))
    }
    #[getter]
    fn name(&self) -> String {
        self.0.name.clone()
    }
    #[getter]
    fn path(&self) -> PathBuf {
        self.0.path.clone()
    }
    #[getter]
    fn package_parts(&self) -> Vec<String> {
        self.0.package_parts.clone()
    }
    #[getter]
    fn exports(&self) -> HashSet<String> {
        self.0.exports.clone()
    }
    #[getter]
    fn ignored_lines(&self) -> HashSet<u32> {
        self.0.ignored_lines.clone()
    }
    #[getter]
    fn symbols(&self) -> Vec<Symbol> {
        self.0.symbols.iter().map(Into::into).collect()
    }
    #[getter]
    fn private_symbols(&self) -> Vec<Symbol> {
        self.0.private_symbols.iter().map(Into::into).collect()
    }
}
fn inner(modules: Modules) -> HashMap<String, models::Module> {
    modules.into_iter().map(|(name, m)| (name, m.0)).collect()
}
#[pyfunction]
fn collect_modules(source_roots: &Bound<'_, PyAny>) -> PyResult<Modules> {
    let source_roots = source_roots.extract::<Vec<PathBuf>>()?;
    Ok(modules::collect_modules(&source_roots)
        .into_iter()
        .map(|(name, m)| (name, Module(m)))
        .collect())
}
#[pyfunction]
fn collect_module_collisions(source_roots: &Bound<'_, PyAny>) -> PyResult<Vec<ModuleCollision>> {
    let source_roots = source_roots.extract::<Vec<PathBuf>>()?;
    Ok(modules::collect_module_collisions(&source_roots)
        .iter()
        .map(Into::into)
        .collect())
}
#[pyfunction]
fn collect_private_symbol_imports(modules: Modules) -> Vec<PrivateSymbolImport> {
    imports::collect_private_symbol_imports(&inner(modules))
        .iter()
        .map(Into::into)
        .collect()
}
#[pyfunction]
fn collect_private_module_imports(modules: Modules) -> Vec<PrivateModuleImport> {
    imports::collect_private_module_imports(&inner(modules))
        .iter()
        .map(Into::into)
        .collect()
}
#[pyfunction(signature=(modules,*,consumers=None))]
fn find_cross_imports(modules: Modules, consumers: Option<Modules>) -> Symbols {
    imports::find_cross_imports(&inner(modules), consumers.map(inner).as_ref())
}
#[pyfunction(signature=(modules,*,public_interface=None,test_references=None,require_all=false))]
fn collect_method_candidates(
    modules: Modules,
    public_interface: Option<&Bound<'_, PyAny>>,
    test_references: Option<&Bound<'_, PyAny>>,
    require_all: bool,
) -> PyResult<Vec<Method>> {
    let public_interface = public_interface
        .map(PyAnyMethods::extract::<Symbols>)
        .transpose()?;
    let test_references = test_references
        .map(PyAnyMethods::extract::<HashMap<String, HashSet<String>>>)
        .transpose()?;
    let mut data = inner(modules);
    if require_all {
        for m in data.values_mut() {
            if !m.path.ends_with("__init__.py") {
                m.exports.clear();
            }
        }
    }
    Ok(methods::collect_method_candidates(
        &data,
        public_interface.as_ref(),
        test_references.as_ref(),
    )
    .iter()
    .map(Into::into)
    .collect())
}
#[pyfunction]
fn collect_reexports(modules: Modules) -> Symbols {
    methods::collect_reexports(&inner(modules))
}
#[pyfunction]
fn referenced_names_by_module(
    module: &Module,
    known_modules: Modules,
) -> HashMap<String, HashSet<String>> {
    methods::referenced_names_by_module(&module.0, &inner(known_modules))
}
#[pyfunction(signature=(modules,*,require_all=false))]
fn collect_export_issues(modules: Modules, require_all: bool) -> Vec<ExportIssue> {
    privata_core::exports::export_issues(&inner(modules), require_all)
        .iter()
        .map(Into::into)
        .collect()
}
#[pyfunction(signature=(modules,*,used_symbols,include_module_exempt_roots=true))]
fn collect_signature_reachable(
    modules: Modules,
    used_symbols: &Bound<'_, PyAny>,
    include_module_exempt_roots: bool,
) -> PyResult<Symbols> {
    Ok(privata_core::signatures::reachable(
        &inner(modules),
        &used_symbols.extract()?,
        include_module_exempt_roots,
    ))
}
#[pyfunction]
fn source_roots(project_root: &Bound<'_, PyAny>) -> PyResult<Vec<PathBuf>> {
    Ok(privata_core::source_roots::source_roots(
        &project_root.extract::<PathBuf>()?,
    ))
}
#[pyfunction]
fn generated_version_files(project_root: &Bound<'_, PyAny>) -> PyResult<HashSet<PathBuf>> {
    Ok(
        privata_core::config::Config::load(&project_root.extract::<PathBuf>()?)
            .map_err(super::PrivataConfigError::new_err)?
            .generated,
    )
}
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Module>()?;
    m.add_function(wrap_pyfunction!(collect_method_candidates, m)?)?;
    m.add_function(wrap_pyfunction!(collect_module_collisions, m)?)?;
    m.add_function(wrap_pyfunction!(collect_modules, m)?)?;
    m.add_function(wrap_pyfunction!(collect_private_module_imports, m)?)?;
    m.add_function(wrap_pyfunction!(collect_private_symbol_imports, m)?)?;
    m.add_function(wrap_pyfunction!(find_cross_imports, m)?)?;
    m.add_function(wrap_pyfunction!(collect_reexports, m)?)?;
    m.add_function(wrap_pyfunction!(referenced_names_by_module, m)?)?;
    m.add_function(wrap_pyfunction!(collect_export_issues, m)?)?;
    m.add_function(wrap_pyfunction!(collect_signature_reachable, m)?)?;
    m.add_function(wrap_pyfunction!(source_roots, m)?)?;
    m.add_function(wrap_pyfunction!(generated_version_files, m)?)?;
    Ok(())
}

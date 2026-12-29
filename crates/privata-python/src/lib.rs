//! Python bindings for the Rust privacy checker.
use std::path::PathBuf;
mod collectors;

use pyo3::prelude::*;

#[pyclass(get_all, frozen, eq)]
#[derive(Clone, PartialEq, Eq)]
pub struct Symbol {
    name: String,
    kind: String,
    lineno: u32,
    module: String,
    path: PathBuf,
}

#[pymethods]
impl Symbol {
    fn __repr__(&self) -> String {
        format!(
            "Symbol(name={:?}, kind={:?}, lineno={}, module={:?}, path={:?})",
            self.name,
            self.kind,
            self.lineno,
            self.module,
            self.path.to_string_lossy()
        )
    }
}

impl From<&privata_core::models::Symbol> for Symbol {
    fn from(s: &privata_core::models::Symbol) -> Self {
        Self {
            name: s.name.clone(),
            kind: s.kind.to_string(),
            lineno: s.lineno,
            module: s.module.clone(),
            path: s.path.clone(),
        }
    }
}

#[pyclass(get_all, frozen, eq)]
#[derive(Clone, PartialEq, Eq)]
pub struct Method {
    name: String,
    class_name: String,
    lineno: u32,
    module: String,
    path: PathBuf,
    class_lineno: u32,
    class_public_methods: u32,
}

#[pymethods]
impl Method {
    fn __repr__(&self) -> String {
        format!(
            "Method(name={:?}, class_name={:?}, lineno={}, module={:?}, path={:?}, \
class_lineno={}, class_public_methods={})",
            self.name,
            self.class_name,
            self.lineno,
            self.module,
            self.path.to_string_lossy(),
            self.class_lineno,
            self.class_public_methods
        )
    }
}

impl From<&privata_core::models::Method> for Method {
    fn from(m: &privata_core::models::Method) -> Self {
        Self {
            name: m.name.clone(),
            class_name: m.class_name.clone(),
            lineno: m.lineno,
            module: m.module.clone(),
            path: m.path.clone(),
            class_lineno: m.class_lineno,
            class_public_methods: m.class_public_methods,
        }
    }
}

#[pyclass(get_all, frozen, eq)]
#[derive(Clone, PartialEq, Eq)]
pub struct ModuleCollision {
    module: String,
    paths: Vec<PathBuf>,
}

#[pymethods]
impl ModuleCollision {
    fn __repr__(&self) -> String {
        format!(
            "ModuleCollision(module={:?}, paths={:?})",
            self.module, self.paths
        )
    }
}

impl From<&privata_core::models::ModuleCollision> for ModuleCollision {
    fn from(m: &privata_core::models::ModuleCollision) -> Self {
        Self {
            module: m.module.clone(),
            paths: m.paths.clone(),
        }
    }
}

#[pyclass(get_all, frozen, eq)]
#[derive(Clone, PartialEq, Eq)]
pub struct UnparsableModule {
    module: String,
    path: PathBuf,
    lineno: u32,
    message: String,
}

#[pymethods]
impl UnparsableModule {
    fn __repr__(&self) -> String {
        format!(
            "UnparsableModule(module={:?}, path={:?}, lineno={}, message={:?})",
            self.module,
            self.path.to_string_lossy(),
            self.lineno,
            self.message
        )
    }
}

impl From<&privata_core::models::UnparsableModule> for UnparsableModule {
    fn from(m: &privata_core::models::UnparsableModule) -> Self {
        Self {
            module: m.module.clone(),
            path: m.path.clone(),
            lineno: m.lineno,
            message: m.message.clone(),
        }
    }
}

#[pyclass(get_all, frozen, eq)]
#[derive(Clone, PartialEq, Eq)]
pub struct PrivateModuleImport {
    module: String,
    path: PathBuf,
    imported_by: String,
    imported_by_path: PathBuf,
    lineno: u32,
}

#[pymethods]
impl PrivateModuleImport {
    fn __repr__(&self) -> String {
        format!(
            "PrivateModuleImport(module={:?}, path={:?}, imported_by={:?}, \
imported_by_path={:?}, lineno={})",
            self.module,
            self.path.to_string_lossy(),
            self.imported_by,
            self.imported_by_path.to_string_lossy(),
            self.lineno
        )
    }
}

impl From<&privata_core::models::PrivateModuleImport> for PrivateModuleImport {
    fn from(m: &privata_core::models::PrivateModuleImport) -> Self {
        Self {
            module: m.module.clone(),
            path: m.path.clone(),
            imported_by: m.imported_by.clone(),
            imported_by_path: m.imported_by_path.clone(),
            lineno: m.lineno,
        }
    }
}

#[pyclass(get_all, frozen, eq)]
#[derive(Clone, PartialEq, Eq)]
pub struct PrivateSymbolImport {
    module: String,
    name: String,
    path: PathBuf,
    imported_by: String,
    imported_by_path: PathBuf,
    lineno: u32,
}

#[pymethods]
impl PrivateSymbolImport {
    fn __repr__(&self) -> String {
        format!(
            "PrivateSymbolImport(module={:?}, name={:?}, path={:?}, imported_by={:?}, \
imported_by_path={:?}, lineno={})",
            self.module,
            self.name,
            self.path.to_string_lossy(),
            self.imported_by,
            self.imported_by_path.to_string_lossy(),
            self.lineno
        )
    }
}

impl From<&privata_core::models::PrivateSymbolImport> for PrivateSymbolImport {
    fn from(m: &privata_core::models::PrivateSymbolImport) -> Self {
        Self {
            module: m.module.clone(),
            name: m.name.clone(),
            path: m.path.clone(),
            imported_by: m.imported_by.clone(),
            imported_by_path: m.imported_by_path.clone(),
            lineno: m.lineno,
        }
    }
}

#[pyclass(get_all, frozen, eq)]
#[derive(Clone, PartialEq, Eq)]
pub struct ExportIssue {
    module: String,
    path: PathBuf,
    name: String,
    kind: String,
    lineno: u32,
}

#[pymethods]
impl ExportIssue {
    fn __repr__(&self) -> String {
        format!(
            "ExportIssue(module={:?}, path={:?}, name={:?}, kind={:?}, lineno={})",
            self.module,
            self.path.to_string_lossy(),
            self.name,
            self.kind,
            self.lineno
        )
    }
}

impl From<&privata_core::models::ExportIssue> for ExportIssue {
    fn from(e: &privata_core::models::ExportIssue) -> Self {
        Self {
            module: e.module.clone(),
            path: e.path.clone(),
            name: e.name.clone(),
            kind: e.kind.to_string(),
            lineno: e.lineno,
        }
    }
}

#[pyclass(get_all, frozen, eq)]
#[derive(Clone, PartialEq)]
struct ReexportIssue {
    module: String,
    path: PathBuf,
    name: String,
    kind: String,
    lineno: u32,
}
#[pymethods]
impl ReexportIssue {
    #[new]
    const fn new(module: String, path: PathBuf, name: String, kind: String, lineno: u32) -> Self {
        Self {
            module,
            path,
            name,
            kind,
            lineno,
        }
    }
}
impl From<&privata_core::interfaces::Issue> for ReexportIssue {
    fn from(i: &privata_core::interfaces::Issue) -> Self {
        Self {
            module: i.module.clone(),
            path: i.path.clone(),
            name: i.name.clone(),
            kind: i.kind.to_string(),
            lineno: i.lineno,
        }
    }
}
#[pyclass(get_all, frozen, eq)]
#[derive(Clone, PartialEq)]
struct TachInterfaceIssue {
    module: String,
    name: String,
    path: PathBuf,
    kind: String,
}
#[pymethods]
impl TachInterfaceIssue {
    #[new]
    const fn new(module: String, name: String, path: PathBuf, kind: String) -> Self {
        Self {
            module,
            name,
            path,
            kind,
        }
    }
}
impl From<&privata_core::interfaces::Issue> for TachInterfaceIssue {
    fn from(i: &privata_core::interfaces::Issue) -> Self {
        Self {
            module: i.module.clone(),
            name: i.name.clone(),
            path: i.path.clone(),
            kind: i.kind.to_string(),
        }
    }
}
#[pyclass(get_all, frozen, eq)]
#[derive(Clone, PartialEq)]
struct IndirectSymbolImport {
    module: String,
    name: String,
    path: PathBuf,
    imported_by: String,
    imported_by_path: PathBuf,
    lineno: u32,
    defined_in: Option<String>,
}
#[pymethods]
impl IndirectSymbolImport {
    #[new]
    #[pyo3(signature=(module,name,path,imported_by,imported_by_path,lineno,defined_in=None))]
    const fn new(
        module: String,
        name: String,
        path: PathBuf,
        imported_by: String,
        imported_by_path: PathBuf,
        lineno: u32,
        defined_in: Option<String>,
    ) -> Self {
        Self {
            module,
            name,
            path,
            imported_by,
            imported_by_path,
            lineno,
            defined_in,
        }
    }
}
impl From<&privata_core::interfaces::Indirect> for IndirectSymbolImport {
    fn from(i: &privata_core::interfaces::Indirect) -> Self {
        Self {
            module: i.module.clone(),
            name: i.name.clone(),
            path: i.path.clone(),
            imported_by: i.imported_by.clone(),
            imported_by_path: i.imported_by_path.clone(),
            lineno: i.lineno,
            defined_in: i.defined_in.clone(),
        }
    }
}
pyo3::create_exception!(_privata, PrivataConfigError, pyo3::exceptions::PyValueError);
fn scan(
    root: &std::path::Path,
    methods: bool,
    strict: bool,
    reexports: bool,
) -> PyResult<privata_core::checker::PrivacyFindings> {
    let findings = privata_core::checker::scan(root, methods, strict, reexports)
        .map_err(PrivataConfigError::new_err)?;
    for issue in &findings.unparsable_modules {
        if issue.message.starts_with("failed to read source:") {
            // Preserve Python's OSError and UnicodeDecodeError, including the byte offset.
            let bytes = std::fs::read(&issue.path)?;
            Python::attach(|py| {
                pyo3::types::PyBytes::new(py, &bytes)
                    .call_method0("decode")
                    .map(|_| ())
            })?;
        }
    }
    Ok(findings)
}
#[pyfunction]
#[pyo3(signature=(project_root,*,require_all=false))]
fn find_private_candidates(
    project_root: &Bound<'_, PyAny>,
    require_all: bool,
) -> PyResult<Vec<Symbol>> {
    Ok(scan(
        &project_root.extract::<PathBuf>()?,
        false,
        require_all,
        false,
    )?
    .candidates
    .iter()
    .map(Into::into)
    .collect())
}
#[pyfunction]
#[pyo3(signature=(project_root,*,require_all=false))]
fn find_method_candidates(
    project_root: &Bound<'_, PyAny>,
    require_all: bool,
) -> PyResult<Vec<Method>> {
    Ok(scan(
        &project_root.extract::<PathBuf>()?,
        true,
        require_all,
        false,
    )?
    .method_candidates
    .iter()
    .map(Into::into)
    .collect())
}
#[pyfunction]
#[pyo3(signature=(project_root,*,require_all=false))]
fn find_export_issues(
    project_root: &Bound<'_, PyAny>,
    require_all: bool,
) -> PyResult<Vec<ExportIssue>> {
    Ok(scan(
        &project_root.extract::<PathBuf>()?,
        false,
        require_all,
        false,
    )?
    .export_issues
    .iter()
    .map(Into::into)
    .collect())
}
#[pyfunction]
#[pyo3(signature=(project_root,*,require_all=false))]
fn find_reexport_issues(
    project_root: &Bound<'_, PyAny>,
    require_all: bool,
) -> PyResult<Vec<ReexportIssue>> {
    Ok(scan(
        &project_root.extract::<PathBuf>()?,
        false,
        require_all,
        true,
    )?
    .reexports
    .iter()
    .map(Into::into)
    .collect())
}
#[pyfunction]

fn find_indirect_symbol_imports(
    project_root: &Bound<'_, PyAny>,
) -> PyResult<Vec<IndirectSymbolImport>> {
    Ok(
        scan(&project_root.extract::<PathBuf>()?, false, false, true)?
            .indirect
            .iter()
            .map(Into::into)
            .collect(),
    )
}
#[pyfunction]

fn find_tach_interface_issues(
    project_root: &Bound<'_, PyAny>,
) -> PyResult<Vec<TachInterfaceIssue>> {
    Ok(
        scan(&project_root.extract::<PathBuf>()?, false, false, false)?
            .tach
            .iter()
            .map(Into::into)
            .collect(),
    )
}
#[pyfunction]

fn find_private_module_imports(
    project_root: &Bound<'_, PyAny>,
) -> PyResult<Vec<PrivateModuleImport>> {
    Ok(
        scan(&project_root.extract::<PathBuf>()?, false, false, false)?
            .private_module_imports
            .iter()
            .map(Into::into)
            .collect(),
    )
}
#[pyfunction]

fn find_private_symbol_imports(
    project_root: &Bound<'_, PyAny>,
) -> PyResult<Vec<PrivateSymbolImport>> {
    Ok(
        scan(&project_root.extract::<PathBuf>()?, false, false, false)?
            .private_symbol_imports
            .iter()
            .map(Into::into)
            .collect(),
    )
}
#[pyfunction]

fn find_module_collisions(project_root: &Bound<'_, PyAny>) -> PyResult<Vec<ModuleCollision>> {
    Ok(
        scan(&project_root.extract::<PathBuf>()?, false, false, false)?
            .module_collisions
            .iter()
            .map(Into::into)
            .collect(),
    )
}
#[pyfunction]

fn find_unparsable_modules(project_root: &Bound<'_, PyAny>) -> PyResult<Vec<UnparsableModule>> {
    Ok(
        scan(&project_root.extract::<PathBuf>()?, false, false, false)?
            .unparsable_modules
            .iter()
            .map(Into::into)
            .collect(),
    )
}
#[pyfunction]
#[pyo3(name="check_project",signature=(project_root,methods=false,require_all=false,no_reexports=false))]
fn check_project_py(
    project_root: &Bound<'_, PyAny>,
    methods: bool,
    require_all: bool,
    no_reexports: bool,
) -> PyResult<(String, i32)> {
    let project_root = project_root.extract::<PathBuf>()?;
    let findings = scan(&project_root, methods, require_all, no_reexports)?;
    Ok(privata_core::checker::render(&project_root, findings))
}
#[pymodule]
#[pyo3(name = "_privata")]
fn privata(m: &Bound<'_, PyModule>) -> PyResult<()> {
    collectors::register(m)?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add_class::<Symbol>()?;
    m.add_class::<Method>()?;
    m.add_class::<ModuleCollision>()?;
    m.add_class::<UnparsableModule>()?;
    m.add_class::<PrivateModuleImport>()?;
    m.add_class::<PrivateSymbolImport>()?;
    m.add_class::<ExportIssue>()?;
    m.add_function(wrap_pyfunction!(find_unparsable_modules, m)?)?;
    m.add_function(wrap_pyfunction!(find_private_candidates, m)?)?;
    m.add_function(wrap_pyfunction!(find_method_candidates, m)?)?;
    m.add_function(wrap_pyfunction!(find_private_module_imports, m)?)?;
    m.add_function(wrap_pyfunction!(find_private_symbol_imports, m)?)?;
    m.add_function(wrap_pyfunction!(find_export_issues, m)?)?;
    m.add_function(wrap_pyfunction!(find_module_collisions, m)?)?;
    m.add_function(wrap_pyfunction!(check_project_py, m)?)?;
    m.add_class::<ReexportIssue>()?;
    m.add_class::<TachInterfaceIssue>()?;
    m.add_class::<IndirectSymbolImport>()?;
    m.add_function(wrap_pyfunction!(find_reexport_issues, m)?)?;
    m.add_function(wrap_pyfunction!(find_indirect_symbol_imports, m)?)?;
    m.add_function(wrap_pyfunction!(find_tach_interface_issues, m)?)?;
    m.add(
        "PrivataConfigError",
        m.py().get_type::<PrivataConfigError>(),
    )?;
    Ok(())
}

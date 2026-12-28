import os
from pathlib import Path
from typing import TypeAlias

_PathLike: TypeAlias = str | os.PathLike[str]

__version__: str

class Symbol:
    name: str
    kind: str
    lineno: int
    module: str
    path: Path

class Method:
    name: str
    class_name: str
    lineno: int
    module: str
    path: Path
    class_lineno: int
    class_public_methods: int

class ModuleCollision:
    module: str
    paths: list[Path]

class UnparsableModule:
    module: str
    path: Path
    lineno: int
    message: str

class PrivateModuleImport:
    module: str
    path: Path
    imported_by: str
    imported_by_path: Path
    lineno: int

class PrivateSymbolImport:
    module: str
    name: str
    path: Path
    imported_by: str
    imported_by_path: Path
    lineno: int

class ExportIssue:
    module: str
    path: Path
    name: str
    kind: str
    lineno: int

class PrivataConfigError(ValueError): ...

class Module:
    name: str
    path: Path
    package_parts: list[str]
    symbols: list[Symbol]
    private_symbols: list[Symbol]
    exports: set[str]
    ignored_lines: set[int]
    def __init__(
        self, name: str, path: _PathLike, package_parts: tuple[str, ...], *, tree: None = None
    ) -> None: ...

class ReexportIssue:
    module: str
    path: Path
    name: str
    kind: str
    lineno: int
    def __init__(self, module: str, path: Path, name: str, kind: str, lineno: int) -> None: ...

class TachInterfaceIssue:
    module: str
    name: str
    path: Path
    kind: str
    def __init__(self, module: str, name: str, path: Path, kind: str) -> None: ...

class IndirectSymbolImport:
    module: str
    name: str
    path: Path
    imported_by: str
    imported_by_path: Path
    lineno: int
    defined_in: str | None
    def __init__(
        self,
        module: str,
        name: str,
        path: Path,
        imported_by: str,
        imported_by_path: Path,
        lineno: int,
        defined_in: str | None = None,
    ) -> None: ...

_Modules: TypeAlias = dict[str, Module]
_Symbols: TypeAlias = set[tuple[str, str]]

def collect_modules(source_roots: list[Path]) -> _Modules: ...
def collect_module_collisions(source_roots: list[Path]) -> list[ModuleCollision]: ...
def collect_method_candidates(
    modules: _Modules,
    *,
    public_interface: _Symbols | None = None,
    test_references: dict[str, set[str]] | None = None,
    require_all: bool = False,
) -> list[Method]: ...
def collect_private_symbol_imports(modules: _Modules) -> list[PrivateSymbolImport]: ...
def collect_private_module_imports(modules: _Modules) -> list[PrivateModuleImport]: ...
def find_cross_imports(modules: _Modules, *, consumers: _Modules | None = None) -> _Symbols: ...
def find_private_candidates(
    project_root: _PathLike, *, require_all: bool = False
) -> list[Symbol]: ...
def find_method_candidates(
    project_root: _PathLike, *, require_all: bool = False
) -> list[Method]: ...
def find_export_issues(
    project_root: _PathLike, *, require_all: bool = False
) -> list[ExportIssue]: ...
def find_reexport_issues(
    project_root: _PathLike, *, require_all: bool = False
) -> list[ReexportIssue]: ...
def find_indirect_symbol_imports(project_root: _PathLike) -> list[IndirectSymbolImport]: ...
def find_tach_interface_issues(project_root: _PathLike) -> list[TachInterfaceIssue]: ...
def find_private_module_imports(project_root: _PathLike) -> list[PrivateModuleImport]: ...
def find_private_symbol_imports(project_root: _PathLike) -> list[PrivateSymbolImport]: ...
def find_module_collisions(project_root: _PathLike) -> list[ModuleCollision]: ...
def find_unparsable_modules(project_root: _PathLike) -> list[UnparsableModule]: ...
def check_project(
    project_root: _PathLike,
    methods: bool = False,
    require_all: bool = False,
    no_reexports: bool = False,
) -> tuple[str, int]: ...

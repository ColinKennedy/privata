# Checking compatibility with Privata 0.11.1

Run these commands in PowerShell from the repository root with the development
environment installed. Use a fresh target/compat directory.

```powershell
git fetch https://github.com/basnijholt/privata.git refs/tags/v0.11.1
git archive 1473db3820aa8dd293a6483052f1d3d13003c937 --format=zip --output=target/upstream.zip tests
Expand-Archive -LiteralPath target/upstream.zip -DestinationPath target/compat
git apply --unidiff-zero --directory=target/compat tests/upstream.patch
uv run maturin develop
uv run pytest target/compat/tests -q -k 'not checker_module_is_not_runtime_entrypoint'
```

The patch redirects private imports to the native extension and removes two
Python implementation checks. One monkeypatch detects calls to a Python
attribute visitor. The other walks CPython AST nodes in source order. The
tests still check the resulting diagnostics and scan the deep expression.
The deselected test runs the private Python module `privata._checker`,
which the extension replaces.

The public collectors exchange Rust-backed modules. Callers can inspect the
collected names and paths but cannot supply a CPython AST. The compatibility
run covers checker behavior and does not establish dataclass equivalence.

The Rust suite separately covers explicit test roots and search paths.
Run `cargo test --workspace` to include those cases.

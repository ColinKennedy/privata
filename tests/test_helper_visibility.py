"""Examples of which names Privata reports when tests are a source root."""

from __future__ import annotations

from typing import TYPE_CHECKING

import pytest
from privata import find_method_candidates, find_private_candidates
from privata.cli import main

if TYPE_CHECKING:
    from pathlib import Path


@pytest.fixture
def test_root(tmp_path: Path) -> Path:
    """Give each example a project that explicitly checks its tests."""
    (tmp_path / "tach.toml").write_text("source_roots = ['src', 'tests']\n", encoding="utf-8")
    (tmp_path / "src").mkdir()
    tests = tmp_path / "tests"
    tests.mkdir()
    return tests


@pytest.mark.parametrize(
    "filename", ["test_guard.py", "guard_test.py", "testGuard.py", "guardTest.py"]
)
def test_only_local_helpers_are_candidates(test_root: Path, filename: str) -> None:
    """A free test and a test method both call helpers local to this file."""
    (test_root / filename).write_text(
        """
def restore(state):
    return state.copy()


def snapshot():
    return {"step": 1}


def test_restore():
    assert restore(snapshot()) == {"step": 1}


class TestGuard:
    def test_restore_twice(self):
        state = snapshot()
        assert restore(restore(state)) == state
""",
        encoding="utf-8",
    )

    symbols = find_private_candidates(test_root.parent)
    assert [(s.path.name, s.name) for s in symbols] == [
        (filename, "restore"),
        (filename, "snapshot"),
    ]
    assert find_method_candidates(test_root.parent) == []


@pytest.mark.parametrize(
    ("definition", "expected"),
    [
        ("def restore(): pass", ("restore",)),
        ("async def restore(): pass", ("restore",)),
        ("def _restore(): pass", ()),
        ("def restore(): pass  # privata: ignore", ()),
        ("def test(): pass", ()),
        ("def test_restore(): pass", ()),
        ("async def testRestore(): pass", ()),
        ("def testrestore(): pass", ()),
        ("def restore_test(): pass", ("restore_test",)),
        ("@pytest.fixture\ndef state(): pass", ()),
        ("@pytest.fixture()\nasync def state(): pass", ()),
        ("def pytest_configure(config): pass", ()),
        ("def setup_module(module): pass", ()),
        ("def teardown_function(function): pass", ()),
    ],
)
def test_entry_points_and_helpers(
    test_root: Path, definition: str, expected: tuple[str, ...]
) -> None:
    """Only ordinary public helpers need a leading underscore."""
    (test_root / "test_guard.py").write_text(f"import pytest\n\n{definition}\n", encoding="utf-8")

    assert tuple(s.name for s in find_private_candidates(test_root.parent)) == expected


@pytest.mark.parametrize(
    ("consumer", "expected"),
    [
        ("from test_guard import restore", ("snapshot",)),
        ("from test_guard import snapshot as save", ("restore",)),
        ("from test_guard import restore, snapshot", ()),
        ("from other import restore", ("restore", "snapshot")),
    ],
)
def test_another_test_only_protects_the_helpers_it_imports(
    test_root: Path, consumer: str, expected: tuple[str, ...]
) -> None:
    """An unrelated import with the same name does not count."""
    (test_root / "test_guard.py").write_text(
        "def restore(): pass\ndef snapshot(): pass\n", encoding="utf-8"
    )
    (test_root / "test_other.py").write_text(consumer, encoding="utf-8")

    assert tuple(s.name for s in find_private_candidates(test_root.parent)) == expected


def test_methods_flag_can_report_a_helper_without_reporting_test_methods(
    test_root: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    """Use a helper module so the method checker has a real candidate."""
    (test_root / "helpers.py").write_text(
        """
class Guard:
    def restore(self):
        pass

    def test_restore(self):
        self.restore()

    async def testRestore(self):
        self.restore()
""",
        encoding="utf-8",
    )
    (test_root / "test_guard.py").write_text("from helpers import Guard\n", encoding="utf-8")

    assert main([str(test_root.parent)]) == 0
    capsys.readouterr()
    assert main([str(test_root.parent), "--methods"]) == 1
    report = capsys.readouterr().out
    assert "restore" in report
    assert "test_restore" not in report
    assert "testRestore" not in report
    methods = find_method_candidates(test_root.parent)
    assert [(m.class_name, m.name) for m in methods] == [("Guard", "restore")]


@pytest.mark.parametrize(
    ("roots", "expected"),
    [
        ("['src']", ("reset",)),
        ("['tests']", ("restore",)),
        ("['src', 'tests']", ("reset", "restore")),
        ("['tests', 'src']", ("reset", "restore")),
    ],
)
def test_test_imports_never_make_a_production_helper_public(
    test_root: Path, roots: str, expected: tuple[str, ...]
) -> None:
    """Changing the roots changes which files are checked, even with identical imports."""
    project = test_root.parent
    (project / "tach.toml").write_text(f"source_roots = {roots}\n", encoding="utf-8")
    (project / "src" / "guard.py").write_text("def reset(): pass\n", encoding="utf-8")
    (test_root / "test_guard.py").write_text(
        """
from guard import reset


def restore():
    reset()


def test_restore():
    restore()
""",
        encoding="utf-8",
    )

    assert tuple(s.name for s in find_private_candidates(project)) == expected

from pathlib import Path
import sys
import tempfile
import re
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[1]
PROJECT = "satz-wit"
INPUTS = {
    "example/Cargo.toml", "example/Cargo.lock", "example/src/lib.rs", "example/build.rs",
    "Cargo.toml", "Cargo.lock", "plugin.wit", "generate/Cargo.toml",
    "generate/src/main.rs", "generate/Cargo.lock",
    *(f"src/{name}.rs" for name in "bindings build decode diagram guest lib metadata metadata_tests sources".split()),
}
PUBLIC = {
    "README.md", "LICENSE-APACHE", "release.py", "NOTICE", "docs/guide.md", ".gitignore",
    ".github/workflows/check.yml", "tests/release_test.py",
} | INPUTS


def validate(paths):
    if paths != PUBLIC:
        raise ValueError(f"review public inventory {paths ^ PUBLIC}")
    for path in paths:
        file = ROOT / path
        if file.is_symlink() or not file.is_file():
            raise ValueError(f"missing regular file {path}")
        content = file.read_text()
        if re.search(
            r"(?i)(?:^|[\s\(\x22])/(?:home|Users)/|crates/satz[-]|secret[_-]?key", content
        ):
            raise ValueError(f"private reference in {path}")
        if path.endswith(".md"):
            for link in re.findall(r"\]\(([^)#]+)", content):
                target = (file.parent / link).resolve()
                if not target.is_relative_to(ROOT) or not target.is_file():
                    raise ValueError(f"unresolved link {link}")


class Public(unittest.TestCase):
    def test_inventory(self):
        paths = subprocess.check_output(
            ["git", "ls-files", "--cached", "--others", "--exclude-standard"],
            text=True, cwd=ROOT,
        ).splitlines()
        validate(set(paths))
        self.assertIn(PROJECT, (ROOT / "NOTICE").read_text())
        self.assertRegex((ROOT / "NOTICE").read_text(), r"source_revision = [0-9a-f]{40}")

    def test_inventory_rejects_unreviewed_paths(self):
        for paths in (PUBLIC - {"NOTICE"}, PUBLIC | {"scratch"}):
            with self.assertRaises(ValueError):
                validate(paths)


def git(root, *args):
    return subprocess.check_output(["git", "-C", root, *args], text=True).strip()


def stage_example(source, destination):
    import shutil
    for name in INPUTS:
        if name.startswith("example/"):
            target = destination / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source / name, target)


class Crate(unittest.TestCase):
    def test_stale_bindings(self):
        import shutil
        import os
        target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
        target.mkdir(exist_ok=True, parents=True)
        with tempfile.TemporaryDirectory(dir=target) as scratch:
            root = Path(scratch)
            for path in ("generate/Cargo.lock", "generate/Cargo.toml",
                         "generate/src/main.rs", "plugin.wit"):
                (root / path).parent.mkdir(exist_ok=True, parents=True)
                shutil.copyfile(ROOT / path, root / path)
            (root / "src").mkdir()
            (root / "src/bindings.rs").write_text("// stale")
            result = subprocess.run(["cargo", "run", "--offline", "--locked", "--target-dir",
                                     target, "--manifest-path", "generate/Cargo.toml", "--", "--check"],
                                    cwd=root, text=True, capture_output=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("stale bindings", result.stderr)
            self.assertEqual((root / "src/bindings.rs").read_text(), "// stale")

    def test_example_staging_excludes_generated_output(self):
        (ROOT / "target").mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=ROOT / "target") as scratch:
            source = Path(scratch) / "source"
            for name in INPUTS | {"example/target/cache", "example/secret"}:
                if name.startswith("example/"):
                    path = source / name
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_text("test")
            destination = Path(scratch) / "stage"
            stage_example(source, destination)
            self.assertEqual({str(path.relative_to(destination)) for path in destination.rglob("*")
                              if path.is_file()}, {p for p in INPUTS if p.startswith("example/")})

    def test_delivery(self):
        import tarfile
        import os
        import tomllib
        version = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
        target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
        cargo = ["cargo", "package", "--offline", "--locked", "--allow-dirty"]
        files = subprocess.check_output(cargo + ["--list"], text=True, cwd=ROOT)
        keep = {x for x in INPUTS if x.startswith("src/")}
        keep.update(["docs/guide.md", "README.md", "LICENSE-APACHE", "NOTICE", "plugin.wit", "Cargo.toml",
                     "Cargo.toml.orig", "Cargo.lock"])
        if (ROOT / ".git/HEAD").exists() and git(ROOT, "rev-list", "--all", "--max-count=1"):
            keep.add(".cargo_vcs_info.json")
        self.assertEqual(set(files.splitlines()), keep)
        for args in ([], ["--no-default-features", "--features", "build"], ["--all-features"]):
            subprocess.run(["cargo", "test", "--offline", "--locked", "--lib", *args],
                           cwd=ROOT, check=True)
        subprocess.run(["cargo", "run", "--offline", "--locked", "--manifest-path",
                        "generate/Cargo.toml", "--", "--check"], cwd=ROOT, check=True)
        subprocess.run(cargo, cwd=ROOT, check=True)
        name = f"{PROJECT}-{version}"
        with tempfile.TemporaryDirectory(dir=target) as scratch:
            with tarfile.open(target / f"package/{name}.crate") as archive:
                archive.extractall(scratch, filter="data")
            root = Path(scratch) / name
            self.assertEqual((root / "plugin.wit").read_bytes(), (ROOT / "plugin.wit").read_bytes())
            stage_example(ROOT, root)
            subprocess.run(["cargo", "build", "--locked", "--release", "--offline",
                            "--target", "wasm32-unknown-unknown", "--target-dir", target],
                           cwd=root / "example", check=True)


class History(unittest.TestCase):
    def setUp(self):
        sys.path.insert(0, str(ROOT))
        import release
        self.preview = release.preview
        (ROOT / "target").mkdir(exist_ok=True)
        temp = tempfile.TemporaryDirectory(dir=ROOT / "target")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        git(self.root, "init", "-q")
        git(self.root, "config", "user.email", "test@example.org")
        git(self.root, "config", "user.name", "Test")
        self.manifest = self.root / release.MANIFEST
        self.manifest.parent.mkdir(exist_ok=True)
        self.commit("feat: first", "0.1.0")

    def commit(self, title, version):
        self.manifest.write_text(f'[package]\nname = "{PROJECT}"\nversion = "{version}"\n'
                                 if PROJECT == "satz-wit" else
                                 f'name = "{PROJECT}"\nversion = "{version}"\n')
        git(self.root, "add", ".")
        git(self.root, "commit", "-qm", title, "--allow-empty")

    def test_initial(self):
        result = self.preview(self.root)
        self.assertEqual(result["tag"], "v0.1.0")
        self.assertEqual(result["commit"], git(self.root, "rev-parse", "HEAD"))
        self.assertEqual(git(self.root, "tag"), "")
        self.assertEqual(git(self.root, "status", "--porcelain"), "")

    def test_bumps(self):
        for title, version in [
            ("fix(a): one", "0.1.1"),
            ("feat: two", "0.2.0"),
            ("feat!: three", "1.0.0"),
            ("fix: four\n\nBREAKING CHANGE: new inputs", "2.0.0"),
        ]:
            git(self.root, "tag", self.preview(self.root)["tag"])
            self.commit(title, version)
            self.commit("fix: last", version)
            self.assertEqual(self.preview(self.root)["version"], version)

    def test_docs(self):
        git(self.root, "tag", "v0.1.0")
        self.commit("docs: guide", "0.1.0")
        self.assertIsNone(self.preview(self.root))

    def test_wrong_tag(self):
        git(self.root, "tag", "v0.2.0")
        self.commit("fix: new", "0.2.1")
        with self.assertRaises(ValueError):
            self.preview(self.root)

    def test_missing_and_repeated_version(self):
        git(self.root, "tag", "v0.1.0")
        self.commit("fix: stale", "0.1.0")
        with self.assertRaises(ValueError):
            self.preview(self.root)
        for text in ("", "version='0.1.1'\nversion='0.1.0'"):
            self.manifest.write_text(text)
            git(self.root, "commit", "-qam", "fix: invalid identity")
            with self.assertRaises(ValueError):
                self.preview(self.root)


if __name__ == "__main__":
    unittest.main()

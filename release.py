"""Rehearse releases locally from clean commits. Never write tags or push."""
import argparse
import os
import tarfile
import shutil
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parent
PROJECT = "satz-wit"
MANIFEST = "Cargo.toml"


def git(root, *args):
    return subprocess.check_output(["git", "-C", root, *args], text=True).strip()


def identity(root, revision):
    manifest = tomllib.loads(git(root, "show", f"{revision}:{MANIFEST}"))
    package = manifest.get("package", {})
    if package.get("name") != PROJECT or not package.get("version"):
        raise ValueError(f"{PROJECT} missing package identity")
    return package["version"]


def bump(message):
    header = message.splitlines()[0]
    change = re.fullmatch(r"([a-z]+)(?:\([^)]+\))?(!)?: .+", header)
    if not change:
        return 0
    if change[2] or re.search(r"^BREAKING[ -]CHANGE: .+", message, re.M):
        return 3
    return {"fix": 1, "feat": 2}.get(change[1], 0)


def previous(root):
    tags = git(root, "tag", "--merged", "HEAD", "--list", "v*").splitlines()
    releases = set()
    for tag in tags:
        if not re.fullmatch(r"v(?:0|[1-9]\d*)(?:\.(?:0|[1-9]\d*)){2}", tag):
            raise ValueError(f"invalid tag {tag}")
        if identity(root, tag) != tag[1:]:
            raise ValueError(f"tag disagrees with manifest at {tag}")
        releases.add(tuple(map(int, tag[1:].split("."))))
    return max(releases, default=None)


def preview(root):
    if git(root, "status", "--porcelain"):
        raise ValueError("commit or isolate pending changes first")
    base = previous(root)
    start = "v" + ".".join(map(str, base)) + ".." if base else ""
    messages = git(root, "log", "-z", "--format=%B", start + "HEAD").strip("\0").split("\0")
    version = "0.1.0"
    if base:
        impact = max((bump(m) for m in messages if m.strip()), default=0)
        if not impact:
            if identity(root, "HEAD") != start[1:-2]:
                raise ValueError("version changed without a release commit")
            return None
        numbers = list(base)
        numbers[-impact] += 1
        for index in range(4 - impact, 3):
            numbers[index] = 0
        version = ".".join(map(str, numbers))
    if identity(root, "HEAD") != version or git(root, "tag", "--list", "v" + version):
        raise ValueError(f"{PROJECT} requires a fresh v{version} and matching manifest")
    return dict(project=PROJECT, version=version, tag="v" + version, state="candidate",
                commit=git(root, "rev-parse", "HEAD"), contract="satz:plugin@0.3.0",
                notes="\n".join("- " + m.splitlines()[0] for m in messages if m.strip()))


def package(output, version):
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
    subprocess.run(["cargo", "package", "--locked", "--offline", "--target-dir", target],
                   check=True, cwd=ROOT)
    name = f"{PROJECT}-{version}.crate"
    archive = output / name
    shutil.copyfile(target / "package" / name, archive)
    interface = output / "plugin.wit"
    with tarfile.open(archive) as crate:
        data = crate.extractfile(f"{PROJECT}-{version}/plugin.wit").read()
    if data != (ROOT / "plugin.wit").read_bytes() or not data.startswith(b"package satz:plugin@0.3.0;"):
        raise ValueError("packaged WIT mismatch")
    interface.write_bytes(data)
    return [(archive, "crate"), (interface, "interface")]


def deliver(output, release):
    output.mkdir(parents=True)
    artifacts = []
    for path, kind in package(output, release["version"]):
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        artifacts.append(dict(path=path.relative_to(output).as_posix(), kind=kind, digest=digest))
    if preview(ROOT) != release:
        raise ValueError("source changed during packaging")
    release["inventory"] = sorted(artifacts, key=lambda a: a["path"])
    record = json.dumps(release, indent=2, sort_keys=True) + "\n"
    (output / "release.json").write_text(record)
    print(record, end="")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, help="new directory for delivery files")
    args = parser.parse_args()
    release = preview(ROOT)
    if args.out and release:
        deliver(args.out.resolve(), release)
    else:
        print(json.dumps(release, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()

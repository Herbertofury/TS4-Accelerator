#!/usr/bin/env python3
"""Record exact source/binary identity after native build gates; no game claim."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess

SCHEMA = "ts4accel-development-build-v1"
BINARIES = ("out/ts4accel.exe", "out/ts4accel_runtime.dll")


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for data in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(data)
    return h.hexdigest()


def git(root, *args):
    return subprocess.check_output(["git", "-C", str(root), *args])


def create(root):
    manifest = (root / "Cargo.toml").read_text(encoding="utf-8")
    workspace = manifest.split("[workspace.package]", 1)[1].split("[", 1)[0]
    version = re.search(r'^version\s*=\s*"([^"\n]+)"', workspace, re.M).group(1)
    reported = subprocess.check_output([str(root / BINARIES[0]), "--version"], text=True).strip()
    if reported != "ts4accel " + version:
        raise ValueError("Built CLI version does not match Cargo workspace version")
    commit = git(root, "rev-parse", "HEAD").decode().strip()
    tree = git(root, "rev-parse", "HEAD^{tree}").decode().strip()
    paths = sorted(p.decode("utf-8") for p in git(root, "ls-files", "-z").split(b"\0") if p)
    source_lines = []
    for name in paths:
        path = root / name
        if path.is_symlink() or not path.is_file():
            raise ValueError("Tracked source is not a regular file: " + name)
        source_lines.append(digest(path) + "  " + name)
    sources = root / "out/SOURCE-SHA256SUMS.txt"
    sources.write_text("\n".join(source_lines) + "\n", encoding="utf-8", newline="\n")
    receipt = {
        "schema": SCHEMA,
        "version": version,
        "source_commit": commit,
        "source_tree": tree,
        "source_dirty": bool(git(root, "status", "--porcelain", "--untracked-files=no")),
        "source_manifest_sha256": digest(sources),
        "game_qualified": False,
        "release_status": "development-artifact; public-release-gates-pending",
        "validation_scope": "scripts/build.ps1 offline and native synthetic gates only",
        "pending_game_gates": ["current-build injection and handshake", "conflict and script parity",
                               "Sims 4 Studio and Tray Importer", "save/load/restart and protected data audit",
                               "matched cold/warm/incremental performance and resource use"],
        "binaries": {name: {"sha256": digest(root / name), "bytes": (root / name).stat().st_size}
                     for name in BINARIES},
    }
    target = root / "out/BUILD-INFO.json"
    target.write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n", encoding="utf-8", newline="\n")
    return receipt


def verify(root):
    receipt = json.loads((root / "out/BUILD-INFO.json").read_text(encoding="utf-8"))
    if receipt.get("schema") != SCHEMA or receipt.get("game_qualified") is not False:
        raise ValueError("Missing development-build qualification contract")
    if set(receipt.get("binaries", {})) != set(BINARIES):
        raise ValueError("Build receipt binary set does not match the shipping pair")
    for name in BINARIES:
        path, recorded = root / name, receipt["binaries"][name]
        if path.is_symlink() or not path.is_file() or recorded != {"sha256": digest(path), "bytes": path.stat().st_size}:
            raise ValueError("Build receipt does not match binary: " + name)
    if digest(root / "out/SOURCE-SHA256SUMS.txt") != receipt.get("source_manifest_sha256"):
        raise ValueError("Source manifest hash mismatch")
    return receipt


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1])
    parser.add_argument("--verify", action="store_true")
    args = parser.parse_args()
    receipt = verify(args.root.resolve()) if args.verify else create(args.root.resolve())
    print(json.dumps({key: receipt[key] for key in ("schema", "version", "source_commit", "game_qualified")}, sort_keys=True))


if __name__ == "__main__":
    main()

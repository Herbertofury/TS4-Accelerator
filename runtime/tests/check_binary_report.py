#!/usr/bin/env python3
"""Exercise the actual analyzer on our compiler-produced native PE fixtures."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys


def require(condition, message):
    if not condition:
        raise ValueError(message)


def identity(path):
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(64 * 1024), b""):
            digest.update(block)
    return {"file_name": path.name, "size_bytes": path.stat().st_size,
            "sha256": digest.hexdigest()}


def verify(report, expected):
    require(report.get("schema") == "ts4accel.static-pe-report.v1", "Wrong report schema")
    require(report.get("analysis_kind") == "read_only_declared_pe_tables", "Wrong analysis scope")
    require(report.get("game_qualified") is False, "Synthetic analysis must not qualify a game build")
    require(report.get("hook_qualification") == "not_assessed", "Static report must not qualify hooks")
    require(bool(report.get("limitations")), "Static-analysis limits must remain explicit")
    for role, is_dll in (("executable", False), ("simulation", True)):
        item = report[role]
        for key, value in expected[role].items():
            require(item.get(key) == value, f"{role} {key} differs from independent file identity")
        require(item.get("complete_declared_import_symbols") is True,
                f"{role} fixture import tables were not completely decoded")
        pe = item["pe"]
        require(pe.get("machine") == "AMD64" and pe.get("format") == "PE32+",
                f"{role} fixture architecture not decoded")
        require(pe.get("is_dll") is is_dll, f"{role} DLL characteristic mismatch")
        require(pe.get("section_count", 0) > 0, f"{role} has no reported PE sections")

    imports = report["executable"]["imports"] + report["executable"]["delay_imports"]
    companion_imports = [item for item in imports
                         if item["dll"].casefold() == "simulation_x64.dll"]
    require(bool(companion_imports), "Fixture executable's Simulation import was omitted")
    symbol = "ts4accel_fixture_identity"
    require(any(entry.get("name") == symbol for item in companion_imports
                for entry in item["symbols"]), "Named fixture import was omitted")
    require(any(entry.get("name") == "CreateFileW" for item in imports
                for entry in item["symbols"]), "Known native file API import was omitted")
    require(any(entry.get("name") == symbol for entry in report["simulation"]["exports"]["names"]),
            "Named fixture export was omitted")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", required=True, type=Path)
    parser.add_argument("--game", required=True, type=Path)
    parser.add_argument("--simulation", required=True, type=Path)
    args = parser.parse_args()
    cli, game, simulation = (path.resolve(strict=True)
                             for path in (args.cli, args.game, args.simulation))
    require(game.name.casefold() == "ts4_x64.exe"
            and simulation.name.casefold() == "simulation_x64.dll"
            and simulation.parent == game.parent, "Expected the same-directory native fixture pair")
    before = {"executable": identity(game), "simulation": identity(simulation)}
    result = subprocess.run(
        [str(cli), "analyze-game", "--game", str(game)],
        stdin=subprocess.DEVNULL, capture_output=True, text=True, encoding="utf-8",
        check=True, timeout=30,
    )
    verify(json.loads(result.stdout), before)
    require(identity(game) == before["executable"] and identity(simulation) == before["simulation"],
            "Analyzer changed a native fixture input")
    print("Native PE analyzer fixture passed: exact SHA/size, x64 metadata, "
          "complete declared imports and expected export; game_qualified=false.")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
        print(f"Native PE analyzer fixture failed: {error}", file=sys.stderr)
        if isinstance(error, subprocess.CalledProcessError) and error.stderr:
            print(error.stderr, file=sys.stderr)
        sys.exit(1)

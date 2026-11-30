#!/usr/bin/env python3
"""Fail-closed launch benchmark coordinator; menu detection is an external contract.

No built-in detector is supplied. A cooperating, independently validated detector
must observe the menu, publish evidence, and close only the requested game normally.
This program never kills a game, loads a save, or edits source trees.
"""
from __future__ import annotations

import argparse
import csv
import ctypes
from ctypes import wintypes
from dataclasses import asdict, dataclass
from datetime import datetime, timezone
import hashlib
import json
import math
import os
from pathlib import Path
import re
import statistics
import stat
import subprocess
import sys
import time
import uuid

SCHEMA = "ts4accel-menu-evidence-v1"
ACTIVE_LAUNCHERS = []  # Retain live launch handles on failure; never terminate them.
GAME_NAMES = {"ts4_x64.exe", "ts4_x64_fpb.exe"}


def utc_now():
    return datetime.now(timezone.utc).isoformat()


def atomic_json(path, value):
    path = Path(path)
    temporary = path.with_name(path.name + ".tmp")
    with temporary.open("w", encoding="utf-8", newline="\n") as stream:
        json.dump(value, stream, indent=2, allow_nan=False)
        stream.write("\n")
        stream.flush()
        os.fsync(stream.fileno())
    os.replace(temporary, path)


def sha256(path):
    digest = hashlib.sha256()
    with Path(path).open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def within(path, root):
    try:
        Path(path).resolve().relative_to(Path(root).resolve())
        return True
    except ValueError:
        return False


def source_snapshot(roots):
    """Read only; reject links/junctions rather than silently audit their targets."""
    result = {}
    for root in roots:
        root = Path(root)
        if root.is_symlink() or (hasattr(root, "is_junction") and root.is_junction()):
            raise ValueError(f"Protected tree is a link/junction: {root}")
        entries = {}
        if not root.exists():
            result[str(root)] = {"exists": False, "files": {}}
            continue
        def walk_error(error):
            raise error
        for current, directories, files in os.walk(root, followlinks=False, onerror=walk_error):
            for name in directories + files:
                path = Path(current) / name
                info = path.lstat()
                if path.is_symlink() or getattr(info, "st_file_attributes", 0) & 0x400:
                    raise ValueError(f"Protected tree contains a reparse point/link: {path}")
                if not (stat.S_ISDIR(info.st_mode) or stat.S_ISREG(info.st_mode)):
                    raise ValueError(f"Protected tree contains a non-regular file: {path}")
                key = str(path.relative_to(root))
                entries[key] = {"kind": "directory"} if path.is_dir() else {
                    "kind": "file", "bytes": info.st_size, "mtime_ns": info.st_mtime_ns,
                    "sha256": sha256(path),
                }
        result[str(root)] = {"exists": True, "files": entries}
    return result


@dataclass(frozen=True)
class ProcessIdentity:
    pid: int
    created: str  # Windows FILETIME string, not a floating-point JSON number.
    executable: str
    parent_pid: int


class WindowsProcesses:
    """Read-only process inspection. Holds no termination capability."""
    def __init__(self):
        if os.name != "nt":
            raise RuntimeError("Real launch benchmarking requires Windows. Use the mock tests elsewhere.")
        self.tracked = {}
        self.api = ctypes.WinDLL("kernel32", use_last_error=True)
        api = self.api
        api.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
        api.OpenProcess.restype = wintypes.HANDLE
        api.CloseHandle.argtypes = [wintypes.HANDLE]
        api.WaitForSingleObject.argtypes = [wintypes.HANDLE, wintypes.DWORD]
        api.WaitForSingleObject.restype = wintypes.DWORD
        api.GetExitCodeProcess.argtypes = [wintypes.HANDLE, ctypes.POINTER(wintypes.DWORD)]
        api.GetProcessTimes.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(wintypes.FILETIME)] * 4
        api.QueryFullProcessImageNameW.argtypes = [wintypes.HANDLE, wintypes.DWORD, wintypes.LPWSTR, ctypes.POINTER(wintypes.DWORD)]
        api.CreateToolhelp32Snapshot.argtypes = [wintypes.DWORD, wintypes.DWORD]
        api.CreateToolhelp32Snapshot.restype = wintypes.HANDLE

    def profile(self):
        whoami = Path(os.environ['SystemRoot']) / 'System32' / 'whoami.exe'
        result = subprocess.run([str(whoami), '/user', '/fo', 'csv', '/nh'], capture_output=True,
                                text=True, timeout=10, check=True)
        rows = list(csv.reader(result.stdout.strip().splitlines()))
        if len(rows) != 1 or len(rows[0]) != 2 or not re.fullmatch(r'S-1-[0-9-]+', rows[0][1]):
            raise RuntimeError('Could not verify the current Windows user SID')
        # FOLDERID_Documents, resolved by Windows including supported redirection.
        folder_id = (ctypes.c_ubyte * 16).from_buffer_copy(uuid.UUID('FDD39AD0-238F-46AF-ADB4-6C85480369C7').bytes_le)
        shell = ctypes.WinDLL('shell32')
        ole = ctypes.WinDLL('ole32')
        shell.SHGetKnownFolderPath.argtypes = [ctypes.c_void_p, wintypes.DWORD, wintypes.HANDLE, ctypes.POINTER(ctypes.c_void_p)]
        shell.SHGetKnownFolderPath.restype = ctypes.c_long
        ole.CoTaskMemFree.argtypes = [ctypes.c_void_p]
        pointer = ctypes.c_void_p()
        result = shell.SHGetKnownFolderPath(ctypes.byref(folder_id), 0, None, ctypes.byref(pointer))
        if result != 0:
            raise RuntimeError(f'Could not verify Windows Documents folder: HRESULT {result}')
        try:
            documents = Path(ctypes.wstring_at(pointer))  # Preserve raw route for reparse-point inspection.
        finally:
            ole.CoTaskMemFree(pointer)
        return {'account_sid': rows[0][1], 'documents': documents}

    def entries(self):
        class Entry(ctypes.Structure):
            _fields_ = [("dwSize", wintypes.DWORD), ("cntUsage", wintypes.DWORD),
                        ("th32ProcessID", wintypes.DWORD), ("th32DefaultHeapID", ctypes.c_size_t),
                        ("th32ModuleID", wintypes.DWORD), ("cntThreads", wintypes.DWORD),
                        ("th32ParentProcessID", wintypes.DWORD), ("pcPriClassBase", wintypes.LONG),
                        ("dwFlags", wintypes.DWORD), ("szExeFile", wintypes.WCHAR * 260)]
        api = self.api
        api.Process32FirstW.argtypes = [wintypes.HANDLE, ctypes.POINTER(Entry)]
        api.Process32NextW.argtypes = [wintypes.HANDLE, ctypes.POINTER(Entry)]
        handle = api.CreateToolhelp32Snapshot(2, 0)
        if handle == ctypes.c_void_p(-1).value:
            raise ctypes.WinError(ctypes.get_last_error())
        try:
            entry = Entry()
            entry.dwSize = ctypes.sizeof(Entry)
            if not api.Process32FirstW(handle, ctypes.byref(entry)):
                raise ctypes.WinError(ctypes.get_last_error())
            result = []
            while True:
                result.append((entry.th32ProcessID, entry.th32ParentProcessID, entry.szExeFile))
                if not api.Process32NextW(handle, ctypes.byref(entry)):
                    if ctypes.get_last_error() != 18:  # ERROR_NO_MORE_FILES
                        raise ctypes.WinError(ctypes.get_last_error())
                    return result
        finally:
            api.CloseHandle(handle)

    def games(self):
        return [pid for pid, _, name in self.entries() if name.lower() in GAME_NAMES]

    def identity(self, pid):
        entry = next((item for item in self.entries() if item[0] == pid), None)
        if entry is None:
            return None
        handle = self.api.OpenProcess(0x1000, False, pid)  # QUERY_LIMITED_INFORMATION only
        if not handle:
            raise ctypes.WinError(ctypes.get_last_error())
        try:
            times = [wintypes.FILETIME() for _ in range(4)]
            if not self.api.GetProcessTimes(handle, *(ctypes.byref(value) for value in times)):
                raise ctypes.WinError(ctypes.get_last_error())
            length = wintypes.DWORD(32768)
            buffer = ctypes.create_unicode_buffer(length.value)
            if not self.api.QueryFullProcessImageNameW(handle, 0, buffer, ctypes.byref(length)):
                raise ctypes.WinError(ctypes.get_last_error())
            created = (times[0].dwHighDateTime << 32) | times[0].dwLowDateTime
            return ProcessIdentity(pid, str(created), str(Path(buffer.value).resolve()), entry[1])
        finally:
            self.api.CloseHandle(handle)

    def retain(self, identity):
        handle = self.api.OpenProcess(0x1000 | 0x100000, False, identity.pid)
        if not handle:
            raise ctypes.WinError(ctypes.get_last_error())
        times = [wintypes.FILETIME() for _ in range(4)]
        if not self.api.GetProcessTimes(handle, *(ctypes.byref(value) for value in times)):
            self.api.CloseHandle(handle)
            raise ctypes.WinError(ctypes.get_last_error())
        created = str((times[0].dwHighDateTime << 32) | times[0].dwLowDateTime)
        if created != identity.created:
            self.api.CloseHandle(handle)
            raise RuntimeError("Game PID reused before process handle could be retained")
        self.tracked[identity] = handle

    def alive(self, identity):
        state = self.api.WaitForSingleObject(self.tracked[identity], 0)
        if state not in (0, 258):
            raise ctypes.WinError(ctypes.get_last_error())
        return state == 258

    def exit_code(self, identity):
        code = wintypes.DWORD()
        if not self.api.GetExitCodeProcess(self.tracked[identity], ctypes.byref(code)):
            raise ctypes.WinError(ctypes.get_last_error())
        return code.value

    def release(self):
        for handle in self.tracked.values():
            self.api.CloseHandle(handle)
        self.tracked.clear()


def validate_evidence(path, request, now=None):
    """Reject stale/cross-run/foreign-PID attestations. Semantics need detector validation."""
    path = Path(path)
    if not path.is_file() or path.is_symlink() or path.stat().st_size > 65536:
        raise ValueError("Evidence JSON must be a regular file of at most 64 KiB")
    value = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(value, dict):
        raise ValueError("Evidence must be an object")
    for field in ("schema", "run_id", "nonce", "pid", "process_created", "executable"):
        if type(value.get(field)) is not type(request[field]) or value.get(field) != request[field]:
            raise ValueError(f"Evidence does not match active request: {field}")
    if value.get("endpoint") != "interactive-main-menu":
        raise ValueError("Evidence does not attest an interactive main menu")
    observed = datetime.fromisoformat(value["observed_utc"])
    issued = datetime.fromisoformat(request["issued_utc"])
    now = now or datetime.now(timezone.utc)
    if observed.tzinfo is None or not issued <= observed <= now:
        raise ValueError("Evidence observation is stale or in the future")
    if not isinstance(value.get("detector"), str) or not value["detector"].strip():
        raise ValueError("Evidence must name the detector and its version")
    artifact = Path(value.get("artifact", ""))
    artifact_root = Path(request["evidence_directory"])
    if not artifact.is_absolute() or not within(artifact, artifact_root):
        raise ValueError("Evidence artifact must be inside this run's evidence directory")
    relative = artifact.relative_to(artifact_root)
    for part in [artifact_root, *[artifact_root.joinpath(*relative.parts[:i]) for i in range(1, len(relative.parts) + 1)]]:
        if part.is_symlink() or (hasattr(part, "is_junction") and part.is_junction()):
            raise ValueError("Evidence artifact must not use links/junctions")
    if not artifact.is_file() or not 0 < artifact.stat().st_size <= 32 * 1024 * 1024:
        raise ValueError("Evidence artifact must be a nonempty regular file of at most 32 MiB")
    actual_hash = sha256(artifact)
    if value.get("artifact_sha256") != actual_hash:
        raise ValueError("Evidence artifact hash mismatch")
    return value


def wait_until(predicate, seconds, description, poll=0.1):
    deadline = time.monotonic() + seconds
    while True:
        value = predicate()
        if value:
            return value
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            raise TimeoutError(f"Timed out waiting for {description} ({seconds:g}s)")
        time.sleep(min(poll, remaining))


def validate_isolation(config, profile):
    path = config.isolation_evidence
    if not path.is_file() or path.is_symlink() or path.stat().st_size > 65536:
        raise ValueError('Missing or invalid reviewed isolation evidence file')
    value = json.loads(path.read_text(encoding='utf-8'))
    if not isinstance(value, dict) or value.get('schema') != 'ts4accel-isolated-profile-v1':
        raise ValueError('Invalid isolation evidence schema')
    if value.get('method') != 'dedicated-disposable-windows-account':
        raise ValueError('Only a separately verified disposable Windows account is supported')
    if value.get('test_account_sid') != profile['account_sid'] or value.get('original_account_sid') == profile['account_sid']:
        raise ValueError('Current Windows account is not the separately attested disposable test account')
    if not re.fullmatch(r'S-1-[0-9-]+', str(value.get('original_account_sid', ''))):
        raise ValueError('Original account SID is missing')
    required = ('test_documents', 'original_user_data', 'game_install_root', 'game', 'mods')
    for field in required:
        if not isinstance(value.get(field), str) or not Path(value[field]).is_absolute():
            raise ValueError(f'Isolation evidence requires an absolute path: {field}')
    documents = Path(value['test_documents']).resolve()
    original = Path(value['original_user_data']).resolve()
    installation = Path(value['game_install_root']).resolve()
    test_data = documents / 'Electronic Arts' / 'The Sims 4'
    if documents != profile['documents'].resolve() or config.mods != test_data / 'Mods':
        raise ValueError('Mods must belong to the current disposable account Documents/The Sims 4 profile')
    if Path(value['game']).resolve() != config.game or Path(value['mods']).resolve() != config.mods:
        raise ValueError('Isolation evidence is for different game/Mods paths')
    if not original.is_dir() or not installation.is_dir() or not within(config.game, installation):
        raise ValueError('Original user-data/game-install roots must be readable and include the game')
    if within(test_data, original) or within(original, test_data):
        raise ValueError('Disposable and original user-data roots must be separate')
    if not value.get('verified_no_profile_redirection') is True or not str(value.get('reviewed_by', '')).strip():
        raise ValueError('Isolation evidence lacks the reviewed no-redirection assertion')
    # Reject reparse points anywhere in the test profile route. This prevents a
    # nominally separate account Documents path from resolving into original data.
    raw_test_data = profile['documents'] / 'Electronic Arts' / 'The Sims 4'
    for entry in [raw_test_data, *raw_test_data.parents]:
        if entry.exists() and (entry.is_symlink() or getattr(entry.lstat(), 'st_file_attributes', 0) & 0x400):
            raise ValueError(f'Test profile route contains a link/reparse point: {entry}')
    roots = list(dict.fromkeys([*config.protected_trees, original, installation]))
    for root in roots:
        if within(config.workspace, root) or within(root, config.workspace):
            raise ValueError(f'Workspace overlaps a protected tree: {root}')
    config.protected_trees = roots
    return {'path': str(path), 'sha256': sha256(path), 'evidence': value,
            'verified_account_sid': profile['account_sid'], 'verified_documents': str(profile['documents'])}


def wait_for_detector(config, directory):
    request = {"schema": "ts4accel-detector-handshake-v1", "experiment_id": directory.name,
               "nonce": uuid.uuid4().hex, "detector": config.detector_name, "issued_utc": utc_now()}
    atomic_json(directory / "detector-request.json", request)

    def registered():
        path = directory / "detector-ready.json"
        if not path.exists():
            return None
        if not path.is_file() or path.is_symlink() or path.stat().st_size > 65536:
            raise ValueError("Invalid detector handshake file")
        value = json.loads(path.read_text(encoding="utf-8"))
        if not isinstance(value, dict):
            raise ValueError("Detector handshake must be an object")
        for key in ("schema", "experiment_id", "nonce", "detector"):
            if value.get(key) != request[key]:
                raise ValueError(f"Detector handshake mismatch: {key}")
        observed = datetime.fromisoformat(value["observed_utc"])
        if observed.tzinfo is None or not datetime.fromisoformat(request["issued_utc"]) <= observed <= datetime.now(timezone.utc):
            raise ValueError("Stale detector handshake")
        return value

    return wait_until(registered, config.detector_timeout, "fresh detector handshake", config.poll)


def run_order(run, modes):
    shift = (run - 1) % len(modes)
    return modes[shift:] + modes[:shift]


def persist(report, directory):
    """JSON is authoritative and atomic; CSV is a recoverable projection."""
    atomic_json(directory / "report.json", report)
    fields = ["run_id", "mode", "run", "status", "elapsed_ms", "pid", "process_created", "error"]
    path = directory / "runs.csv"
    temporary = path.with_suffix(".csv.tmp")
    with temporary.open("w", encoding="utf-8", newline="") as stream:
        writer = csv.DictWriter(stream, fields, extrasaction="ignore")
        writer.writeheader()
        writer.writerows(report["results"])
        stream.flush()
        os.fsync(stream.fileno())
    os.replace(temporary, path)


def summarize(report):
    report["medians_ms"] = {}
    # A partial experiment must never produce a policy recommendation or comparison.
    if report["status"] != "completed" or report["source_audit"] != "passed":
        report["comparison_valid"] = False
        return
    report["comparison_valid"] = True
    for mode in report["modes"]:
        values = [r["elapsed_ms"] for r in report["results"] if r["mode"] == mode and r["status"] == "completed"]
        report["medians_ms"][mode] = statistics.median(values)
    # No automatic policy recommendation: external endpoint evidence and real-game
    # validity must be reviewed, alongside process/session-correlated runtime logs.


def launch_run(config, mode, run, report, directory, processes, command=None):
    row = {"run_id": str(uuid.uuid4()), "mode": mode, "run": run, "status": "starting",
           "elapsed_ms": None, "pid": None, "process_created": None, "error": None}
    report["results"].append(row)
    run_dir = directory / row["run_id"]
    run_dir.mkdir()
    evidence_dir = run_dir / "evidence"
    evidence_dir.mkdir()
    persist(report, directory)
    child = None
    runtime_log = config.workspace / 'logs' / 'runtime.log'
    runtime_offset = None
    try:
        if mode != 'baseline' and runtime_log.exists():
            if runtime_log.is_symlink():
                raise ValueError('Runtime log must not be a symbolic link')
            runtime_offset = runtime_log.stat().st_size
        else:
            runtime_offset = 0
        existing = processes.games()
        if existing:
            raise RuntimeError(f"Existing TS4 process(es); refusing launch: {existing}")
        args = command if command is not None else (
            [str(config.game)] if mode == "baseline" else
            [str(config.accelerator), "launch", "--mods", str(config.mods), "--game", str(config.game),
             "--runtime-dll", str(config.runtime_dll), "--workspace", str(config.workspace),
             "--cache-policy", mode.removeprefix("accelerated-")])
        row["command"] = args
        row["started_utc"] = utc_now()
        started = time.monotonic()
        with (run_dir / "launcher.stdout.log").open("wb") as stdout, (run_dir / "launcher.stderr.log").open("wb") as stderr:
            # subprocess list uses native Windows quoting; never shell=True or joined arguments.
            child = subprocess.Popen(args, cwd=str(config.game.parent if mode == "baseline" else config.accelerator.parent),
                                     stdout=stdout, stderr=stderr, stdin=subprocess.DEVNULL)
            row["launcher_pid"] = child.pid
            launcher_identity = processes.identity(child.pid)
            row["launcher_identity"] = asdict(launcher_identity) if launcher_identity else None
            persist(report, directory)
            if mode == "baseline":
                game_identity = launcher_identity
            else:
                try:
                    exit_code = child.wait(timeout=config.launch_timeout)
                except subprocess.TimeoutExpired as error:
                    raise TimeoutError("Accelerator launch timed out; process left untouched. Inspect and close it before retrying.") from error
                row["launcher_exit_code"] = exit_code
                if exit_code:
                    raise RuntimeError(f"Accelerator launch failed with exit code {exit_code}")
                output = (run_dir / "launcher.stdout.log").read_text(encoding="utf-8", errors="replace")
                matches = re.findall(r"^Launched TS4 Accelerator process PID ([0-9]+) with runtime hooks confirmed\r?$", output, re.MULTILINE)
                if len(matches) != 1 or launcher_identity is None:
                    raise RuntimeError("Missing or ambiguous launcher process receipt")
                game_identity = processes.identity(int(matches[0]))
                if game_identity is None or game_identity.parent_pid != child.pid or int(game_identity.created) < int(launcher_identity.created):
                    raise RuntimeError("Game PID could not be bound to this launcher instance")
            if game_identity is None or os.path.normcase(game_identity.executable) != os.path.normcase(str(config.game.resolve())):
                raise RuntimeError("Launched game identity/path is unavailable or does not match the requested executable")
            processes.retain(game_identity)
            row.update(pid=game_identity.pid, process_created=game_identity.created, status="waiting-for-menu")
            request = {"schema": SCHEMA, "run_id": row["run_id"], "nonce": uuid.uuid4().hex,
                       "pid": game_identity.pid, "process_created": game_identity.created,
                       "executable": game_identity.executable, "issued_utc": utc_now(),
                       "evidence_directory": str(evidence_dir.resolve()), "endpoint": "interactive-main-menu",
                       "mode": mode, "ready_file": str((run_dir / "ready.json").resolve())}
            atomic_json(run_dir / "request.json", request)
            row["request"] = request
            persist(report, directory)

            def ready():
                if not processes.alive(game_identity):
                    raise RuntimeError("Game exited or PID identity changed before menu evidence was accepted")
                path = run_dir / "ready.json"
                if not path.exists():
                    return None
                return validate_evidence(path, request)

            row["menu_evidence"] = wait_until(ready, config.menu_timeout, "fresh interactive-menu evidence", config.poll)
            if row["menu_evidence"]["detector"] != config.detector_name:
                raise ValueError("Menu evidence detector does not match the configured detector")
            row["elapsed_ms"] = round((time.monotonic() - started) * 1000, 3)
            row["status"] = "waiting-for-exit"
            persist(report, directory)
            # The external detector closes only this process normally, after seeing
            # this acknowledgement. Never send keys to an unverified foreground app.
            atomic_json(run_dir / "accepted.json", {"run_id": row["run_id"], "pid": game_identity.pid,
                                                       "process_created": game_identity.created, "accepted_utc": utc_now()})
            wait_until(lambda: not processes.alive(game_identity), config.exit_timeout, "normal game exit", config.poll)
            row["game_exit_code"] = processes.exit_code(game_identity)
            if mode == "baseline":
                child.wait(timeout=config.exit_timeout)
            if row["game_exit_code"] != 0:
                raise RuntimeError(f"Game exited with nonzero code {row['game_exit_code']}")
            row["status"] = "completed"
            row["completed_utc"] = utc_now()
    except BaseException as error:
        row["status"] = "failed"
        row["error"] = f"{type(error).__name__}: {error}"
        raise
    finally:
        if child is not None and child.poll() is None:
            ACTIVE_LAUNCHERS.append(child)
        processes.release()
        if mode != 'baseline' and runtime_offset is not None:
            try:
                if runtime_log.is_file() and not runtime_log.is_symlink():
                    with runtime_log.open('rb') as stream:
                        if runtime_log.stat().st_size < runtime_offset:
                            raise ValueError('Runtime log was truncated during run')
                        stream.seek(runtime_offset)
                        content = stream.read(16 * 1024 * 1024 + 1)
                        if len(content) > 16 * 1024 * 1024:
                            raise ValueError('Runtime log delta exceeds 16 MiB capture limit')
                    (run_dir / 'runtime-log-delta.bin').write_bytes(content)
                    row['runtime_log_scope'] = 'Byte interval only; not independently PID/session-correlated. Do not use alone for policy recommendations.'
                diagnostics = config.workspace / 'state' / 'last-launch-preparation.json'
                if diagnostics.is_file() and not diagnostics.is_symlink() and diagnostics.stat().st_size <= 1024 * 1024:
                    (run_dir / 'last-launch-preparation.json').write_bytes(diagnostics.read_bytes())
                    row['preparation_diagnostics_scope'] = 'Workspace snapshot; review embedded timestamp and launcher logs for freshness.'
            except Exception as capture_error:
                row['diagnostic_capture_error'] = str(capture_error)
        persist(report, directory)


def execute(config, processes=None, command_factory=None):
    processes = processes or WindowsProcesses()
    # Validate every protected root BEFORE any workspace mkdir, report, or lock.
    # A rejected workspace might itself be in the original profile/installation.
    isolation = validate_isolation(config, processes.profile()) if command_factory is None else None
    for root in config.protected_trees:
        if within(config.workspace, root) or within(root, config.workspace):
            raise ValueError(f'Workspace overlaps a protected tree: {root}')
    directory = config.workspace / "benchmarks" / (datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ-") + uuid.uuid4().hex)
    directory.mkdir(parents=True)
    modes = ["baseline", "accelerated-observe", "accelerated-normalize"] if config.cache_policy == "compare" else ["baseline", "accelerated-" + config.cache_policy]
    report = {"schema": "ts4accel-unattended-benchmark-v1", "status": "running", "created_utc": utc_now(),
              "evidence_kind": "synthetic-mock" if command_factory else "external-menu-attestation",
              "cache_condition": "safety-audited; warm-or-unspecified filesystem cache (full-tree hashing occurs before launches)",
              "real_game_speedup_verified": False,
              "isolation": isolation,
              "timing_endpoint": "command-start-to-valid-menu-evidence-receipt (includes preparation and detector latency)",
              "poll_seconds": config.poll, "requested_runs_per_mode": config.runs, "modes": modes,
              "source_audit": "pending", "comparison_valid": False, "results": [],
              "policy_recommendation": "None. Retain observe until independently validated real-game evidence supports a change."}
    persist(report, directory)
    before = None
    error = None
    lock = directory.parent / '.unattended.lock'
    lock_owned = False
    try:
        # Cross-experiment lock also covers baseline runs and detector/audit setup.
        # Never overwrite another benchmark's lock or guess that its PID is stale.
        with lock.open('x', encoding='utf-8') as stream:
            json.dump({'pid': os.getpid(), 'experiment': str(directory), 'created_utc': utc_now()}, stream)
            stream.flush()
            os.fsync(stream.fileno())
        lock_owned = True
        if command_factory is None:
            report["detector_handshake"] = wait_for_detector(config, directory)
            persist(report, directory)
        before = source_snapshot(config.protected_trees)
        atomic_json(directory / "source-before.json", before)
        for run in range(1, config.runs + 1):
            for mode in run_order(run, modes):
                launch_run(config, mode, run, report, directory, processes,
                           command_factory(mode) if command_factory else None)
                if source_snapshot(config.protected_trees) != before:
                    raise RuntimeError('Protected tree changed after a run; refusing all remaining launches')
                time.sleep(config.cooldown)
        report["status"] = "completed"
    except BaseException as caught:
        error = caught
        report["status"] = "failed"
        report["error"] = f"{type(caught).__name__}: {caught}"
    finally:
        if before is not None:
            try:
                after = source_snapshot(config.protected_trees)
                atomic_json(directory / "source-after.json", after)
                report["source_audit"] = "passed" if before == after else "failed"
                if before != after:
                    report["status"] = "failed"
                    report["audit_error"] = "Protected tree content/metadata changed; inspect source-before.json and source-after.json"
            except BaseException as audit_error:
                report["source_audit"] = "failed"
                report["status"] = "failed"
                report["audit_error"] = f"{type(audit_error).__name__}: {audit_error}"
        else:
            report["source_audit"] = "failed"
        if lock_owned:
            potentially_live = any(row.get('launcher_pid') and row['status'] != 'completed' for row in report['results'])
            if potentially_live:
                report['recovery_lock'] = str(lock)
                report['recovery_required'] = 'Inspect recorded game/launcher identities and close only those processes normally. Remove this lock only after they have exited.'
            else:
                lock.unlink()
        report["finished_utc"] = utc_now()
        summarize(report)
        persist(report, directory)
    print(f"Benchmark {report['status']}: {directory / 'report.json'}", flush=True)
    if isinstance(error, (KeyboardInterrupt, SystemExit)):
        raise error
    return report, directory


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("game", "mods", "workspace", "accelerator", "runtime-dll"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--isolation-evidence", type=Path, required=True, help="Reviewed dedicated disposable Windows-account isolation contract")
    parser.add_argument("--detector-name", required=True, help="Exact identity/version of the independently validated external detector")
    parser.add_argument("--detector-timeout", type=float, default=30)
    parser.add_argument("--protected-tree", type=Path, action="append", default=[])
    parser.add_argument("--runs", type=int, choices=range(2, 11), default=3)
    parser.add_argument("--cache-policy", choices=("compare", "off", "observe", "normalize"), default="compare")
    parser.add_argument("--launch-timeout", type=float, default=300)
    parser.add_argument("--menu-timeout", type=float, default=600)
    parser.add_argument("--exit-timeout", type=float, default=120)
    parser.add_argument("--poll", type=float, default=0.1)
    parser.add_argument("--cooldown", type=float, default=3)
    config = parser.parse_args()
    for name in ("launch_timeout", "menu_timeout", "exit_timeout", "detector_timeout", "poll", "cooldown"):
        value = getattr(config, name)
        if not math.isfinite(value) or value < (0 if name == "cooldown" else 0.01) or value > 86400:
            parser.error(f"Invalid bounded interval: {name}")
    for name in ("game", "mods", "workspace", "accelerator", "runtime_dll"):
        setattr(config, name, getattr(config, name).resolve())
    for path in (config.game, config.accelerator, config.runtime_dll):
        if not path.is_file():
            parser.error(f"Required file not found: {path}")
    if config.game.name.lower() not in GAME_NAMES or not config.mods.is_dir():
        parser.error("Require a TS4_x64[_fpb].exe and an existing Mods directory")
    config.protected_trees = list(dict.fromkeys([config.mods, config.mods.parent / "Saves", config.mods.parent / "Tray",
                                                *[path.resolve() for path in config.protected_tree]]))
    for root in config.protected_trees:
        if within(config.workspace, root) or within(root, config.workspace):
            parser.error(f"Workspace and protected trees must not contain each other: {root}")
    if within(config.workspace, config.game.parent):
        parser.error("Workspace must be outside the game installation")
    report, _ = execute(config)
    return 0 if report["status"] == "completed" else 1


if __name__ == "__main__":
    raise SystemExit(main())

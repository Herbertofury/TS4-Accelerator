# Repository instructions

Read `.agents/foundry/AGENTS-adapter.md` for the pinned shared engineering core.
Keep this file and nested instructions project-owned: setup, commands, constraints and acceptance belong here.

## Repository-local accelerator contract

- Read README.md, SOURCE_RECOVERY_STATUS.md and docs/CODEX_MASTER_EXECUTION.md first. This recovered Windows-only Rust-first source has incomplete recovery/acceptance gates; verify actual files before following historical paths or commands.
- Preserve the original Mods, Saves, Tray, Resource.cfg and game installation. Accelerator-generated data must remain outside those protected roots; never merge or repair source packages in place.
- Preserve exact recovered source/version lineage. A later archive hash without matching recovered source is not proof of a newer implementation.
- Keep scanning, cache, ordering, shadow generation, launch/redirection and diagnostics independently owned with explicit contracts. Experimental paths cannot become mandatory dependencies of the conservative path.
- Check Cargo.toml and rust-toolchain.toml for actual workspace/toolchain requirements. Windows/native builds, current-game handshake, equivalent conflict winners, save/restart and protected-data audits remain separate acceptance gates from offline checks.
- Measure equivalent baseline/accelerated workloads without dropping content or changing conflict winners. Do not infer real-game performance or compatibility from fixtures or compilation.

## Project skill

Use `.agents/skills/accelerator-safety-validation/SKILL.md` for source recovery, shadow-package correctness, protected-data auditing and matched performance qualification. Missing recovered modules remain blockers, not permission to substitute guessed implementations.

## Mandatory pre-release optimization gate

Before finalizing every release, follow the owner-mandated [Athena zero-loss pre-release optimization standard](https://github.com/Herbertofury/Athena/blob/main/guidance/PRE_RELEASE_OPTIMIZATION.md). Evaluate shrink-anything, fast-anything and rust-anything using reviewed pinned tools in isolated worktrees; run applicable passes, compare equivalent complete workloads, keep only independently verified improvements, restore rejected changes, and record per-tool evidence or explicit inapplicability/blockers. Never weaken tests, delete required content, force a Rust rewrite or regress functionality, quality, portability, compatibility, security or protected performance metrics. Data/documentation-only releases and existing native Rust paths require honest applicability decisions, not artificial ports. Existing local and pinned governance requirements remain intact.

## Mandatory CLI-first / non-interruptive execution

For every task, follow the owner-mandated [Athena CLI-first execution standard](https://github.com/Herbertofury/Athena/blob/main/guidance/CLI_FIRST_EXECUTION.md). Prefer fast official CLI/headless commands, supported APIs/SDKs/connectors and tested local automation. If a required application has no usable structured interface, discover or build a reviewed [CLI-Anything](https://github.com/HKUDS/CLI-Anything) harness over the real supported backend (or a native command surface for first-party code). Use isolated browser/renderer/test sessions for necessary UI proof. Never take over the user's active desktop, mouse, keyboard, focus or browser profile without explicit authorization for unavoidable foreground interaction. Preserve real runtime acceptance, data, permissions, feature parity and portable mode. Record reusable command coverage and unresolved gaps; no fake CLI parity or unnecessary release delay.

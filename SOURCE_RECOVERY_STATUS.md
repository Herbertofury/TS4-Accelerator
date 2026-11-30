# Source recovery status

Last reconciled: 2026-11-30. Current working product version: **0.7.1-dev.1**.

## Verified complete baseline

The complete Cargo **0.7.0** source was recovered from:

- `TS4-Accelerator-combined-Rust-candidate-2026-10-13.zip` (495,455 bytes).
- Archive SHA-256: `6778e48f7d10bb580d6a9943c879d85d741bd59fe39f94776eac865b39f4c2ad`.
- Source manifest SHA-256: `f6827863ccd4f73a2d5634d2352bb883a3f569fbee3d7b9a454bf3a305cf1610`.
- All **103 source files** match the recovered manifest; exact file set, traversal/symlink checks and individual hashes passed.
- Recovered edition: 2021; declared MSRV: 1.85. This development build pins and tests Rust 1.100.1. It does not claim a new MSRV validation pass.
- Exact source restoration commit: [`0d4e07118448baa91c1ab10aa39bee8ed654caf7`](https://github.com/Herbertofury/TS4-Accelerator/commit/0d4e07118448baa91c1ab10aa39bee8ed654caf7).

The later `TS4-Accelerator-real-corpus-checkpoint-2026-10-13.zip` (11,254,479 bytes; SHA-256 `eeb2ee56bb20f34725aaf8fa6c55e44c8541bc3c01f05f4f260a83cb24a69a23`) contains a `Frozen-combined-v2.zip` that is byte-identical to the selected combined archive. This corroborates lineage; it is not a newer implementation.

The restored tree contains the Rust core/CLI, native C++ DLL, build/packaging scripts, independent Python validators, synthetic fixtures, differential tests and CI. Existing repository governance and historical documentation were preserved. The 0.7.1-dev.1 changes are new work on this verified baseline, not relabeled recovery bytes.

## Synthetic fixture

`fixtures/synthetic.package`: 800,040 bytes; SHA-256 `57d527bda4c50701e6ea07c88ba62fe990fc81ea07a8cd545395ab3c3e10a9d5`. This generated 10,000-resource fixture is distributable test data, not a game binary or a user's mod.

## Historical lineage retained

The previously mirrored V8/Cargo 0.3.0 archive was `ts4-accelerator-v8-source(1).zip`, SHA-256 `001281ee21b9d411d7f1dc40fa0272153340a100e377b0c7fd49ba1aa46de5a5`. The later 0.3.4 archive had only recorded hash evidence (`6f42e69116140e68fe850429cc5665df156a5bfca84d35fc895c5077782fee87`). Its exact bytes were not recovered in this session. The complete independently verified 0.7.0 checkpoint supersedes the partial mirror; it does not retroactively prove the missing 0.3.4 archive.

## Game binary availability

The historical Drive `Bin.zip` reference returned file-not-found. Searches of the available project locations and saved files did not yield the actual current executable/Simulation DLL pair. Historical wiki version strings and hashes remain historical observations, not current binary-analysis evidence. `analyze-game` now produces exact local hashes and bounded PE facts when the actual pair is available.

Native CI and DLL fixtures do not substitute for the missing Sims 4 executable, authenticated game installation and live Windows qualification. Public release remains gated accordingly.

# Third-Party Notices

TS4 Accelerator uses the third-party components listed in the [exact dependency and notice inventory](docs/third-party/README.md). Their original license, copyright and notice texts are included in `docs/third-party/texts`; the [machine-readable manifest](docs/third-party/manifest.json) maps each package/version and upstream source to the SHA-256 of its preserved notice files.

## Included evidence

- **Rust packages:** all 127 third-party registry packages in the committed Cargo.lock, with exact versions, declared license expressions, registry checksums and ordinary/build/test/target scope. This includes dependencies used only by tests or other platforms; presence in the inventory does not claim that a package is linked into the Windows executable.
- **MinHook 1.3.4:** official commit `c3fcafdc10146beb5919319d0683e44e3c30d537`, as pinned by runtime/CMakeLists.txt. The complete upstream license includes MinHook, Hacker Disassembler Engine 32 C and Hacker Disassembler Engine 64 C. Source-header license variants are preserved as well.
- **Vendored native code:** the bundled SQLite 3.46.0 copyright disclaimer and the BLAKE3 C/assembly license texts, with their exact owning crate archives. Optional SQLCipher source notices are identified separately from the enabled Windows features.
- **Rust standard library 1.100.1:** verified official-distribution MIT/Apache terms, COPYRIGHT and the complete COPYRIGHT-library.html. The archive identity and recovery host are recorded; this is distinct from an inventory of all compiler, linker or operating-system components.
- **MPL source availability:** the complete, unmodified published source of `option-ext 0.2.0` accompanies its MPL-2.0 license under [docs/third-party/source/option-ext-0.2.0](docs/third-party/source/option-ext-0.2.0).

Upstream notice bytes, including distinct copyright statements, BOMs and line endings, are preserved. Identical texts are deduplicated by SHA-256 with explicit per-package mappings. License expressions are copied from upstream package metadata rather than inferred from a project's language or repository name.

No EA, Maxis, Sims 4 or user mod binary is included in this repository or its release bundle. The notice inventory does not assert that the accelerator is qualified for a particular game build, or replace the release receipt and runtime acceptance evidence.

## Research references (no copied code)

- Epic Games Unreal Engine Zen Loader documentation: offline dependency graph and containerized runtime loading design.
- raziell74/RAPID: prebuilt loose-file index and resource-registration injection design.
- QTR-Modding/SKSELoadTimeProfiler: startup instrumentation and CSV/TXT/Perfetto export design.
- Microsoft Win32 file buffering and CreateFile documentation: cache-bypass and write-through semantics.

These references informed architectural decisions only. No source code from those research references was copied into TS4 Accelerator.

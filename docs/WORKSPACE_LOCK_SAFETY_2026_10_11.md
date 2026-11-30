# Existing preparation-lock hardlink safety

## Reproduced defect

A pre-existing `workspace/state/prepare.lock` could be a hardlink to a protected file outside the workspace. Lexical path checks do not detect hardlinks. After acquiring the exclusive lock, preparation truncated the opened file and wrote PID/time metadata. A disposable regression with a mock `Mods/original.package` reproduced the original mock bytes being replaced. No real user content was used or changed.

The failing regression is retained in `evidence/lock-hardlink-before.log` in the next checkpoint. It was discovered after the first recovery checkpoint, so that checkpoint does not contain this fix.

## Narrow fix

Before any truncation or metadata write, inspect the already-opened handle and require a regular file with exactly one hardlink. Unknown/failed link inspection fails closed. Linux uses handle metadata `nlink`; Windows uses `GetFileInformationByHandle` and `nNumberOfLinks` on the same handle. A rejected lock is never rewritten or removed. Existing normal lock exclusion and release-on-drop behavior remain required.

Microsoft documents the number-of-links field and function failure semantics:

- https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getfileinformationbyhandle
- https://learn.microsoft.com/en-us/windows/win32/api/fileapi/ns-fileapi-by_handle_file_information

This protects against a pre-existing accidental or planted hardlink. It is not a filesystem sandbox against a hostile process concurrently rewriting workspace links after inspection. Keep the workspace under operator control. The accelerator still needs native Windows execution and original-profile isolation acceptance before game testing.

## Validation status

The before-fix regression failed as expected. The post-fix hardlink regression and ordinary lock exclusion/reacquisition tests both pass on Linux stable Rust; workspace all-target warnings-denied Clippy passes. The complete final candidate passed all 67 tests on Rust stable and 1.85.0, Windows-target cfg checks, and full Windows GNU release/test linking. Native Windows execution remains unverified.

> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# TS4 codec caller observability: static qualification gate

13 October 2026. Scope: read-only examination of ordinary code/data in the supplied Simulation_x64.dll, using Python standard-library byte parsing and the installed objdump. No vendor code was loaded, imported or executed. No patches, hooks, new software, activation components, protections or unpacking were involved. This report is separate from the completed zlib-ng qualification artifact.

## Result

**Do not assume bytes beyond actual decoded output, or bytes written before a failed decode, are unobservable.** One concrete DBPF resource-read implementation requests an output buffer using the index's decoded-size field, supplies that field as codec capacity, then publishes a readable resource with the original index length. Its decode helper accepts every nonzero actual decode result, including the zlib wrapper's `-1` failure result and positive short-output results.

This is a high-confidence static control/data-flow finding, conditional on the described concrete codec/manager path being selected and allocations succeeding. It does not establish that malformed metadata occurs in live packages, that this is the active loading path, or that any live downstream reader inspects every published byte. Other located call sites have exact-result-length checks. The result tightens the replacement qualification gate; it is not a speed claim or permission to change the game.

## Exact identity and reproduction

- Input: `/workspace/scratch/c648c483d888/ts4-current-bin/extracted/Bin/Simulation_x64.dll`
- SHA-256: `dd3dc6a36b026fe5b162502646ff0f7c4fe7b8d8074bc867e33bdf9bb3bd1f80`
- Length: 17,420,656 bytes; preferred image base `0x0f000000`
- Addresses below are RVAs. Capture instructions show preferred VAs, not ASLR runtime addresses. For the code ranges here, file offset = RVA − `0xc00`; .rdata pointer offsets = RVA − `0x1200`.
- Evidence: `/workspace/shared/ts4-codec-caller-evidence/capture/`
- Reproduce: `python /workspace/shared/ts4-codec-caller-evidence/collect_observability.py`

The script checks the input hash, captures 28 bounded ranges, records exact file offsets and per-range hashes in `capture/evidence.json`, and checks four decisive instruction sequences. It includes a copy of the existing read-only PE helper as `ts4-codec-caller-evidence/inspect_native.py`; pass a DLL path as the collector’s first argument when reproducing elsewhere. `branch-model.json` is an arithmetic-only model of the inspected caller branches, not a run of vendor code.

## 1. Concrete codec origin, with the dynamic boundary preserved

Constructor `0x89dcf0` installs primary vtable `0xd72268` at object+0 and registry interface vtable `0xd72450` at object+8 (`0x89dd21–0x89dd39`). Primary slot+8 is initializer `0x8a28f0`.

That initializer passes object+8 to direct global setter `0xae8430` (`0x8a2ad2–0x8a2add`). The setter stores its argument in global RVA `0xff2888`; getter `0xae6a60` returns that global. Later, the initializer constructs zlib with `0x8c0f70` and registers its pointer with code `0x5a42` through `0xae7730` (`0x8a2be4–0x8a2bff`). The registry stores pointers at interface+`0xe0` and matching 16-bit codes at interface+`0x120` (`0xae776a–0xae7775`).

Registry vtable `0xd72450` slot+`0xe0`, pointer RVA `0xd72530`, targets lookup `0xae60c0`. That leaf function walks these two arrays and returns the pointer matching the requested code. The base-manager vtable `0xd883c8` has the same lookup at its slot+`0xe0`.

DBPF helper `0x8a84b0` uses its object's manager pointer at +`0x158`, or falls back to the global getter when null, and calls selected-manager slot+`0xe0` at `0x8a8531`. **The concrete class above supports the zlib edge; the live value/type of either manager pointer is not proved.** Alternative manager implementations stop at that virtual boundary. No arbitrary slot+`0xe0` call is silently treated as this lookup.

Zlib factory installs vtable `0xd73650`. Slot+`0x10` targets decode `0x8c0fd0`; slot+`0x18` targets preliminary check `0x8c10c0`. The latter requires source length >= 8, first byte `0x78`, and the two-byte header divisible by 31 (`0x8c10c0–0x8c10f3`). Passing it does not prove a complete stream or correct checksum/output length. The qualification corpus’s CMF `0x08` small-window family exercises the bare decode wrapper but is rejected by this DBPF precheck. Valid `0x78` headers with checksum corruption or a short actual output can pass the precheck.

Evidence: `manager-origin.txt`, `zlib-contract.txt`, vtable records in `evidence.json`.

## 2. DBPF index lengths reach allocation and decode capacity

The package header code is the previously established DBPF/DBPP validator `0x8aa2e0`. Its package-index read reaches `0x8c7f70` directly at `0x8aa5df`. For the ordinary 32-bit index layout, the parser reads the entry offset, stored-size word, following decoded-size word, and optional compression word at `0x8c80db–0x8c8168`. It preserves both lengths through compact encoding (`0x8c8337–0x8c8361`) or an out-of-line pair (`0x8c847e–0x8c848a`). The complete parser also supports extended encodings; the report does not claim to qualify every malformed extended-index case.

Direct lookup `0x8c6d30` returns a normalized record at index-object+`0x90`:

- +`0x00`: resource file offset, written at `0x8c6df8–0x8c6dfc`
- +`0x08`: stored/input length C, written at `0x8c6e1f` or `0x8c6e40`
- +`0x10`: decoded/output length U, written at `0x8c6e4b`
- +`0x18`: codec identifier; compressed-bit path writes `0x5a42` at `0x8c6e74–0x8c6e86`

Resource-read implementation `0x8a9e20` directly calls this lookup at `0x8a9e9e`. On its compressed/decode-requested branch:

1. At `0x8a9fc2–0x8a9fc6`, it requests an output allocation of U through the selected allocator; the returned pointer becomes `r15`.
2. At `0x8aa001–0x8aa01e`, it requests a source allocation of C, then reads C bytes through direct `0x8aa240` at `0x8aa04a`.
3. At `0x8aa053–0x8aa070`, it calls `0x8a84b0` with codec code, source pointer, C, U as the fifth argument, and output pointer as the sixth.
4. `0x8a84b0` supplies that U as decode capacity at `0x8a85c0`, immediately before actual decode at `0x8a85c8`.

The allocation claim is about **requested size**, not allocator implementation, actual usable size, rounding or zero-initialization. Allocator virtual targets remain unproved here. No destination-clearing operation appears in this caller before decode.

The zlib wrapper reduces capacity and input length to 32 bits (`0x8c1040`, `0x8c104d–0x8c105e`). Thus ordinary U < 2^32 reaches the decoder unchanged; for a larger extended length the effective zlib capacity is U modulo 2^32, although the caller's allocation request and published length are 64-bit. Larger-length behavior is not qualified.

Evidence: `dbpf-header-index.txt`, `dbpf-decode-caller.txt`, `zlib-contract.txt`.

## 3. Two different checks: size query versus actual decode

In `0x8a84b0`, after the codec's preliminary check:

- Size-query decode at `0x8a858d` gets a null destination and zero capacity. At `0x8a8595–0x8a859e`, its result must be `-1` **or** exactly U.
- Zlib's null-destination result is always `-1`; no inflate occurs for that call (`0x8c0ff3–0x8c0ff6`, `0x8c108b`). Consequently the query does not verify zlib output size.
- The actual decode call at `0x8a85c8` is followed by `test rax,rax; je failure`; success is set at `0x8a85d0`. There is **no comparison against U and no rejection of -1** on this result.
- The zlib wrapper accepts only inflate return 1, returns actual 32-bit total_out on that outcome, and otherwise returns 64-bit -1 (`0x8c1067–0x8c108b`).

For an otherwise admitted source and non-null destination, the helper therefore classifies:

- actual result U > 0: true
- actual result T with 0 < T < U: true
- actual result -1: true
- actual result 0: false, including a successful bare-wrapper empty decode; generic earlier zero-source/query-zero shortcuts are separate, and zlib’s admitted input has length >= 8 and query result -1

A valid stream whose actual output equals correctly declared U has no logical [T,U) tail. The tail case concerns a mismatch between metadata and actual output, or a future replacement writing additional bytes within supplied capacity. A complete failure or late failure can also leave output bytes even though the wrapper returns -1. These are distinct cases; this report does not claim they appear in normal packages.

Evidence: `dbpf-decode-caller.txt`, `zlib-contract.txt`, `branch-model.json`.

## 4. Full metadata length is retained and readable

After helper true, `0x8a9e20` frees the temporary compressed input and constructs resource `0x8c5bd0` with output pointer r15 and **U reloaded from record+0x10** (`0x8aa0b3–0x8aa0ca`). It does not have the actual decode byte count: the helper returned only a boolean. The resource is retained/cached and written to the caller's output pointer at `0x8aa0fe`.

The constructor creates an embedded stream at resource+`0x38` and directly calls `0xaf21c0`, passing the existing buffer, U and a true ownership/reference flag. That directly calls `0xaf25e0`. The true-flag branch retains the supplied buffer (`0xaf266c–0xaf2674`); the backing record stores it at +`0x10` (`0xaf26fe`). It records U as stream length/capacity at +`0x30`/+`0x38` (`0xaf275a–0xaf2771`), with position zero. This path does not clear or replace the buffer contents.

The embedded stream's installed vtable `0xbfcea8` provides:

- slot+`0x38` → `0x40460`, returns stored length U
- slot+`0x60` → `0xaf23c0`, reads min(requested, U − position) bytes from the retained buffer and advances position

The outer resource's stream-interface vtable `0xd73aa0` has proven forwarding thunks `0x8c5e80` and `0x8c5ea0` to those embedded-stream slots. This proves the bytes up to the original metadata length are available through the constructed stream. It does **not** prove every downstream reader requests the tail, or that this path is used in a running game.

Evidence: `published-resource.txt`, vtable records in `evidence.json`.

## 5. Limits and replacement consequence

Other inspected blocks at `0x8b8066–0x8b806c` and `0x8b927a–0x8b9280` require actual decode return to equal supplied capacity. Their code-selection branches include RefPack construction and a dynamic manager lookup; they are recorded as contrasts, not as proof of which live zlib path runs. Helper `0x8b0ce0` has the same nonzero-result pattern as `0x8a84b0`, but its caller/manager chain was not fully established in this pass.

Therefore:

- Preserve the observed wrapper return contract and treat full-capacity output state/failure writes as potentially observable until the active consumer paths are qualified.
- Do not waive zlib-ng full-buffer mismatches on the assumption that consumers only see total_out or always discard failure output.
- Do not silently “repair” the caller's -1 handling or impose strict length equality as part of a drop-in decoder replacement; that would change behavior.
- The remaining live-path, allocator-state, malformed-input and post-total_out-read questions require separately authorized investigation. Static evidence supplies a counterexample to blanket unobservability; it does not supply live prevalence or performance measurements.

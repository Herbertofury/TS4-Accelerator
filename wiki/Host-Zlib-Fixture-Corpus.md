> **Historical research retained from the prior live Wiki.** This page preserves its original findings, experiments and limitations; it does not certify the 0.7.1-dev.1 candidate. See [Development Checkpoint](https://github.com/Herbertofury/TS4-Accelerator/wiki/Development-Checkpoint) for current source lineage and open acceptance gates.

# Reusable host-zlib fixture corpus

Run `python build_and_test.py` with Python's standard library. The script creates small owned fixtures and validates them with the host `zlib` module. No vendor binaries, ctypes/FFI, candidate decoder packages, downloads or installations are used.

## Verified environment and results

- Python: CPython 3.12.14
- Host zlib: compile version 1.3.2; runtime version 1.3.2
- 221 fixture files; 913,532 compressed/input bytes total
- 171 expected-success cases and 31 expected-rejection cases passed
- 19 observation-only mutations/policy probes recorded
- Observations: 172 complete streams, 35 zlib errors, 14 incomplete streams
- 30 capacity records: 26 positive-capacity observations, 4 explicitly unrun native-zero-capacity cases
- Generator repeated independently in memory; every host case repeated; separate process regenerations produced identical manifest/results hashes
- Every fixture's length and SHA-256 verified against manifest.json

The final counts overlap: the 19 observation-only cases contribute to the 172/35/14 observation categories. They are not claimed as predetermined accept/reject assertions.

## What this establishes

Positive controls decode correctly: the hand-built singleton end-of-block stream produces empty output, and singleton-distance control produces AAAA. Their one-bit wrong-branch mutations fail in this host. Both empty-distance-table-used variants and a missing-end-of-block table also fail. Hamming-distance assertions verify that each wrong-branch mutation differs from its control by exactly one bit.

The 256-byte-advertised-window/distance-300 fixture and its 32-KiB control both produce 303 A bytes here. Their bodies and checksums are identical. This is an observed host acceptance policy, not evidence about the game's strictness.

Trailing junk and concatenated streams return the first stream's output with the exact suffix in unused_data. Output smaller than positive capacity succeeds. Too-small positive capacities return incomplete/eof-false observations in this Python interface. Malformed headers, checksum failures, dictionary-required streams and proper truncated prefixes have explicit controls or recorded rejection outcomes.

## Limits

This is host zlib 1.3.2, **not the bundled game's 1.2.7 implementation**, libdeflate, zlib-ng or zlib-rs. Candidate acceptance predictions remain untested.

One Python decompressobj.decompress call is not proof of one native inflate(Z_FINISH) call. Python can drive its underlying stream implementation differently and does not expose the same raw statuses. No native reset, allocator behavior, pointer layout or call-thread behavior was tested.

Every call uses wbits=15 and a positive max_length no greater than 131,072 bytes; input is also capped at 131,072 bytes. No flush or unbounded decompression is used. Known valid fixture payloads are at most 65,537 bytes. Python's max_length=0 means unlimited, so native zero-capacity tests are recorded as unrun rather than misrepresented.

The interface does not expose partial output returned before a raised zlib.error; no claim is made that failure leaves output unchanged. Likewise, this corpus cannot prove whether a host caller observes destination slack or partial failure writes.

Native alignment/guard-page/overflow/overlap/allocation-failure, candidate context reuse, concurrency/teardown, CPU dispatch/build matrix, fallback side effects and live resource/caller tests are explicitly unrun in the 24-family coverage map. Block/window coverage is a basic subset, not exhaustive fuzzing. No game speed was measured.

## Files

- build_and_test.py: deterministic generator and bounded host-reference test script
- fixtures/: reusable input bytes; no vendor data
- manifest.json: fixture hashes, expectations, payload hashes, environment and coverage
- host-results.json: per-case and capacity observations, summary and context isolation check
- verification.json: separately checked generation/hash results
- SHA256SUMS: artifact checksums, excluding itself

Hash reproduction is expected under the recorded Python/zlib environment. Hand-assembled fixtures are library-independent; compressed generated fixtures may change with another compressor version. Keep the supplied manifest as the corpus identity when testing candidates rather than silently treating regeneration under a new host as identical.

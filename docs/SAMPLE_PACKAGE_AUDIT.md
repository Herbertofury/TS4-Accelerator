# Real-world CAS package audit

Three user-supplied custom-content packages were examined read-only. Their package bytes are **not** included in this repository. Only hashes, structural facts, and regression contracts are retained.

## Package-level findings

| Package | SHA-256 | Bytes | Resources | Resource mix | Compression |
|---|---|---:|---:|---|---|
| `ROTTENMOTHBOY MYO GLASSES.package` | `abdefcb677b02ba4169dd96ace569c6e164db1f7831d08820c2362ffd8e5d0a0` | 302,747 | 29 | 9 CASP, 9 LRLE, 8 GEOM, 2 THUM, 1 GEOM reference | 20 zlib, 9 raw |
| `ROTTENMOTHBOY BON-BON GLASSES.package` | `1d92f44c4d3d6538b48c6664d42c73036b3f0f13b9ed8bfe09dd75beb2d4f491` | 527,067 | 25 | 7 CASP, 7 LRLE, 8 GEOM, 2 THUM, 1 GEOM reference | 18 zlib, 7 raw |
| `ROTTENMOTHBOY CYCAD EYES.package` | `268b8aa573d6a6fbe20270d843a331f1f1918da4eb7b7c330d3b3ccddabad7c9` | 581,188 | 30 | 14 CASP, 14 LRLE, 2 THUM | 30 zlib |

All three are DBPF 2.1 packages with index version 0.3, an index at the end of the file, index flags `0x0`, extended index entries, zeroed reserved header words at bytes 48–59, and exact index consumption.

The current Sims 4 DBPF 2.1 reference documents header bytes 48–59 as unknown/unused. The auditor records those three words but does not reinterpret them using older DBPF 1.x hole-table semantics.

Exact shared payload ranges under distinct TGIs are valid and accepted; the generated writer copies each logical resource independently. Partial overlaps remain unsafe and force passthrough.

## Structural checks performed

For every one of the 84 entries, the audit checked:

- header and index bounds;
- plausible index size for its flags and entry count;
- exact index cursor termination with no trailing or missing index bytes;
- resource range arithmetic and file bounds;
- no resource overlap with the DBPF header or index;
- no partial resource-to-resource payload overlap;
- unique TGI within each package and across this three-package set;
- uncompressed stored-size consistency;
- zlib stream EOF, absence of trailing stream data, exact decoded size, and SHA-256;
- stored payload SHA-256;
- preserved compression type and committed field;
- known payload signatures after decoding.

Observed decoded signatures were consistent with the declared resource types:

- LRLE: `LRLEV002`;
- thumbnail: JPEG/JFIF;
- CASP: versioned CAS-part payload;
- GEOM and GEOM reference: versioned geometry payloads.

Each package contains one pair of byte-identical thumbnail resources under different TGIs. This is valid shared content, not a duplicate-TGI conflict. The accelerator deliberately does not collapse such entries.

All six thumbnails were independently decoded as valid 104×148 RGB JPEG/JFIF images. Within each package, the two thumbnail TGIs decode to identical image bytes.

## Independent merge round trip

An independent Python oracle rebuilt all 84 ordered entries into one front-indexed DBPF using the same lossless rules as the Rust writer, then reparsed the result.

Result:

- 84 of 84 ordered TGIs unchanged;
- 84 of 84 stored payload hashes unchanged;
- 84 of 84 decoded payload hashes unchanged where decoding is defined;
- stored and uncompressed sizes unchanged;
- compression and committed fields unchanged;
- zero duplicate TGIs in the generated shard;
- generated index consumed exactly.

This does not replace the native Rust/MSVC build and game test. It independently proves that these concrete package layouts survive the intended transformation without payload rewriting.

## Hardening prompted by the samples

The production parser now rejects a package from merging when a nonempty payload:

- overlaps the DBPF header;
- overlaps the DBPF index;
- partially overlaps another resource payload; or
- is marked uncompressed while stored and uncompressed sizes disagree.

Rejected packages remain byte-for-byte passthrough. The parser-cache domain and generated-shard format were both bumped, preventing older acceptance decisions or generated layouts from being silently reused.

The load-order proof now independently rejects any planned merge shard containing a repeated TGI, even if a future planner regression attempts to place conflicting packages together. Generated-shard verification repeats the duplicate-TGI check after writing.

## Reproduce locally

```powershell
python tools/deep_package_audit.py --self-test
python tools/deep_package_audit.py --json audit.json "one.package" "two.package"
```

For a byte-copy round-trip proof:

```powershell
python tools/deep_package_audit.py `
  --roundtrip-merge "$env:TEMP\audit-roundtrip.package" `
  --json audit.json `
  "one.package" "two.package"
```

The auditor is read-only unless an explicit `--roundtrip-merge` output path is provided. The output is a generated test shard and should not be installed as a mod.

# English documentation and privacy audit

Audit date December 7, 2026. Scope is the current tracked working tree of the
published Engine R P01 repository. Historical commits, immutable release archives,
other branches and external lab archives are outside this change.

## Documentation

Unique Russian-language reports have been translated to English. Duplicate Russian
README files and the Russian user-guide tree have been removed. References now
point to the English documents. Documentation maintenance rules require English.
Commands, runtime symbols, run IDs and aggregate measurements remain available.
The handoff test now recognizes the English next-step heading.

A machine translation supplied the first draft. Technical terms, numeric
associations, tables and links were checked and corrected. Numeric-only table
cells use English decimal notation. Old private archive references are relative,
anonymized evidence identifiers and do not imply that the archives are supplied.

## Privacy findings and action

The obsolete Wave 14 runtime at the repository root contained an embedded private
compiler path with a lab user name. The old runtime and its companion launcher
were removed from the current tree. Checksum metadata and the README now direct
users to the P01 package. Shared dependency DLLs remain available for source builds.

A historical performance report also included local archive-root paths. Those
were replaced by anonymous archive-root descriptions. Evidence IDs were retained
and Russian archive labels were translated to English aliases.

The text scan covered private user and host identifiers, local machine paths,
private network addresses, common credential formats, private-key headers and
wallet patterns. Remaining matches were a public GitHub noreply identity, a
synthetic test IP and a generic example path in source comments. They are not
private machine data. The remaining tracked DLLs and format constants did not
match the checked private-identity or credential signatures. This scan does not
constitute proof that arbitrary secrets cannot exist in binary data.

## Validation and release boundary

The Python tool suite and isolated HW-04 analyzer tests passed, 87 tests total.
All 11 xtask checks passed, including asset policy and documented-switch coverage.
Local Markdown destinations and heading anchors were checked. No Cyrillic remains
in tracked text files. CSV measurements, Rust runtime sources, Cargo manifests,
Cargo.lock and CI configuration were not changed.

The P01 release package and its pinned checksum remain unchanged. Run P01 using
[Start-P01.cmd](../../Start-P01.cmd), or follow the [build guide](../../README.md).
Removing a file from the current tree does not erase it from prior commits.
History was preserved. Any history rewrite requires a separate coordinated action.

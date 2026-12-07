# Documentation maintenance

The owner has selected English as the only maintained documentation language.
This supersedes the earlier requirement to publish English and Russian together.

- Keep the root README, build instructions and affected user guides consistent.
- Keep unique research reports, negative results, tables and reproducibility details.
- Update links and heading anchors when translating or moving documents.
- Keep native and generated FPS separate. Preserve measurement windows, scene
  differences and uncertainty. Do not describe a single run as a causal result.
- Keep compiler commands, flags, identifiers, numeric results and CSV data intact.
- Link to checksum manifests for executable identity. Distinguish the published
  rebuild from the laboratory executable used for performance measurements.
- Keep game files, derived resources, raw logs, traces, private machine paths,
  host addresses and credentials out of Git. Follow [asset policy](asset-policy.md).
- Update the status and experiment registry when a result changes. Historical
  branch names and aggregate run IDs identify evidence, not available lab access.

The repository root contains the previous Wave 14 executables for compatibility.
Use the root README for the current P01 release and source-build instructions.

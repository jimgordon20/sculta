# Handoff

## Goal
Fix the confirmed bugs among the open upstream issues (base: v0.5.1, 6b63c23). Nothing is committed yet.

## Done
- Python API: #956, #957
- Geometry and script language: #917, #928, #920 (warning + docs), #921 (`along="normals"`), #922, #924, #934, #945, #958
- sculta-cad: #912, #913, #914, #916

## Files modified
- python/sculta_api/__init__.py, python/tests/test_sculta_api.py
- crates/sculta-core/src: curves.rs, export_opts.rs, mesh.rs, ops.rs, scene.rs, spatial.rs, uv.rs
- crates/sculta-lang/src/pipeline.rs
- crates/sculta-cad/src: joints.rs, step_import.rs, trimmed_solid.rs, workplane.rs
- docs/reference/language-and-formats.md
- New tests: crates/sculta-core/tests/hull_order.rs, crates/sculta-lang/tests/reported_issues.rs, crates/sculta-cad/tests/reported_issues.rs, crates/sculta-cad/tests/fixtures/cylinder_rim_notch.step

## Next step
Commit to a branch, push to the fork, and comment on the upstream issues. Upstream takes issues only, no pull requests.

## Open points
- `wasm/sculta.wasm` is not rebuilt, so the npm/Node version still has the Rust bugs. Upstream rebuilds it at release.
- #917: a 12+ sided polygon typed as a point list is still treated as a circle.
- `fs_roots::tests::mcp_root_args_reject_unknown_flags` fails on Windows with or without these changes (needs `/tmp`).
- Not started, feature requests: #919, #927, #946.

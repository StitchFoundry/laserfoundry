Progress lives in [`ROADMAP.md`](ROADMAP.md) (stage and dated log); the ranked work list is [`docs/gaps.md`](docs/gaps.md).

**Nightly sweep 2026-12-22:** no reported bugs to triage; Audit on main green (2026-12-21); filed #224 (DXF out-of-range coordinates made saved projects unopenable).
Fixed #224 in this PR (`import_dxf` skips non-finite / beyond-1 km paths); `cargo xtask ci` run locally.

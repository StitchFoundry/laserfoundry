Progress lives in [`ROADMAP.md`](ROADMAP.md) (stage and dated log); the ranked work list is [`docs/gaps.md`](docs/gaps.md).

2026-12-22: issue 151, custom sheet size in the Nest panel. Left: save the choice in the project, pick a corner, per-sheet export (needs a go-ahead).

2026-12-23: issue 176, share image slice 1 (`file.share_image`, 1080x1080 / 1080x1350 PNG). Left: footer and its switch, clipboard, menu button, pictures.

2026-12-30 nightly sweep: main green (`cargo xtask ci`); `cargo audit` found zbus/zvariant advisories, filed as #236 and fixed here by a lock-file update.
Left: the unmaintained zbus_names/zvariant warnings (no fixed release yet).

2026-12-31 nightly sweep: main green (`cargo xtask ci`), `cargo audit` clean apart from the known unmaintained warnings; filed #238 (serial line buffer) and fixed it here.
Left: the browser serial inbox can still cut the start of a line when it overflows.

# FlowerPod

Work in Rust under `src/`. Keep platform calls in `device.rs` and the audio output adapter. The host build shares layout, storage, codecs and feed handling with the app.

- Run `python tools/prepare.py` once from this checkout. The pinned SDK and optional tour assets belong under `build/`.
- Run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked`. For device changes, build ARM64 and follow [the emulator checks](docs/testing.md).
- Before a release, run the [Store checks](docs/testing.md#check-a-store-release) and use `python tools/release.py`. Keep personal tour builds out of GitHub releases.
- Use a disposable test library. Keep private feeds, logs, OPML, captures, downloaded covers, episode audio, build output and SDK checkouts out of Git.
- Keep search explicit. Never send a pasted feed URL to a search directory. Preserve the previous local state if a refresh or download fails.
- Test parser changes with a small fixture. For UI work, check empty, loaded and error states at 720 × 1600. Preserve the shared VioletOS keyboard and reduced-motion setting.
- Document new feed tags and platform assumptions in [the support notes](docs/design.md).

# Testing FlowerPod

## Standalone checkout

Use the Windows toolchain described in the [README](../README.md). Cargo needs the pinned SDK. If you built v0.1.1 here, move the old `build/sdk` directory aside before preparing v0.1.2. From the FlowerPod checkout run

```powershell
python tools/prepare.py
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked --features store
python -m unittest discover -s tools -p "test_*.py" -v
```

The default suite runs without network access once dependencies are installed. It covers feed parsing, bad inputs, OPML, playback controls, queue transitions, storage recovery, offline conversion, gesture handling and layout. The small MP3 test fixture is a synthetic 413 Hz tone. Recreate it with FFmpeg if needed.

```powershell
ffmpeg -f lavfi -i "sine=frequency=413:duration=4:sample_rate=44100" -af "volume=0.1" -c:a libmp3lame -b:a 32k assets/test/pulse.mp3
```

## Check a Store release

Run `python tools/release.py` with the ARM64 Rust target and the Rust documentation component installed. It builds the Store app and stages three files under `build/release/`.

- `flowerpod-aarch64.elf` includes the permission prompt. The script checks the SDK’s loader rules, the Store size limit and the absence of local cover files and build paths.
- `FlowerPod-notices.zip` contains third-party notices and the decoder sources verified against `Cargo.lock`.
- `SHA256SUMS` lists the two file hashes.

Attach all three files to a GitHub release tagged at the tested commit. Check the [Violet Store release rules](https://github.com/Immortal-Protocols/VioletOS/blob/main/docs/store-releases.md) and verify the uploaded hashes. In a fresh ARM64 profile, install through Store, follow a show and restart the emulator. Check that the show and queue return. Running `app test` in that profile would replace the Store download with a local build.

### Check the icon on stock VioletOS

1. Open FlowerPod once. Check the [16 × 16 flower](media/flowerpod-dots.svg) on Home and the Store detail page, then the [9 × 9 flower](media/flowerpod-small.svg) in Store search. A fresh Store listing uses a dotted arrow until the first launch.
2. Turn off **Library → Settings → Flower icon**. Restart the emulator and confirm that the system icon stays in place.
3. Draw a different icon for FlowerPod in the VioletOS **Icons** app. Reopen FlowerPod and check that Settings says **Your custom drawing is in use**. Home should still show your drawing.

## Check public feeds and render the gallery

These opt-in checks request public search results, RSS, artwork, chapters and transcript metadata. They do not request episode audio. Run them in this order.

```powershell
python tools/prepare.py --tour
cargo test --locked live_search_and_publishers -- --ignored --nocapture
cargo test --locked live_gallery -- --ignored --nocapture
cargo test --locked render_catalog -- --ignored --nocapture
Start-Process .\tools\gallery.html
```

The gallery uses the app's native views with illustrative playback positions and phone frames. Generated screens are under `build/screens`. Feed counts and episode availability can change.

### Rebuild the README media

After `live_gallery`, the recorder can simulate taps on the same controls used on the phone. It opens the tour, jumps to a chapter and compares download sizes. It stops before downloading audio. Install Chrome, Python Playwright and FFmpeg for the export. If Gifsicle is on the path, the exporter also compresses the GIFs.

```powershell
$env:FLOWERPOD_RECORD = '1'
try { cargo test --locked render_catalog -- --ignored --nocapture }
finally { Remove-Item Env:FLOWERPOD_RECORD }
python tools/walkthrough.py
```

Review the finished Moto G Play 2024 mockups and GIFs in `docs/media`. Keep the intermediate frames and publisher files under `build/`. Check the chapter timestamp in the README against the recording before committing new media.

## Windows emulator workspace

The local development workspace supplies `violet.cmd` and a prepared ARM64 guest. Put this checkout at `apps/flowerpod`, then switch to the workspace root.

```powershell
python apps/flowerpod/tools/prepare.py --tour
.\violet.cmd emulator start
.\violet.cmd app test flowerpod
.\violet.cmd app run flowerpod
.\violet.cmd emulator view
```

`app test` installs the local development executable and enters a sample RSS address without submitting it. Use a disposable v21 profile for that command. On the newer guest, install through Store for playback tests. The raw Windows CLI install can run from memory without an audio grant, while [Store packages the ELF with its permissions](https://github.com/Immortal-Protocols/VioletOS/blob/d7a09d8ff56c20ff4ce3fea7d662543e32ea2850/apps/open/store/src/github/single_app.rs).

VioletOS may ask for network permission when FlowerPod loads covers or refreshes feeds. To launch the installed copy, open **FlowerPod** in the viewer or run `app run flowerpod`.

### FlowerPod v0.1.2

We ran the same Store executable on ARM64 QEMU for [VioletOS v21](https://github.com/Immortal-Protocols/VioletOS/commit/33d6780a8e147039d97d0bb635d439091033dc71) and [main at d7a09d8](https://github.com/Immortal-Protocols/VioletOS/commit/d7a09d8ff56c20ff4ce3fea7d662543e32ea2850). We used three synthetic MP3s with different tones, a simulated wired jack and the [upstream Bluetooth headset](https://github.com/Immortal-Protocols/VioletOS/blob/d7a09d8ff56c20ff4ce3fea7d662543e32ea2850/tools/emulator/headset.py).

| Check | v21 | Newer build |
| --- | --- | --- |
| Upgrade from v0.1.1 with a follow, two queued episodes and three downloads | Preserved the library and position | Preserved the library and position |
| [Search and RSS actions](../test.json), exact URL entry, Reduce motion | Passed | Passed |
| Play behind Home, unplug wired headphones, reconnect, resume manually | Passed | Passed |
| Bluetooth Play, Pause, Next, Previous and connection loss | No system support. Setting hidden | Passed behind Home |

After publishing, we updated v0.1.1 through Store on both builds and played a downloaded episode. On v21 we used **Update** on the listing. In the redesigned Store we used **Information → Version → Update** and matched the verified receipt to the [release checksum](https://github.com/JSuttHoops/FlowerPod/releases/download/v0.1.2/SHA256SUMS).

To repeat the headset test, pause and move forward 30 seconds, then back 15. Repeated Play commands should keep playing. Turn on **Library → Settings → Skip whole episodes** and switch to the second episode and back. Check that the queue returns to its original order. Drop Bluetooth while playing, reconnect and wait before pressing Play. The local speaker should stay silent. We decoded the headset capture to check the episode order and measured zero additional local frames during Bluetooth playback and loss.

On the wired path, the emulator accepted about 0.2 seconds of additional audio after unplugging. This includes jack detection and buffered sound. Real headphones, speaker output and screen-off behavior need handset tests.

### Earlier emulator checks

- Installed [v0.1.0](https://github.com/JSuttHoops/FlowerPod/releases/tag/v0.1.0) through **Store → FlowerPod → Get** on a blank ARM64 profile. The followed show and queue survived a full reboot. **Last Store install** retained the release tag, source commit and verified SHA-256. A fresh Windows checkout of the tag reproduced the app and notices archive byte for byte.
- Before release, one profile reported a VioletOS filesystem I/O error and lost the latest follow on reboot. FlowerPod now retries once and lets you tap the warning to retry again. The host tests cover both temporary and persistent write failures.
- Replayed the introduction from **Library → Settings**. The covers stayed upright around the flower. With **Reduce motion** on, the screen stopped redrawing while idle and the controls still worked.
- Went through onboarding, followed shows, submitted an Apple search and loaded a feed by URL. Checked *Acquired* chapter navigation and transcript search using real publisher metadata.
- Reordered the queue, tested Undo, added a bookmark and checked progress after restarting the emulator. Imported nine new subscriptions plus a duplicate into a library of four. The exported OPML held 13 distinct URLs.
- Used [LibriVox’s public-domain Gettysburg Address recording](https://librivox.org/rss/389) for streaming and offline playback. Tested pause, seek, speed, end-of-episode sleep and playback while Home was in front for 20 seconds.
- Saved Original, Balanced and Efficiency copies individually and played the converted files. A short recording of about 804 KB produced roughly 812 KB in Balanced and 410 KB in Efficiency. The picker points out when conversion would increase storage.

The Windows viewer does not relay guest sound. These checks use decoder output, stream state, playback position and the guest audio device. Listen on a handset before judging sound quality, interruptions, screen-off behavior and power use.

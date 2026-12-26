# Testing FlowerPod

## Standalone checkout

Use the Windows toolchain described in the [README](../README.md). The SDK must be prepared before Cargo can resolve its local path. From the FlowerPod checkout run

```powershell
python tools/prepare.py
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The default suite runs without network access once dependencies are installed. It covers feed parsing, bad inputs, OPML, playback controls, queue transitions, storage recovery, offline conversion, gesture handling and layout. The small MP3 test fixture is a synthetic 413 Hz tone. Recreate it with FFmpeg if needed.

```powershell
ffmpeg -f lavfi -i "sine=frequency=413:duration=4:sample_rate=44100" -af "volume=0.1" -c:a libmp3lame -b:a 32k assets/test/pulse.mp3
```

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

Review the finished Moto G Play 2024 mockups and GIFs in `docs/media`. Keep the intermediate frames and publisher files under `build/`. Check the chapter title and time in the README against the current feed before committing new media.

## Windows emulator workspace

The local development workspace supplies `violet.cmd` and a prepared ARM64 guest. Put this checkout at `apps/flowerpod`, then switch to the workspace root.

```powershell
python apps/flowerpod/tools/prepare.py --tour
.\violet.cmd emulator start
.\violet.cmd app test flowerpod
.\violet.cmd app run flowerpod
.\violet.cmd emulator view
```

`app test` reinstalls the app and drives the keyboard and RSS screen. It enters an example address without submitting it. A populated profile may ask for network permission while refreshing. For normal use, open **FlowerPod** in the viewer or run `app run flowerpod`. Use `app dev flowerpod` to rebuild and reinstall.

### Checks completed in the emulator

- Replayed the introduction from **Library → Settings**. The covers stayed upright around the flower. With **Reduce motion** on, the screen stopped redrawing while idle and the controls still worked.
- Went through onboarding, followed shows, submitted an Apple search and loaded a feed by URL. Checked *Acquired* chapter navigation and transcript search using real publisher metadata.
- Reordered the queue, tested Undo, added a bookmark and checked progress after restarting the emulator. Imported nine new subscriptions plus a duplicate into a library of four. The exported OPML held 13 distinct URLs.
- Used [LibriVox’s public-domain Gettysburg Address recording](https://librivox.org/rss/389) for streaming and offline playback. Tested pause, seek, speed, end-of-episode sleep and playback while Home was in front for 20 seconds.
- Saved Original, Balanced and Efficiency copies individually and played the converted files. A short recording of about 804 KB produced roughly 812 KB in Balanced and 410 KB in Efficiency. The picker points out when conversion would increase storage.

The Windows viewer does not relay guest sound. These checks use decoder output, stream state, playback position and the guest audio device. Listen on a handset before judging sound quality, interruptions, screen-off behavior and power use.

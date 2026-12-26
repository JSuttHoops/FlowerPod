# <img src="docs/media/flowerpod.svg" alt="" width="40" height="40" align="middle"> FlowerPod

FlowerPod is a podcast player for VioletOS, written in Rust. Follow shows, build a queue and download episodes for offline listening. Your library stays on the phone. You don't need an account, API key or FlowerPod server.

[![FlowerPod on three Moto G Play 2024 mockups showing new episodes, the full-screen player and the queue.](docs/media/listening.png)](docs/media/listening.png)

*The Rust app rendered these screens with real podcast artwork and example listening positions. We've tested FlowerPod in the ARM64 VioletOS emulator on Windows. Sound quality, screen lock and battery use still need handset tests.*

## Install from Violet Store

1. Open **Store** on an ARM64 Violet Phone and search for **FlowerPod**.
2. Select **FlowerPod by JSuttHoops** and tap **Get**. If the search comes up empty, choose **Add an app** and enter `github.com/JSuttHoops/FlowerPod`.
3. Open FlowerPod and allow internet access to load cover art, search, refresh feeds and stream episodes.

FlowerPod [uses the network and audio output](manifest.txt), even if Store displays “It uses nothing of the phone.”

Store shows a dotted arrow until you first open FlowerPod. If you have a free icon slot, FlowerPod adds its [dotted flower](docs/media/flowerpod-dots.svg) to Home and Store automatically. It keeps any icon you drew. To free the slot, turn off **Library → Settings → Flower icon**.

The [latest release](https://github.com/JSuttHoops/FlowerPod/releases/latest) includes the same `flowerpod-aarch64.elf` file and its checksum. Use **Update** in Store for new versions.

## What is VioletOS?

[VioletOS](https://github.com/Immortal-Protocols/VioletOS#violetos) is the open-source operating system for the [Violet Phone](https://tellviolet.com/). It runs directly on supported versions of the Moto G Play 2024 and Moto G Pure. FlowerPod uses the system keyboard, network connection and audio output. You can try it in the [emulator](docs/testing.md#windows-emulator-workspace) without a phone.

## Start listening

<p align="center">
  <a href="docs/media/intro.gif"><picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/media/welcome.png"><img src="docs/media/intro.gif" width="32%" alt="Six podcast covers orbit the FlowerPod logo. Choose Tech and Business to find shows."></picture></a>
  <a href="docs/media/navigate.gif"><picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/media/chapters.png"><img src="docs/media/navigate.gif" width="32%" alt="Open the chapters panel and jump to a chapter at 16:40."></picture></a>
  <a href="docs/media/download.gif"><picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/media/efficiency.png"><img src="docs/media/download.gif" width="32%" alt="Compare storage estimates for Original, Balanced and Efficiency before downloading an episode."></picture></a>
</p>

Still images of the [welcome screen](docs/media/welcome.png), [chapters](docs/media/chapters.png) and [download options](docs/media/efficiency.png).

1. **Choose shows.** Pick topics to see suggestions and follow the shows you like, or skip straight to Home. In **Library → Settings**, choose **Replay introduction** to see the tour again or **Reduce motion** to keep the covers and flower still.
2. **Find a podcast.** Tap the magnifying glass to search [Apple Podcasts](https://developer.apple.com/library/archive/documentation/AudioVideo/Conceptual/iTuneSearchAPI/Searching.html) or use **Add RSS feed** to enter a feed URL. Open a show to search its archive, filter by season or browse the publisher's other shows.
3. **Build your queue.** Tap the queue button to add an episode. Press and hold a row for **Play next**, **Save** and more. Drag the handles in Queue to reorder episodes. You can turn on automatic queueing for individual shows.
4. **Play an episode.** Tap the mini player for full artwork, speed controls, 15-second rewind, 30-second skip, bookmarks and sleep timers. The lower panel holds chapters, notes and the queue. If the publisher provides a transcript, search it or tap a timed line to jump there.

## Downloads

Choose **Download** in episode details or the actions menu. FlowerPod starts with **Original**. Tap another quality to compare estimated sizes before you confirm.

| Quality | Audio on the phone | Approximate space per hour |
| --- | --- | ---: |
| Original | Publisher's file, unchanged | Depends on the feed |
| Balanced | Opus, 64 kbps stereo | 29 MB |
| Efficiency | Opus, 32 kbps mono | 15 MB |

**Efficiency** produces the smallest conversion. The picker warns you if the original is smaller. Converting audio on the phone uses processor time and still transfers the entire source file. Some publishers offer smaller source files.

Keep FlowerPod open while downloading. It writes one file at a time, up to 512 MiB per file. **Library → Downloads** shows the actual sizes. **Save** bookmarks an episode. **Download** stores the audio.

## Data and privacy

The Store build fetches the welcome screen’s covers from publishers. Apple receives searches you submit and your selected region. Publishers and their hosts can see requests for feeds, artwork, audio, chapters and transcripts. FlowerPod upgrades HTTP links to HTTPS. Servers that only support HTTP won't load.

Subscriptions, progress, queue order and preferences stay in local app storage. **Library → Settings → Import or export OPML** transfers subscriptions only. Preview an import before adding shows. Export replaces `/data/flowerpod.opml`. Keep the file private because feed URLs can contain access tokens.

If **Library not saved** appears, keep FlowerPod open. It tries again once. If the warning stays, check free space and tap the warning to retry. Closing the app before it saves can lose recent changes.

## Build on Windows

Install Git, Python 3.12 or later with pip, stable Rust and the Windows C++ build tools. Run these commands from the repository root.

```powershell
rustup target add aarch64-unknown-linux-musl
python tools/build.py --store
```

The script prepares the [pinned VioletOS SDK](https://github.com/Immortal-Protocols/VioletOS/tree/f463ad0a553aa2a6525db57d155348500a086d3d), installs Zig in the local build directory and checks the ARM64 executable at **`build/release/flowerpod-aarch64.elf`**.

For a personal build with cached covers, replace `--store` with `--tour`. That build writes `build/flowerpod`. To use a matching local VioletOS checkout, set `VIOLETOS_SRC` to its directory.

[Contribute](CONTRIBUTING.md) · [Run the emulator and tests](docs/testing.md) · [Feed support and background playback](docs/design.md) · [MIT license](LICENSE) · [Credits](CREDITS.md)

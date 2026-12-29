# <img src="docs/media/flowerpod.svg" alt="" width="40" height="40" align="middle"> FlowerPod

FlowerPod is a podcast player for VioletOS, written in Rust. Follow shows, build a queue and download episodes for offline listening. Your library stays on the phone. You don't need an account, API key or FlowerPod server.

[![FlowerPod on three Moto G Play 2024 mockups showing new episodes, the full-screen player and the queue.](docs/media/listening.png)](docs/media/listening.png)

*The Rust app rendered these screens with real podcast artwork and example listening positions. We've tested FlowerPod in the ARM64 VioletOS emulator on Windows. Sound quality, screen lock and battery use still need handset tests.*

## What’s new in [v0.1.2](https://github.com/JSuttHoops/FlowerPod/releases/tag/v0.1.2)

**Already on VioletOS v21?** In Store, tap the FlowerPod listing to open its details, then tap **Update**. You can keep your firmware, subscriptions, queue and downloads. The same ARM64 app also works with the [newer VioletOS build we tested](https://github.com/Immortal-Protocols/VioletOS/commit/d7a09d8ff56c20ff4ce3fea7d662543e32ea2850).

- **On both versions**, unplugging wired headphones pauses playback and saves your place. Plugging them back in keeps the episode paused until you press Play. You may hear a fraction of a second of buffered audio after unplugging.
- **On both versions**, the updated VioletOS keyboard works in search, show archives and transcripts. Word suggestions depend on the phone’s dictionary and keyboard language. RSS entry keeps the address as you type it. **Reduce motion** opens the keyboard without a slide.
- **On builds with Bluetooth media controls**, start an episode in FlowerPod and use your headset to play, pause, skip forward 30 seconds or go back 15 seconds, even from Home. Turn on **Library → Settings → Skip whole episodes** to move through the queue instead. A dropped Bluetooth connection pauses playback. Press Play when you’re ready to resume.

VioletOS v21 lacks the Bluetooth controls, so FlowerPod hides that setting. [See what we tested on each version.](docs/testing.md#flowerpod-v012)

## Install from Violet Store

1. Open **Store** on an ARM64 Violet Phone and search for **FlowerPod**.
2. Select **FlowerPod by JSuttHoops**. Tap **Get** on v21 or **Install** in the redesigned Store. If the search comes up empty, use **+** or **Add an app** and enter `github.com/JSuttHoops/FlowerPod`.
3. Open FlowerPod and allow internet and audio access when prompted. FlowerPod uses the network for covers, searches, feeds and streaming.

Store on v21 may say “It uses nothing of the phone.” FlowerPod requests network and audio output as listed in its [manifest](manifest.txt).

On v21, Store shows a dotted arrow until you first open FlowerPod. If you have a free icon slot, FlowerPod adds its [dotted flower](docs/media/flowerpod-dots.svg) to Home and Store automatically. It keeps any icon you drew. To free the slot, turn off **Library → Settings → Flower icon**.

**Updating an existing install?** Tap **Update** on the FlowerPod listing. If the redesigned Store shows **Open** while you're on an older version, scroll to **Information → Version** and tap **Update** under the newest version. You can check your installed version at the bottom of **Library → Settings**.

The [latest release](https://github.com/JSuttHoops/FlowerPod/releases/latest) includes the same `flowerpod-aarch64.elf` file and its checksum.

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

The script prepares the [pinned VioletOS SDK](https://github.com/Immortal-Protocols/VioletOS/tree/d7a09d8ff56c20ff4ce3fea7d662543e32ea2850), installs Zig in the local build directory and checks the ARM64 executable at **`build/release/flowerpod-aarch64.elf`**.

For a personal build with cached covers, replace `--store` with `--tour`. That build writes `build/flowerpod`. To use a matching local VioletOS checkout, set `VIOLETOS_SRC` to its directory.

[Contribute](CONTRIBUTING.md) · [Run the emulator and tests](docs/testing.md) · [Feed support and background playback](docs/design.md) · [MIT license](LICENSE) · [Credits](CREDITS.md)

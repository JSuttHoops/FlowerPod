# FlowerPod

FlowerPod is a native Rust podcast player for VioletOS. Follow shows, build a queue and keep episodes for a flight. The library lives on the phone. There’s no account, API key or FlowerPod server.

Tested in the Windows ARM64 VioletOS emulator. Handset playback, screen lock and battery use still need hardware testing.

## Start listening

1. Choose topics and follow shows from the starter list, or skip straight to Home. The tour includes *Upgrade*, *Connected*, *Cortex*, *Acquired* and other real shows. You can revisit it from **Library → Settings → Replay introduction**.
2. Tap the magnifying glass to search [Apple Podcasts](https://developer.apple.com/library/archive/documentation/AudioVideo/Conceptual/iTuneSearchAPI/Searching.html). Choose **Add RSS feed** to open a feed directly. Tap a show to search its archive, filter by season or browse the publisher’s other shows.
3. Tap the queue button to add an episode. Hold a row for **Play next**, **Save** and other actions. Drag the handles in Queue to change the order. Automatic queueing is opt-in for each show.
4. Tap the mini player for full artwork, playback speed, 15-second rewind, 30-second skip, bookmarks and sleep timers. Open the lower panel for chapters, notes and the queue. When the publisher provides a transcript, search it or tap a timed line to seek.

## Downloads

Choose **Download** from episode details or the actions menu. Tap a quality to compare estimated space, then confirm. The first choice is **Original**.

| Quality | Stored audio | Approximate space per hour |
| --- | --- | ---: |
| Original | Publisher’s file, unchanged | Depends on the feed |
| Balanced | Opus, 64 kbps stereo | 29 MB |
| Efficiency | Opus, 32 kbps mono | 15 MB |

Efficiency is the smallest conversion. If the publisher’s file is already smaller, the picker tells you. Converting on the phone still transfers the source file and uses processor time. Some feeds offer alternate source files.

Keep FlowerPod open during a download. The app writes one file at a time, with a 512 MiB limit per saved file. **Library → Downloads** shows the actual sizes. Saving an episode bookmarks it in the library. Downloading stores its audio.

## Data and privacy

Only submitted directory queries and the selected region go to Apple. Feed links, artwork, audio, chapters and transcripts come from publishers and their hosts, which can see requests. The app upgrades HTTP links to HTTPS. A server that only supports HTTP won’t load.

Subscriptions, progress, queue order and preferences stay in local app storage. **Library → Settings → Import or export OPML** uses `/data/flowerpod.opml`. Preview imports before adding shows. Export replaces that file and may include private feed tokens. Treat it as sensitive. OPML transfers subscriptions only.

## Build on Windows

Install Git, Python 3.12 or later with pip, and a current stable Rust toolchain with the Windows C++ build tools. From the repository root run

```powershell
rustup target add aarch64-unknown-linux-musl
python tools/build.py --tour
```

The script prepares the [pinned VioletOS SDK](https://github.com/Immortal-Protocols/VioletOS/tree/f463ad0a553aa2a6525db57d155348500a086d3d), installs Zig in the local build directory and checks the ARM64 executable. The output is **`build/flowerpod`**. The manifest requests internet and audio output.

`--tour` fetches small publisher covers for a personal build. Omit it on a clean checkout to build without bundled covers. The app can still fetch artwork as you browse. To build from a matching local VioletOS checkout, set `VIOLETOS_SRC` to its directory.

[Run the emulator and tests](docs/testing.md) · [Feed support and background playback](docs/design.md) · [Credits](CREDITS.md)

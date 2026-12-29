# Feed and playback support

The mobile app draws directly into a VioletOS canvas. The same Rust layout and hit regions drive the emulator and the preview gallery.

| Area | Responsibility |
| --- | --- |
| [App](../src/app.rs) | Navigation, playback decisions, queue, refresh and restoration |
| [Interface](../src/ui.rs) | Home, show details, player, sheets, transcript, library and settings |
| [Welcome animation](../src/bloom.rs) | Positions for the six covers, five dotted petals and radio waves, plus the still version for Reduce motion |
| [Device](../src/device.rs) | VioletOS input, shared keyboard, transitions, lifecycle and presentation |
| [Workers](../src/jobs.rs) | Feed and metadata requests, cover loading and one download at a time |
| [Audio](../src/audio.rs) | One active decoder, playback clock and pitch-preserving speed |
| [Headset](../src/app/headset.rs) and [output](../src/audio/speaker.rs) | Button actions, route changes, pause and resume |
| [Storage](../src/storage.rs) | A small library index, separate compressed feed archives, offline files and OPML |

## What the feed controls

FlowerPod reads RSS, Atom and common iTunes fields. The [Podcasting 2.0 namespace](https://podcasting2.org/docs/podcast-namespace) is optional. Missing metadata should leave the ordinary player usable.

| Publisher data | What a listener gets |
| --- | --- |
| `chapters`, Podlove simple chapters, ID3v2.3/v2.4 CHAP | Chapter list, jump points and artwork. JSON markers with `toc=false` can change the picture without adding a row. Bounded JPEG/PNG pictures in CHAP frames use the artwork cache. |
| `transcript` | Language and format selection, search, timed seeking and follow-along highlighting. WebVTT, SRT and common JSON segments carry timestamps. Text and HTML can also be read without timing. |
| `image`, `images`, `person` | Show, episode and portrait artwork, contributor names, roles and portraits when available. |
| `season`, `episode`, `trailer`, `soundbite` | Archive filters and episode labels, playable trailers and timed excerpts. |
| `guid`, `publisher`, `podroll`, `remoteItem` | Follow a feed URL or resolve a feed GUID from the loaded catalog. An item GUID can open a specific episode. A title can start a search when no address is available. |
| `alternateEnclosure`, `source`, `integrity` | Choose a compatible direct audio source. Downloads check supported SHA-2 SRI or SHA-256 digests against the incoming bytes before committing the file. Unsupported signature types fail the download. |
| `liveItem`, `contentLink`, `socialInteract` | Scheduled, live and replay information and published links. A direct compatible audio stream may play. Links are displayed within FlowerPod. |
| `medium`, `location`, `license`, `updateFrequency`, `locked`, `block`, `podping` and selected `txt` values | Descriptive metadata. Schedules and Podping declarations do not trigger background polling. |

There is no live chat, payment flow, publisher login, video player, HLS client, DRM support or global GUID directory. Feed compatibility varies. Artwork, chapters and transcripts load separately and are cached on demand. Downloading an episode guarantees only the audio, subject to format support and a completed save.

## Local playback and limits

[Symphonia](https://github.com/pdeljanov/Symphonia) handles MP3, AAC, M4A, WAV, Vorbis and FLAC paths. Rusty Opus handles Opus packets. The player writes stereo PCM at 48 kHz, advances progress on accepted output and requests byte ranges when seeking. A server that refuses ranges may require a download. An unseekable resume offers an explicit restart.

The [offline encoder](../src/offline.rs) consumes decoded audio in small batches, writes Ogg Opus pages and checks the output size. It never needs an uncompressed episode on disk. The transfer uses the full source unless the user selects a smaller publisher file. Duration, bitrate and length supplied by publishers can be missing or wrong.

FlowerPod reads up to 20 MiB per feed. The artwork cache targets 16 MiB in memory and 18 MiB on disk. The rest of the app uses additional memory. Large libraries keep recent episodes and those you've used in memory. Opening an archive restores its full cached feed. A failed refresh leaves the last valid copy available. Private URLs can appear in the local library and OPML. The app adds no password or encryption layer to OS storage.

## Background audio

The [VioletOS lifecycle](https://github.com/Immortal-Protocols/VioletOS/blob/d7a09d8ff56c20ff4ce3fea7d662543e32ea2850/runtime/open/lifecycle.rs) lets an active audio client keep playing behind Home. FlowerPod stops drawing, trims caches and saves its place when it loses focus. It also saves on pause and about every 15 seconds during playback. Terminating the app ends playback. Screen lock, calls and power consumption still need handset tests.

The player limits how much stereo PCM it queues ahead to about 110 ms. That shortens the sound you may hear after unplugging wired headphones. The phone also buffers audio and takes time to detect a change. FlowerPod leaves the shared mix intact so a pause won’t cut off another app.

- **v21** exposes the headphone jack through the system audio status. FlowerPod checks it during playback, more often while headphones are connected. Pausing closes the output.
- **Newer firmware** sends [media events](https://github.com/Immortal-Protocols/VioletOS/blob/d7a09d8ff56c20ff4ce3fea7d662543e32ea2850/runtime/open/README.md) to a subscribed audio stream. FlowerPod handles these events even with Home in front. A deliberate switch to the phone keeps playing. Losing Bluetooth pauses the decoder and blocks automatic queue advancement. Only a new Play request can acknowledge the latest interruption on the same stream.
- **While paused**, the decoder waits for Play, seek or cancellation. FlowerPod releases local output. It keeps a Bluetooth subscription for remote Play and any pending interruption. Stopping playback closes the stream.

The headset preference lives in the library. Older libraries default to short skips. In whole-episode mode, Next takes the first queued episode. Previous restores the last episode and puts the interrupted one back at the front of the queue. With no previous episode, it returns to the start. This history holds up to 32 episode IDs for the listening session. Whole-episode buttons leave a paused queue alone.

## Keyboard

The app bundles the [shared Rust keyboard](https://github.com/Immortal-Protocols/VioletOS/blob/d7a09d8ff56c20ff4ce3fea7d662543e32ea2850/apps/lib/violet/src/keyboard.rs) so the updated layout also works on v21. Newer firmware provides [a shared dictionary](https://github.com/Immortal-Protocols/VioletOS/blob/d7a09d8ff56c20ff4ce3fea7d662543e32ea2850/docs/keyboard-words.md). The keyboard still accepts text when the dictionary is unavailable. Word edits use the active search, archive or transcript field. RSS entry uses exact address mode. Directory requests require an explicit search.

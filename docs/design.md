# Feed and playback support

The mobile app draws directly into a VioletOS canvas. The same Rust layout and hit regions drive the emulator and the preview gallery.

| Area | Responsibility |
| --- | --- |
| [App](../src/app.rs) | Navigation, playback decisions, queue, refresh and restoration |
| [Interface](../src/ui.rs) | Home, show details, player, sheets, transcript, library and settings |
| [Welcome animation](../src/bloom.rs) | Positions for the six covers, five dotted petals and radio waves, plus the still version for Reduce motion |
| [Device](../src/device.rs) | VioletOS input, shared keyboard, transitions, lifecycle and presentation |
| [Workers](../src/jobs.rs) | Feed and metadata requests, cover loading and one download at a time |
| [Audio](../src/audio.rs) | One active decoder, playback clock, pitch-preserving speed and speaker output |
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

The [VioletOS lifecycle](https://github.com/Immortal-Protocols/VioletOS/blob/f463ad0a553aa2a6525db57d155348500a086d3d/runtime/open/lifecycle.rs#L1-L38) lets an active audio client keep running behind another app. FlowerPod stops drawing and trims caches when it loses focus. It keeps the audio output open during playback and releases it on pause. It saves progress at pause, on focus loss and about every 15 seconds while playing.

Pressing Home during playback worked in the emulator. Terminating FlowerPod stops the player. Screen lock, calls, headphone removal, competing audio and battery use need handset tests. The [power-management tests](https://github.com/Immortal-Protocols/VioletOS/blob/f463ad0a553aa2a6525db57d155348500a086d3d/runtime/open/tests/powerctl_host.rs#L350-L371) cover an audio client deferring suspend.

A future shared OS media-session API could register the current title, artwork, elapsed time and permitted transport actions. The OS would route lock-screen and headset controls to the active player and handle audio focus. FlowerPod would keep ownership of feeds, downloads, credentials and queue state. Resume after process termination would require an OS-owned playback service or an explicit relaunch.

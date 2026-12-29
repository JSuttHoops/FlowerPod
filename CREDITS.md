# Credits

FlowerPod’s own code is [MIT licensed](LICENSE). Publisher artwork and third-party components keep their own licenses and copyrights.

FlowerPod uses the [VioletOS Rust SDK](https://github.com/Immortal-Protocols/VioletOS/tree/d7a09d8ff56c20ff4ce3fea7d662543e32ea2850/apps/lib/violet), its shared keyboard, canvas, linker helper and ELF checks. See the [VioletOS license](vendor/VioletOS-LICENSE). The UI uses subsets of [Inter](https://github.com/rsms/inter), distributed under the [SIL Open Font License](vendor/Inter-OFL.txt).

[Apple’s Search API](https://developer.apple.com/library/archive/documentation/AudioVideo/Conceptual/iTuneSearchAPI/Searching.html) provides directory results. Publishers provide the feeds and artwork. The starter list includes [Relay](https://www.relay.fm/), [Acquired](https://www.acquired.fm/), Linux Unplugged, Podcasting 2.0 and NPR. [AntennaPod](https://github.com/AntennaPod/AntennaPod) informed the approach to direct subscriptions and local listening.

The README mockups and GIFs show publisher artwork in FlowerPod. The examples include [Upgrade](https://www.relay.fm/upgrade), other Relay shows and [Acquired](https://www.acquired.fm/). The artwork belongs to the publishers. The phone frame follows the [Moto G Play 2024 hardware guide](https://help.motorola.com/hc/3500/14/pdf/help-moto-g-play-2024-14-na-en-us.pdf#page=10).

The Store build fetches covers on the phone. Only a personal build with `--tour` includes cached thumbnails in the executable. The source includes public feed references and a synthetic test tone. Standalone cover files, feed snapshots, transcripts and episodes stay out of Git.

The [latest release](https://github.com/JSuttHoops/FlowerPod/releases/latest) includes `FlowerPod-notices.zip`. Open `NOTICES.txt` for the license texts. The `source/` folder contains the unmodified [Symphonia](https://github.com/pdeljanov/Symphonia) decoder sources under [MPL 2.0](vendor/MPL-2.0.txt). Each `.crate` file is a gzip-compressed tar archive.

| Component | Libraries |
| --- | --- |
| Audio | [Symphonia](https://crates.io/crates/symphonia) (MPL-2.0), [rusty-opus](https://crates.io/crates/rusty-opus) and [ogg](https://crates.io/crates/ogg) (BSD-3-Clause) |
| Feed parsing | quick-xml, html-escape, chrono, serde, serde_json |
| Networking and file verification | ureq, rustls, url, sha2, base64 |
| Text and images | fontdue, jpeg-decoder, png, gif, image-webp |
| Storage and platform | miniz_oxide, libc and the VioletOS SDK |

[Cargo.lock](Cargo.lock) pins exact dependencies. Run `cargo metadata --locked --format-version 1` after setup for each crate's license and source. The local Windows build uses Zig to cross-compile native dependencies.

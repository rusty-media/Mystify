<div align="center">

<img src="assets/logo-256.png" width="96" alt="Mystify logo">

# Mystify

**A fast, native Spotify client for Windows — GPU-rendered in Rust with no Electron or Chromium.**

[![Latest release](https://img.shields.io/github/v/release/Angelydapeely56/Mystify?style=flat-square&color=b69aff&label=release)](https://github.com/Angelydapeely56/Mystify/releases/latest)
[![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%2F%2011-3787e5?style=flat-square)](#getting-started)
[![Built with Rust](https://img.shields.io/badge/built%20with-Rust-dea584?style=flat-square)](#build-from-source)
[![MIT license](https://img.shields.io/badge/license-MIT-48c6a9?style=flat-square)](LICENSE)
[![Sponsor on GitHub](https://img.shields.io/badge/Sponsor-GitHub%20Sponsors-ea4aaa?style=flat-square&logo=githubsponsors&logoColor=white)](https://github.com/sponsors/Livasky)
[![Support on Ko-fi](https://img.shields.io/badge/Ko--fi-Support%20Mystify-ff5e5b?style=flat-square&logo=ko-fi&logoColor=white)](https://ko-fi.com/livasky)

[**Download for Windows**](https://github.com/Angelydapeely56/Mystify/releases/latest) · [**Overview**](#about-mystify) · [**Features**](#core-features) · [**What's new**](#whats-new-in-0910) · [**Customize & Build**](#customize--build) · [**Build from source**](#build-from-source)

</div>

<p align="center">
  <img src="docs/images/home.webp" alt="Mystify Home page in Liquid Glass layout">
</p>

## About Mystify

Mystify is an independent desktop client for your Spotify library and local music collection, written from the ground up in Rust. Instead of wrapping a web browser in Electron or Chromium, Mystify draws its interface directly on the GPU using a custom `wgpu` UI toolkit (`rust-glass`). That keeps startup quick, scrolling responsive, and memory and VRAM usage low — even while you leave it open all day alongside games or heavy creative apps.

Everything you expect from a daily music player lives in one native window: your playlists and local audio files, word-by-word synced lyrics, a 6/12-band equalizer with a live spectrum, Friend Activity, a followed-artist **What's New** feed, local listening stats, and casting to network speakers. You can pin your library beside an album, unpin it to auto-hide on hover, resize the side panel, switch between translucent **Liquid Glass** and the flat **Mystify** layout, or shrink down to a compact mini player while you work.

> [!CAUTION]
> **Security warning — never run PowerShell commands from strangers:** Automated malware bots on GitHub regularly reply to issues and pull requests pretending to be developers with fake PowerShell "installers" or "fixes". **Mystify has no PowerShell installer or setup script.** Only trust official downloads and replies from [@Angelydapeely56](https://github.com/Angelydapeely56) and [@Livasky](https://github.com/Livasky) on [GitHub Releases](https://github.com/Angelydapeely56/Mystify/releases).

---

## Getting Started

1. Download **`Mystify-*-Setup.exe`** (Windows installer) or **`Mystify-*-Portable.exe`** (standalone, no install required) from [GitHub Releases](https://github.com/Angelydapeely56/Mystify/releases/latest).
2. *(Optional)* Windows builds are currently unsigned. You can verify your download against **`SHA256SUMS.txt`** on the release page:
   ```powershell
   Get-FileHash -Algorithm SHA256 -LiteralPath '.\Mystify-0.10.1-Setup.exe'
   ```
   On a **Mac with Apple silicon** (macOS 12 or newer), download **`Mystify-*-macos-arm64.dmg`** from [the releases of this repository](https://github.com/thanhngochoang/Mystify/releases/latest), open it and drag Mystify into Applications. The app is not notarized by Apple, so macOS blocks it the first time: open **System Settings → Privacy & Security** and choose **Open Anyway**. After an update, macOS may ask again whether Mystify may use the Keychain, where the key to your login is.
   On a **phone with Android 10 or newer**, download **`Mystify-*-android-arm64.apk`** from the same releases and open it. Android asks once whether your browser may install apps. Mystify says on Home when a new version is out; install that one over it.
3. Launch Mystify, sign in with your Spotify account, and pick **This computer** in **Devices** to play audio natively. *(Features like Lossless/FLAC audio require a compatible Spotify Premium plan.)*

> **Support development:** Mystify is free and open-source, and every feature stays free for everyone. If you use Mystify daily and want to help support development, you can sponsor on GitHub or leave a voluntary tip on Ko-fi:
>
> [![Sponsor on GitHub](https://img.shields.io/badge/Sponsor%20on-GitHub%20Sponsors-ea4aaa?style=for-the-badge&logo=githubsponsors&logoColor=white)](https://github.com/sponsors/Livasky) [![Support Mystify on Ko-fi](https://img.shields.io/badge/Support%20Mystify%20on-Ko--fi-ff5e5b?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/livasky)

---

## Core Features

### Native Performance & Offline Playback

- **Built directly on the GPU:** Written in Rust with `wgpu`, zero browser processes, fast cached startup, and hardware-accelerated layout and blur shaders.
- **Light on RAM and VRAM:** Large cached tracks stream from disk instead of sitting in memory, offscreen cover textures release automatically when minimized or sent to the system tray, and background repaints throttle down while the window is unfocused.
- **Automatic offline mode & downloads:** Mystify detects connectivity drops automatically and switches to your offline playlist downloads and local music files without needing a restart.
- **Full local music integration:** Scan local folders (MP3, FLAC, OGG, WAV, M4A), play them alongside Spotify tracks, drag them onto **Liked Songs**, and manage liked local tracks right inside your library.

---

### Layouts, Liquid Glass & Themes

Switch freely between **Liquid Glass** (frosted translucent surfaces, subtle moving album backgrounds, and optional **Desktop behind the glass** translucency) and the flat **Mystify** layout. In **Settings → Appearance**, you can tune **Glass blur** and **Glass opacity** sliders natively, turn on **Dynamic accent from cover art** so controls match the album playing, schedule automatic day/night themes, or browse built-in looks in the **Theme Gallery** (including light and dark presets).

<table>
  <tr>
    <td width="50%"><img src="docs/images/spotify.webp" alt="Flat Mystify layout"><br><sub><b>Flat Mystify layout</b> — clean panels, customizable accent colors, and full CSS/JS theming</sub></td>
    <td width="50%"><img src="docs/images/themes.webp" alt="Built-in Theme Gallery"><br><sub><b>Theme Gallery</b> — ready-made presets, copy/paste sharing, and live-reloading custom themes</sub></td>
  </tr>
</table>

---

### Audio Engine, Equalizer & Casting

Mystify uses its own Rust audio pipeline for gapless playback, loudness normalization, Lossless/FLAC streaming (Premium), and smart crossfade (up to 12 seconds, automatically avoiding overlaps between consecutive album tracks).

<p align="center">
  <img src="docs/images/equalizer.webp" alt="Mystify 6 and 12-band Equalizer with live FFT spectrum">
</p>

- **6-band & 12-band Equalizer + Pitch & Key Shifter:** Switch between Basic and Pro bands, load presets, apply sound effects, watch the live FFT frequency spectrum from either **Settings → Audio** or **Full-Screen Mode** (`F11`), and shift pitch/key in real time (`-12` to `+12` semitones) with an interactive 12-key piano and Camelot notation.
- **Per-device audio profiles:** Mystify remembers separate volume, normalization, and EQ settings for each output device (headphones, speakers, DACs), and can auto-pause when a device disconnects.
- **Smarter queue & shuffle:** Right-click Shuffle to pick **Random**, **Balanced** (spreads out artists), **Fresh** (prefers tracks you haven't heard recently), or **Smart shuffle**. Turn on **Keep queue when changing song** in **Settings → Audio → Everyday listening** to hold onto manually queued songs when switching playlists or tracks.
- **Multi-room & device casting:** Control Mystify remotely over **Spotify Connect**, or cast straight from the **Devices** picker to **Google Cast**, **Sonos** (with speaker groups and artwork), and **DLNA/UPnP** receivers on your local network.
  - Mystify streams 192 kbps MP3 to Sonos and DLNA/UPnP receivers. Compatible local MP3s play unchanged. Samsung D-series TVs need a complete, seekable file, so playback can take longer to start.

---

### Synced Lyrics, Discovery & Listening Stats

Lyrics are fetched concurrently from Spotify, LyricsPlus, BiniLyrics, and an LRCLIB search fallback so more of your library has timing data. Word-by-word highlighting tracks lead lines alongside overlapping vocals and supporting backing vocals, with romanization for Japanese, Korean, and Chinese tracks and a per-song timing offset saved via the clock button (applied in the mini player too).

<table>
  <tr>
    <td width="50%"><img src="docs/images/lyrics.webp" alt="Word-by-word synced lyrics"><br><sub><b>Synced lyrics</b> — word-by-word highlighting, overlapping vocals, romanization, and per-song timing offset</sub></td>
    <td width="50%"><img src="docs/images/sections.webp" alt="Customizing Home page sections"><br><sub><b>Customizable Home</b> — reorder or hide shelves, filter Liked Songs by genre/mood chips, and browse What's New</sub></td>
  </tr>
</table>

- **What's New feed:** Click the sparkles button in the header to see recent albums, singles, and EPs from artists you follow, filtered by `All`, `Albums`, or `Singles & EPs`.
- **Discover Weekly customization:** Use Spotify's genre and mood pills above the tracklist to refresh your recommendations. Click the selected pill again, or choose **All**, to return to the weekly mix. Choices appear when Spotify offers them for your playlist.
- **Quick discover & Friend Activity:** Sample new music quickly with **Quick discover** and follow what friends are listening to in the side panel.
- **Discover Weekly dismissals:** Hover a song and click **X** to hide it from that playlist in Mystify. Hidden songs stay hidden for your account on this computer, including during playlist playback. Use **Restore hidden songs** above the list to bring them back. Hiding does not sync dislikes to Spotify.
- **Private local listening history:** Press `Ctrl+H` to inspect your play history and listening stats (up to 100,000 plays). History stays strictly on your machine in `%LOCALAPPDATA%\mystify\listening\` and can be paused or cleared anytime under **Settings → General**.

---

### Everyday Workflow & Shortcuts

Drag single songs or multi-selections onto sidebar playlists, **Liked Songs**, or the Queue; click a liked track's heart to add or remove it across multiple playlists at once; click any cover art to open a zoomable lightbox (up to 300% zoom with drag-to-pan); use **Play once** or **Snooze song** (1/7/30 days) from track menus; and rely on native multi-monitor DPI scaling and touchscreen support.

| Shortcut | Action | Shortcut | Action |
| --- | --- | --- | --- |
| `Ctrl+K` | Global search | `L` / `Q` | Toggle Lyrics / Queue panel |
| `Ctrl+F` | Filter inside playlist or Settings | `Ctrl+Shift+M` | Toggle compact mini player |
| `Ctrl+J` | Jump to currently playing track | `F11` | Toggle Full-Screen Mode |
| `Ctrl+H` | Listening history & stats | `Ctrl+Z` | Undo track removal (within 30 s) |

---

## What's New in 0.10.1

- **Sound:** High tones stay clean when the output runs at another sample rate than the song. On Android, songs play at full volume and fade out without a click when you skip.
- **Battery on Android:** The phone can rest while music is paused or Mystify is in the background.

## What's New in 0.10.0

- **Android and Mac:** Mystify now runs on phones with Android 10 or newer, with a layout made for them, and there is a disk image for Macs with Apple silicon.
- **Local files & metadata toolkit:** Import local tracks straight to Spotify Cloud Local Files, fix missing artwork, tags, and lyrics with atomic tag writes, and explore automatically generated local **For you** mixes.
- **Discover Weekly & sorting:** Filter Discover Weekly by genre/mood pills, dismiss songs locally with one click, and click track column headers across playlists, albums, search, and Liked Songs to sort.
- **Appearance, Visualizer & Mix editor:** Tune **Glass tint** alongside blur and opacity, switch playback bar **Cover shape** (`Circle` / `Rounded`), choose whether **Dynamic accent from cover art** applies to the **Whole app** or **Lyrics & full-screen** with smooth song-to-song fades, pick **Fluid** moving backgrounds and customizable **Visualizer** styles (`Ring`, `Bars`, `Wave`, `Mirror`) and palettes (`Cover`, `White`, `Rainbow`, `Sunset`), and use the full interactive Mix transition editor in both Liquid Glass and flat Mystify layouts.
- **Stats charts, preinstalled Song Sections & bug fixes:** Added a **Daily activity** trend chart with daily average line, proportional **Time of day** circles, **By day of week** bars, and a **Top 5 / Top 10** toggle inside Listening stats, bundled a preinstalled **Song Sections** extension (A-B section bookmarking, looping, and Sections-only playlist playback), and fixed collaborative playlists in the `+` menu, full right-click menus in Recently Played, Discord Rich Presence track-start timestamps, multi-monitor maximized cut-off, and faster Bluetooth disconnect recovery.

Read [RELEASE_NOTES.md](RELEASE_NOTES.md) for the full version history.

---

## Customize & Build

Mystify is built to be extended and restyled without touching Rust, and structured cleanly if you want to contribute to the app itself:

| Guide | What it covers |
| --- | --- |
| [**Extension Developer Guide**](docs/extensions.md) | Build one-file JavaScript extensions running in Mystify's sandboxed **QuickJS** runtime. Add toolbar buttons, context menus, keyboard shortcuts, settings panels, modals, playlist tools, and webhooks using `Mystify.*` APIs (plus Spicetify compatibility). Drop any `.js` file onto the window to install. |
| [**Theme & Scripting Guide**](docs/themes.md) | Author custom `.css` themes with variables, fonts, custom wallpapers, and panel/player-bar repositioning, plus optional `<script>` blocks that react to album colors or time of day. Save your file and watch Mystify reload live. |
| [**App Architecture & Contributing**](docs/app.md) | Workspace crate map (`mystify`, `mystify-core`, `mystify-player`, `mystify-audio`, `rust-glass`), state and playback architecture, build/test commands, adding translations across all 12 languages, and crash/debug diagnostics. |

Browse the documentation index in [`docs/`](docs/README.md) or explore starter scripts in [`crates/mystify/src/extensions/examples`](crates/mystify/src/extensions/examples).

---

## Build from Source

All source builds require **[Rust](https://rustup.rs) 1.90 or newer**.

### Windows

Install the **Visual Studio C++ Build Tools** alongside Rust, then build:

```bash
git clone https://github.com/Angelydapeely56/Mystify.git
cd Mystify
cargo build --locked --release -p mystify
```

Cargo outputs the binary to `target/release/Mystify.exe`.

A build of your own does not look for updates. To turn that on, set `MYSTIFY_RELEASES_API` to `https://api.github.com/repos/<owner>/<repo>/releases/latest` while building. The Release workflow takes it from the repository variable `RELEASES_API`, or uses its own repository.

### Linux & macOS

> [!NOTE]
> **Platform support:** Releases have builds for **Windows** and for **macOS on Apple silicon**. Linux and Macs with an Intel processor have none, but you can build Mystify for them yourself.

<details>
<summary><b>Linux build steps (Ubuntu/Debian, Fedora, Arch)</b></summary>

Requires Rust 1.90+, a C compiler, a working Vulkan driver (`vulkaninfo`), and audio/SSL/D-Bus/windowing development headers:

```bash
# Ubuntu / Debian
sudo apt install build-essential pkg-config libasound2-dev libpulse-dev libssl-dev libdbus-1-dev libxkbcommon-dev libwayland-dev libx11-dev libxcb1-dev

# Fedora
sudo dnf install gcc pkgconf-pkg-config alsa-lib-devel pulseaudio-libs-devel openssl-devel dbus-devel libxkbcommon-devel wayland-devel libX11-devel libxcb-devel

# Arch Linux
sudo pacman -S base-devel pkgconf alsa-lib libpulse openssl dbus libxkbcommon wayland libx11 libxcb
```

Clone and run:

```bash
git clone https://github.com/Angelydapeely56/Mystify.git
cd Mystify
cargo run --locked --release -p mystify
```

If Wayland misbehaves on your GPU driver, try launching with `WINIT_UNIX_BACKEND=x11`.

</details>

<details>
<summary><b>macOS build steps & running tests</b></summary>

Install Xcode Command Line Tools (`xcode-select --install`) and Rust 1.90+, then:

```bash
git clone https://github.com/Angelydapeely56/Mystify.git
cd Mystify
cargo run --locked --release -p mystify
```

To make the disk image on a Mac with Apple silicon, which ends up in `dist/macos`:

```bash
MACOSX_DEPLOYMENT_TARGET=12.0 cargo build --locked --release -p mystify
./scripts/package-macos.sh
```

**Run the full test suite (all platforms):**

```bash
cargo test --locked --workspace
cargo test --locked --manifest-path vendor/rust-glass/Cargo.toml
```

</details>

### Android

<details>
<summary><b>Make the signing key</b></summary>

A phone installs an update only if it is signed with the same key as the version before. **Whoever loses the key or its password can never update the app again**, so make it once and keep a copy.

Where things are, after the same rules as other keys:

| What | Name | Where |
|---|---|---|
| Key file | `mystify-release-keystore.jks` | Your home folder, never in this repository |
| Name of the key in the file | `mystify` | |
| Path to the file | `MYSTIFY_ANDROID_KEYSTORE` | `~/.zshenv` |
| Password | `MYSTIFY_ANDROID_KEYSTORE_PASSWORD` | `~/.zshenv` and your password manager |

The names start with `MYSTIFY_`, so another app built on the same computer never takes this key by mistake.

**1. Make the key.** `keytool` comes with the JDK. It asks for a new password twice. Make a long one with letters and digits only in your password manager, and save it there first.

```bash
test ! -e ~/mystify-release-keystore.jks && keytool -genkeypair -keystore ~/mystify-release-keystore.jks -storetype PKCS12 -alias mystify -keyalg RSA -keysize 4096 -validity 10000 -dname "CN=Mystify" && chmod 600 ~/mystify-release-keystore.jks
```

If macOS says `Unable to locate a Java Runtime`, the JDK from Homebrew is not in the path. Add it, here and in the new terminal of step 3, with the version you have in place of 23:

```bash
export PATH="$(brew --prefix openjdk@23)/bin:$PATH"
```

**2. Tell the build where it is.** Look first whether the names are there already. This has to say `0`:

```bash
grep -c MYSTIFY_ANDROID ~/.zshenv
```

Then add them. The password is not shown while you type it, and does not end up in the history of the shell:

```bash
read -rs "P?Password: " && printf "export MYSTIFY_ANDROID_KEYSTORE='%s'\nexport MYSTIFY_ANDROID_KEYSTORE_PASSWORD='%s'\n" "$HOME/mystify-release-keystore.jks" "$P" >> ~/.zshenv && chmod 600 ~/.zshenv; unset P
```

**3. Check it** in a new terminal. It prints the fingerprint of the key, not the password:

```bash
keytool -list -keystore "$MYSTIFY_ANDROID_KEYSTORE" -storepass:env MYSTIFY_ANDROID_KEYSTORE_PASSWORD -alias mystify
```

**4. Keep a copy** of `mystify-release-keystore.jks` somewhere other than this computer, such as an attachment in your password manager. Write the fingerprint next to it.

**5. Give it to GitHub.** The `Release` workflow stops without it. Secrets can be replaced there but not read again, so they are no copy. Use the repository that makes the releases:

```bash
base64 -i "$MYSTIFY_ANDROID_KEYSTORE" | gh secret set MYSTIFY_ANDROID_KEYSTORE_BASE64 -R thanhngochoang/Mystify
```

```bash
printf %s "$MYSTIFY_ANDROID_KEYSTORE_PASSWORD" | gh secret set MYSTIFY_ANDROID_KEYSTORE_PASSWORD -R thanhngochoang/Mystify
```

So that no release is ever signed with another key by mistake, tell the workflow the fingerprint of step 3, the line after `SHA256`. It is not a secret:

```bash
gh variable set ANDROID_CERT -R thanhngochoang/Mystify
```

Never commit the file or the password, and never send them in a chat or an issue.

</details>

<details>
<summary><b>Build the APK</b></summary>

Requires the Android SDK with NDK 28.2.13676358, a JDK, `cargo install cargo-ndk`, and `rustup target add aarch64-linux-android`. Set `ANDROID_HOME` to the SDK, then:

```bash
cd android && ./gradlew assembleRelease
```

The APK is in `android/app/build/outputs/apk/release`. Without the two variables above it is called `app-release-unsigned.apk`, and phones refuse to install it. With them, `scripts/package-android.sh` checks the signature and puts the APK with its name for a release and its checksum into `dist/android`.

A phone that has a build with another key, such as one from Android Studio or `assembleDebug`, has to uninstall it before it takes a release. That also removes the sign-in and the downloads.

</details>

---

## Feedback, Disclaimer & License

- **Bug reports & feature requests:** Search [GitHub Issues](https://github.com/Angelydapeely56/Mystify/issues) first before opening a new one. For bugs or crashes, open **Settings → System → About → Copy debug info** (collects system info, recent sanitized errors, and any crash summary without account, song, or file names). If Mystify crashed, click **Open logs folder** there and attach `last-crash.log` after reviewing it.
- **Independent project:** Mystify is an unofficial client and is not affiliated with, endorsed by, or sponsored by Spotify AB. Spotify and its logo are trademarks of their respective owners. Spotify's terms apply when using its service. All artists, songs, and album covers shown in screenshots are fictional placeholders.
- **License:** [MIT License](LICENSE). Bundled third-party resources with separate terms:
  - [PlayPlay resources](crates/mystify-core/src/playplay/data/NOTICE.md) (CC BY-NC-SA 4.0, non-commercial)
  - [Lyrics reading dictionaries](crates/mystify-core/src/readings/data/NOTICE.md)
  - [Google Cast sign-in](crates/mystify-core/src/cast/NOTICE.md) (MIT, adapted from Spotifast)

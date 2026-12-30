# Mystify on macOS and Linux

Status: approved by the owner on 2026-12-30.

**Changed by the owner the same day: Linux is left out for now.** Only macOS is built, packaged and
released next to Windows. Everything below about Linux stays as notes for later and is not part of
this work: its packages, its features, its tests and its "experimental" release. Linux keeps building
and passing its tests as it does today. 
**And: only Macs with Apple silicon.** There is no universal app and no Intel build. The download is
`Mystify-<version>-macos-arm64.zip`. Packaging and the Release workflow are made on the branch
`ci/macos-release`, not here; what it decides about them, such as the oldest macOS, goes before what
is written below. This work brings the features only.

Lines marked **(call)** are the author's choices, not something the owner said.

## Intent

The owner wants Mystify to be available on macOS, Linux and Android besides Windows. They decided:

- macOS and Linux come first. Android is a separate project with its own design, because it needs a
  phone layout, background playback and an app package.
- The first macOS and Linux release waits until these systems have the features Windows has.

Why they want this and who will use it was asked and not answered. This design assumes ordinary
listeners who download a file and expect it to work, not only developers **(call)**.

## Where it stands

The app already compiles on both systems. Sign-in, sound output, media keys, tray icon, single
instance and the updater have macOS and Linux code. The updater already expects these files:

- `Mystify-<version>-macos-universal.zip`, holding `Mystify.app`
- `Mystify-<version>-x86_64.AppImage`
- `Mystify-<version>-linux-x86_64`, the bare program

Nothing produces them: the Release workflow only builds Windows. The Checks workflow builds Linux
but not macOS. The app itself has not been run by hand on either system as part of this design.

## Goals

1. Bring the features below to both systems.
2. Produce the three files above, and publish them with the Windows files in one release.
3. Update in place on all three systems.

### Features to bring over

| Feature | Today outside Windows | macOS | Linux |
| --- | --- | --- | --- |
| Shortcuts while another window has the focus (`hotkeys.rs`) | None, setting hidden | Carbon `RegisterEventHotKey` | X11: key grab. Wayland: GlobalShortcuts portal |
| Theme follows the system (`everyday.rs`) | Manual and Schedule only | System appearance | Settings portal, `org.freedesktop.appearance` `color-scheme` |
| Start with the computer (`autostart.rs`) | None | LaunchAgent in `~/Library/LaunchAgents` | `~/.config/autostart/mystify.desktop` |
| Canvas videos (`session.rs`) | Decoder exists (`canvas_codec.rs`), but `session.rs` only asks for videos on Windows | Turn on | Turn on |
| Follow or keep the output, pause when it disconnects (`device_profiles.rs`) | Switches shown, but nothing watches the device | Core Audio | PulseAudio or PipeWire's Pulse server |
| Login file encrypted (`login.rs`) | macOS: done, key in Keychain | Nothing to do | Secret Service |
| Desktop behind the glass (`desktop.rs`) | Linux: done. macOS: hidden, the window is opaque | Transparent window | Nothing to do |
| Startup error shown in a window (`main.rs`) | Only printed to the terminal | Native alert | `zenity` or `kdialog`, else the terminal |

### How each should behave

**Shortcuts.** Same five actions and the same combinations, Ctrl+Alt+Shift with Space and the arrows.
On macOS that is Control+Option+Shift. Keep Control in it: macOS 15 and later can refuse
combinations of only Option and Shift. Combinations another program holds are listed in Settings as
on Windows. On Wayland the desktop may ask the user first and may assign other keys, so Settings
shows what the portal reports. Where there is no such portal, Settings says that this desktop does
not offer shortcuts, instead of showing a switch that does nothing. An app outside a sandbox has to
register its app ID, matching its `.desktop` file, before its first portal call.

**Theme.** The third choice reads "Follow system" outside Windows and keeps "Follow Windows" there.
A change of the system theme shows within a second or two. If the system gives no answer, the theme
stays as it is. On macOS read the system setting, not the window's theme, which the app sets itself.

**Start with the computer.** Same three choices: No, Yes, Minimized. The label outside Windows is
"Launch Mystify at login". The entry points at the `.app` or `.AppImage`, not at the program inside
it. As on Windows, an entry that belongs to another copy is shown as No and is not removed.

**Canvas.** Decoding is done on the processor. Before turning it on, measure it on a release build:
it must not stutter the interface or the sound. If it does, reduce the work rather than ship it.

**Output.** Reuse `plan_default_change` and its tests; only the source of changes is new. When
"Automatically switch" is off on Linux, the stream has to name its device, since the sound server
otherwise moves it by itself.

**Login file on Linux.** Same scheme as macOS: a random key in the system's store, the file encrypted
with it. The next successful read or write converts an existing plain file. Without a Secret Service
it stays as today, a file only the user can read, and the log says so. A locked store or a refused
prompt must not delete the login or block the window. Proxy settings use the same functions and
follow along.

**When the login key cannot be read** (locked or missing store, or Keychain access refused after an
update), the app says that it could not open the saved login and offers "Try again" and "Sign in
again" **(call)**. It keeps the file until a new login is saved. Signing in again on Linux without a
store saves the plain, user-only file. On macOS, if Keychain still refuses, the login lasts until the
app quits and the app says so. Today every such error looks like being signed out.

**Desktop behind the glass on macOS.** Use the window transparency and blur that winit offers. No
Screen Recording permission. The blur slider stays hidden, because macOS decides the strength. This
needs changes in `vendor/rust-glass`, not only in the app: it offers see-through windows on Linux
only (`context.rs`, `transparent_window`), asks for transparency only with rounded corners, and
accepts only premultiplied alpha, while wgpu on Metal offers opaque and postmultiplied. It is the
largest graphics item and comes last among the features.

**The app's entry in the Linux desktop.** Wayland shortcuts need a `.desktop` file the desktop can
see. Turning on shortcuts or starting with the computer writes one, and the icon, to the user's own
`~/.local/share`, and refreshes it when the program has moved **(call)**. Nothing is written before
that. Settle the app ID before the first release: it is `mystify` now, and portals may want the
reverse-DNS form of the bundle identifier. The file name, window class and app ID have to match.

**Running on macOS from outside Applications.** When the app runs from the temporary read-only place
macOS uses for new downloads, it offers once to move itself to Applications **(call)**. Until then,
starting with the computer and updating are unavailable there and say why, so no second copy appears.

## Packaging

**macOS**
- `Mystify.app` for Apple silicon and Intel in one file, zipped with `ditto`.
- Built by a new `scripts/package-macos.sh`, which also works on a developer's Mac.
- Bundle identifier `io.github.thanhngochoang.mystify` **(call)**. It should never change afterwards.
  The Keychain entry keeps its old name, `com.stopify.Stopify`, so nobody is signed out.
- Oldest version: macOS 12 **(call)**; raise it if a dependency needs more.
- Signed ad hoc, not notarized **(call)**: there is no Apple certificate on the owner's Mac. The
  first launch has to be allowed in System Settings → Privacy & Security, and macOS may ask for
  Keychain access again after each update. The release notes say both. The script takes a signing
  identity as an option, so a paid Apple Developer account can be added without a redesign.

**Linux**
- x86_64 only, built on Ubuntu 22.04, so it runs with glibc 2.35 or newer **(call)**.
- The AppImage has the icon and `.desktop` file inside. It does not need `libfuse2`, and does not
  carry graphics drivers.
- Built by a new `scripts/package-linux.sh`. Tools it downloads are pinned to a version and checked
  against a SHA-256.

**Release workflow**
- Still started by hand only. The owner is removing the pull request triggers on
  `ci/manual-release-only`; do not bring them back.
- `windows`, `macos` and `linux` run side by side. `publish` needs all three, so one failure
  publishes nothing. It joins the checksums into one `SHA256SUMS.txt`.
- Each build gets `MYSTIFY_RELEASES_API` as the Windows build does.
- Checks gets a macOS entry, and packs both systems for trying out.

## Order of work

1. Checks builds and packs macOS and Linux. This gives real files to try while the features are made,
   without publishing anything.
2. The features, each its own change: Canvas, theme, start with the computer, startup error, output,
   shortcuts, login file, desktop behind the glass.
3. The Release workflow builds and publishes all three systems. This is last, so that a Windows
   release in between does not publish unfinished macOS and Linux files.
4. README, `docs/app.md` and the release notes name the new downloads. The README's note that
   releases are Windows-only and no others are planned has to go.

Making the release stays a separate step that only the owner asks for.

## Done means

- All existing tests pass on the three systems, and new logic has tests that need no desktop:
  parsing and writing startup entries, reading the theme, conversion of the login file, the fallback
  without a Secret Service.
- On the owner's Mac (Apple silicon): install, sign in, play, pause with media keys, each feature in
  the table, quit, start again still signed in.
- The owner has no Linux desktop. Linux is tested in CI and, as far as possible, in a container or
  virtual machine with a virtual display and its own D-Bus session: the app starts and draws, the
  theme, login file, startup entry and X11 shortcuts work. Sound on real devices, Wayland shortcuts
  on GNOME and KDE, and real graphics drivers stay untried.
- So the first Linux version is marked "experimental" in the README and release notes, with a list of
  what nobody has tried and where to report problems **(call)**. The Intel half of the Mac app is
  marked as not tried on a real Intel Mac. The mark goes once someone has tried the whole list.
- An update from one test version to the next on macOS, AppImage and the bare program. On macOS try
  it from `/Applications`, and from Downloads, where macOS runs new apps from a temporary read-only
  place. Watch for an "App Management" prompt.
- Nothing changes for Windows users.

## Non-goals

- Android.
- Stores and package managers: Homebrew, Flatpak, `.deb`, `.rpm`, the Mac App Store.
- Linux on ARM.
- The Windows installer, taskbar buttons and memory trimming. They have no counterpart that is needed.
- New features on Windows.

## What would make this a failure

- A setting that is shown and does nothing.
- An update that leaves someone without a working app or signed out.
- Claims in the README about a system nobody has tried.

## Approaches

**A. Release first, features later.** Package what exists, add the features in later versions. Quick,
and real machines are tried early, but the first version lacks features Windows has.

**B. Features first, then release. Chosen by the owner.** The first version is close to Windows. It
takes longer, and problems on real machines could show late. Step 1 of the order of work answers
that: test packages exist from the start, only publishing waits.

**Dropped: Homebrew or Flatpak only.** Neither fits the updater that is already in the app.

## Known limits to write down for users

- Wayland does not let a program keep its window on top, so the mini player may go behind others.
- Shortcuts on Wayland depend on the desktop.
- On Linux, file choosers need `zenity` or `kdialog`, and copying a picture needs `wl-copy` or `xclip`.

## Left to the builder

- Which crates to use, as long as they are maintained and few. `zbus` is already there; its current
  version has published advisories, so update it to 5.19.2 or newer when touching it.
- Polling or listening for changes, as long as an idle app stays idle.
- Module layout, following the existing pattern of one `imp` per system.
- Wording of new texts, translated in every catalog in `i18n/`.
- Making a larger app icon: the largest picture in the repository is 256×256.

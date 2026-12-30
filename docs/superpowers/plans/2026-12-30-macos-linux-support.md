# Plan: Mystify on macOS and Linux

Builds [the approved design](../specs/2026-12-30-macos-linux-support-design.md). Read it first; it
says how each feature behaves. This file says in what order, where, and how to tell it works.

Branch: `feat/macos-linux-support`, from `main` at `4c61c9f`.

**Scope: the features, for Macs with Apple silicon.** The owner left out Linux and Intel Macs.
Packaging and releasing are done on `ci/macos-release`. That changes the tasks below:

- Dropped: 1, 3 and 8 (Linux), 2, 4 and 15 (packaging and workflows).
- macOS part only: 5 to 7, 9 to 12, 16 and 17. Leave out what they say about Linux and Intel.
- Canvas (5) and theme (6) stay as they are on Linux: limit the new conditions to Windows and macOS.
- 11 no longer waits for 8. 16 only covers the features; the downloads are described on the other branch.
- Code that Linux and Windows share must still compile and pass its tests there.

Order: 5, 6, 7, 9, 10, 11, 12, 13, 14, 16, 17. Merge `main` in once `ci/macos-release` is there: 7, 13
and 17 need its app package, and it also changes `updater.rs` and `text.rs`.

## Rules for every task

- One task, one commit. Windows behavior does not change.
- Write the test first where the task lists tests. They must pass without a desktop.
- Follow the existing shape: one module, one `imp` per system, the shared part outside it.
- New texts go through `tr` and into all 13 catalogs in `crates/mystify/src/i18n/`.
- Before each commit:
  `cargo test --locked -p rust-glass -p mystify -p mystify-player -p mystify-audio -p mystify-core -p mystify-proto`
  on this Mac, and the same in a Linux container. Windows is checked by the Checks workflow, which
  the owner starts by hand.
- No release, no push and no pull request without the owner's word.

## Library choices

- **`zbus` 5, already in the app**, for the settings portal, the shortcuts portal and Secret Service.
  `ashpd` 0.14 and `secret-service` 6 need `zbus` 6 and would bring a second copy.
- **No library for shortcuts.** `global-hotkey` was chosen for macOS and X11 together. Without Linux,
  the few calls to Carbon are in `hotkeys.rs` itself.
- **`zbus` goes to 5.19.2 or newer** and `zvariant` to 5.15.2 or newer, for the published advisories.

## Part 1: packages to try

### 1. Update `zbus`
- `Cargo.lock` only. The Linux tests cover the tray and media keys.

### 2. macOS package
- New: `scripts/package-macos.sh`, `packaging/macos/Info.plist`.
- Builds `aarch64-apple-darwin` and `x86_64-apple-darwin`, joins them with `lipo`, makes the icon
  with `sips` and `iconutil`, signs with `${MYSTIFY_SIGN_IDENTITY:--}`, zips with `ditto`.
- `Info.plist`: identifier `io.github.thanhngochoang.mystify`, version from `Cargo.toml`, macOS 12.
- Output: `dist/macos/Mystify-<version>-macos-universal.zip` and `SHA256SUMS.txt`.
- Check: `codesign --verify --deep --strict`, `lipo -archs` lists both, `plutil -lint`, and the
  unzipped app starts on this Mac.

### 3. Linux packages
- New: `scripts/package-linux.sh`, `packaging/linux/AppRun`. `INSTALL.txt` names the new files.
- Output in `dist/linux/`: the AppImage, the bare program and `SHA256SUMS.txt`.
- `appimagetool` and its runtime: fixed version, checked SHA-256.
- Check in a clean Ubuntu 22.04 container: `ldd` finds everything, the AppImage unpacks and draws
  with a virtual display and software Vulkan.

### 4. Checks workflow
- `.github/workflows/checks.yml`: add macOS to the matrix, pack with both scripts, upload.
- The owner is editing this file on `ci/manual-release-only`. Start this task from `main` after that
  has merged, or merge it in first. Keep the manual-only trigger.

## Part 2: features

### 5. Canvas videos
- `session.rs` (around 2139 and 2144): drop the two Windows conditions.
- Measure on a release build first: decode time and memory for a real 8 second Canvas, and whether
  sound or drawing stutters. Stop and report if decoding takes longer than the video plays.
- Test: a track asks for Canvas data on every system; a software renderer still does not.

### 6. Theme follows the system
- New `system_theme.rs` with `light() -> Option<bool>`; the registry read in `everyday.rs` moves there.
- macOS: `AppleInterfaceStyle` from the user defaults. Linux: portal `Settings.ReadOne`, read off the
  interface thread and kept, updated by the `SettingChanged` signal.
- `everyday.rs`: mode 2 on all three systems; label "Follow system" outside Windows.
- Tests: portal values 0, 1, 2 and nonsense; no answer keeps the current theme.

### 7. Start with the computer
- Split `autostart.rs`: `Mode` and the arguments are shared, storage is per system.
- macOS: `~/Library/LaunchAgents/io.github.thanhngochoang.mystify.plist`, starting the program inside
  the bundle with the argument. Linux: `$XDG_CONFIG_HOME/autostart/mystify.desktop`, with the
  AppImage path when there is one (`own_appimage` in `updater.rs`).
- `main.rs`: `startup`, `background` and `start_minimized` on all systems. `settings.rs`:
  `startup_setting` too, with the new label outside Windows.
- Tests: write, read back and remove; paths with spaces, quotes and `%`; another copy's entry reads
  as Off and stays.

### 8. The app's own Linux desktop entry
- New `desktop_entry.rs`; `write_user_desktop` in `updater.rs` uses it too. It writes the entry and
  the icon, and refreshes them when the program has moved.
- Settle the app ID here. Try `mystify` and the reverse-DNS form with a real portal in the virtual
  machine; use one everywhere: `Options.app_id`, file name, `StartupWMClass`, `props` in `pulse.rs`.
- Tests: contents, quoting, moved program, nothing written before a feature asks.

### 9. Startup error in a window
- `main.rs`, `report_startup_error`: `osascript` on macOS, `zenity` then `kdialog` on Linux, always
  the terminal as well. The text goes in as an argument, never into a script.
- Test: the command for a text with quotes and line breaks.

### 10. Sound output
- `device_profiles.rs`: move the choice between "same", "changed" and "disconnected" out of the
  Windows thread into a shared function; `tick_output_profile` runs on all three systems.
- macOS: the default device and whether the bound one is still alive, from Core Audio, with ids equal
  to those of `Player::outputs`. Linux: default sink and sink list from the sound server, ids with
  `pulse::SCHEME`; without a server nothing is watched, as today.
- With "Automatically switch" off, the Linux stream names its sink and must not be moved.
- Tests: the shared function for first start, change, unplug, everything gone, and back.

### 11. Shortcuts in other windows
- `hotkeys.rs`: `start` returns what works: ready, ready with some taken, or not offered here.
  `settings.rs` shows each.
- macOS and X11 through `global-hotkey`. On macOS it has to be created on the main thread.
- Wayland: register the app ID, `CreateSession`, `BindShortcuts` with the preferred keys, listen for
  `Activated`. Settings shows the keys the portal reports. Needs task 8.
- Tests: key table, portal replies including refusal and a missing portal.

### 12. Login file
- `login.rs`: `read_session` tells "none" from "cannot be opened". `AuthSession::saved` and the sign-in
  screen in `main.rs` follow: "Try again" and "Sign in again". The file stays until a new login is
  saved.
- Move the encryption of `keychain.rs` into a shared file; it keeps its format, so existing Mac logins
  still open. New `secret_service.rs` stores the key.
- Without a store the file stays plain and user-only. A locked store waits off the interface thread,
  with a time limit. `proxy.rs` uses the same functions at first use, so give it the same limit.
- macOS: if Keychain refuses while saving, the login stays in memory and the app says so.
- Tests: plain file converts; wrong key, missing store and refusal keep the file; an existing macOS
  file opens; the proxy choice survives.

### 13. Running outside Applications on macOS
- New `mac_install.rs`: recognizes the temporary read-only place, offers once to move, copies to
  `/Applications` or `~/Applications`, starts the copy. Never replaces a newer version.
- Until then `updater.rs` and `autostart.rs` say why they are unavailable.
- Tests: recognizing the path, choosing the target, not replacing a newer copy.

### 14. Desktop behind the glass on macOS
- `vendor/rust-glass/src/app.rs`: an option for a see-through window without rounded corners; accept
  postmultiplied alpha, and convert the color in the last pass.
  `context.rs`: `transparent_window` answers from the surface, not from the system.
- App: turn it on for macOS, with winit's blur while the setting is on.
- Tests: the `see_through_glass` test for both kinds of alpha. By eye: text edges, light and dark,
  full screen, mini player, and no cost while the setting is off.

## Part 3: release

### 15. Release workflow
- `.github/workflows/release.yml`: jobs `macos` and `linux` beside `windows`, with the same
  `MYSTIFY_RELEASES_API`. `publish` needs all three and joins the checksums into one file.
- Same condition as task 4: after `ci/manual-release-only` has merged.
- Check the joining script here with sample files. The real run waits for the owner.

### 16. Words
- `README.md`: the three downloads, first start on macOS, Linux as experimental with the list of what
  nobody has tried, the limits from the design. The note about Windows-only releases goes.
- `docs/app.md`, `docs/README.md`, and the "Windows only" comments that are no longer true.

### 17. Final round
- On this Mac, from the packaged app: every line of "Done means" in the design, and an update between
  two test versions served locally, from `/Applications` and from Downloads.
- Linux in the virtual machine: the parts the design lists. The update for both kinds of download.
- Write down what was tried and what was not. That list goes into the README.

## What can run side by side

Tasks 5, 6, 7, 9 and 10 do not depend on each other, but 5, 7, 9 and 12 all touch `session.rs`,
`main.rs` or `settings.rs`. Do them one after another in this branch. 11 needs 8. 15 needs 2 and 3.

## Needs the owner

- `ci/macos-release` merged into `main` before tasks 13 and 17.
- Signing in to Spotify for tasks 5 and 17.
- Starting the Checks workflow for the other systems, after a push they allow.

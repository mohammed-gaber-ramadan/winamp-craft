# Winamp Craft implementation plan for v0.4.2 and v0.5.0

**For the Craft Anything project.** Deliver v0.4.2 as a Windows reliability patch. Then deliver v0.5.0 as the library and playlist migration release. Start from the published v0.4.1 release, commit `b4d2c82`, and verify the current checkout before branching. The publication record in `checks/v0.4.1-publication.json` supersedes older notes that describe v0.4.1 as unpublished.

**Priorities.** P0 is required to release. P1 is planned and can move to a follow-up if acceptance evidence or implementation capacity is missing. P2 is deferred. Treat v0.4.2 and v0.5.0 as separate release candidates, each with its own validation record. Begin with a v0.4.1 baseline and fix reproduced failures in the patch before integrating the library changes.

## Classic experience acceptance for both releases

- Use the current Winamp Craft Classic face as the visual baseline. Preserve the original Winamp Craft artwork, panel order and proportions, segmented clock and ticker, spectrum, transport positions, volume and balance controls, EQ/PL toggles, and playlist controls. Keep Classic as the default for a clean profile. Preserve an existing theme, scale and panel visibility when upgrading. Use `shots/classic-default.png` as a visual reference and capture fresh v0.4.1 comparisons with deterministic demo content.
- Preserve **L / Ctrl+O** to open, **X** to play, **C / Space** to pause or resume, **V** to stop, **Z / B** for previous or next, arrow keys for seek and volume, **J** for track search, **Alt+G / Alt+E** for EQ and playlist, and **Ctrl+M** for mini player. Preserve playlist selection, reorder, ADD and CLEAR semantics. When an editable field has focus, typing, Space, arrows and Delete operate in that field.
- Check full player, EQ and playlist toggles, mini player, and the menu in English and Arabic at 100%, 150% and 200% Windows scaling. Check movement between monitors with different scaling. Existing legends, focus indicators and hit targets remain readable and usable. Modern library and import actions sit in the existing menu, library, or saved-playlists views. Opening and dismissing those views preserves the compact player layout and ongoing playback.

## v0.4.2 Windows reliability patch

### PATCH-1 · P0 · Installer, upgrade and recovery

Use the existing packaging scripts and settings backup flow. Run the release candidate on a clean standard-user Windows 11 profile and upgrade an installed v0.4.1 profile seeded with queue, playlists, library folders, custom theme, EQ, radio favorites and playback position. Exercise the installed and portable packages.

- **Acceptance.** Clean setup launches and the chosen shortcuts and Open with entries are available. Declining optional components works. The installer preserves the user's default audio app. Launching one file and a batch from Explorer while Winamp Craft is running reaches the existing player, with one queue for a batch. An upgrade preserves the seeded settings and resumes according to the user's existing preference. A pre-upgrade settings copy can be restored. Uninstall removes the app's registration and shortcuts and preserves user settings and music. Portable mode persists its own settings separately. A canceled setup can be retried without leaving a broken registration.
- **Evidence.** Preserve build and packaging results plus a clean-machine checklist. Confirm installer and ZIP hashes against the candidate checksum file.

### PATCH-2 · P0 · Playback and Windows controls

Use `--windows-integration-check` for repeatability, then exercise real devices and controls. Fix reproduced issues in the existing playback and Windows integration paths.

- **Acceptance.** Hardware media keys, taskbar controls and the Windows media flyout work while the app is focused, unfocused or in the tray. Closing to tray and reopening by clicking the tray icon preserves playback and queue. Explicit Exit ends playback and stops the process. With Windows Default selected, switching speakers or headphones routes playback to the new default. Unplugging a selected USB output falls back to an available default with a visible notice and preserves the track and queue. If no device is available, the app reports the condition and can resume after a device returns. Seek, pause, resume, EQ, waveform, ReplayGain and the existing gapless WAV fixture pass regression checks.
- **Evidence.** Save diagnostic results and a manual device matrix covering built-in output and at least one removable output. Include a real headphone or USB change during playback.

### PATCH-3 · P0 · Classic controls, keyboard and Arabic input

Fix layout or focus regressions against the Classic acceptance checklist. Fix the documented Arabic text entry issue in library search and the tag editor. Exercise Narrator separately from keyboard navigation.

- **Acceptance.** Tab order, visible focus and existing shortcuts work through opening a file, playing and pausing, adjusting volume, using the playlist, and returning from a dialog. Arabic text shows joined letters during editing. Test mixed Arabic and Latin text with digits, caret movement, selection, deletion and paste. The same text matches library search and round-trips through a supported tag edit. Cancel or closing a tag edit leaves the file intact.
- **Evidence.** Capture English and Arabic examples and log the Narrator results for named transport controls, current slider values and focus order. **P1 follow-up.** Fix remaining Narrator/UI Automation gaps. If full support is outside the patch, record the specific limits and carry them into the backlog. Keyboard access remains a patch gate.

### PATCH-4 · P1 · Optional radio and Karaoke

On a network-enabled Windows profile, exercise a known-good direct radio stream and an unavailable source. Test a fresh CPU Karaoke setup and reuse with a configured runtime. Repeat on supported NVIDIA hardware when available.

- **Acceptance.** Radio displays connecting, playing, and failure states and can reconnect. Canceling a connection or optional download leaves local playback usable. After setup, Karaoke can prepare a supported track and reuse its runtime after restart. A canceled setup can be retried. Record CPU and GPU results separately. If a claimed optional setup path fails, fix it or remove that path from the candidate's advertised options until verified.

## v0.5.0 Library and playlist migration

### LIB-1 · P0 · Incremental library and safe upgrade

Reuse the current folder scanner, metadata reader and moved-file matching behavior. Introduce a versioned persistent library index that supports incremental updates and searchable metadata without rewriting the full settings file. Choose the backing store after measuring the v0.4.1 collection load, search and rescan. Keep user preferences and the existing backup flow compatible. Seed from the saved library during upgrade, then refresh it in the background.

- **Acceptance.** A v0.4.2 profile opens with its indexed tracks, playlists, queue, customizations and playback preference intact. A failed or interrupted migration preserves the source settings and the last usable library, and retry completes without duplicate entries. A rebuildable index can be recreated from configured roots while preserving playlists and settings. The user can remove a library folder without deleting its media files.
- **Acceptance.** Local folder changes appear automatically. Watch events are batched and reconciled with startup and on-demand scans. On the reference machine with an idle library, a single supported track added, edited, renamed or removed is reflected within five seconds of the filesystem change completing. Rescans avoid re-reading unchanged file contents. A disconnected removable root shows as unavailable and retains tracks, queue and playlist references. Reconnecting it triggers reconciliation without duplicates. Unique moved-file matches repair references, and ambiguous matches require user selection. Re-indexing can run while music plays.

### LIB-2 · P0 · Browse, search and play albums

Extend the existing Music Library panel. Add folder browsing, album artist and disc metadata, and album actions. Use the current playback and queue paths. Keep playlist search on **J** and expose library search in the library panel.

- **Acceptance.** A listener can add a music folder, browse artists, albums or folders, and find tracks by title, artist, album or filename. Mixed Arabic and English queries are usable by keyboard. Compilation albums group by album artist when it exists. Albums with identical titles from different artists remain distinct. Multi-disc albums sort by disc and track number with a deterministic fallback for missing tags.
- **Acceptance.** **Play album** replaces the active queue and starts the first playable track in album order. **Queue album** appends playable tracks in album order and preserves the current track, position and play or pause state. Either action reports skipped unavailable tracks. If the album has no playable tracks, the queue and playback remain intact. The library shows scan progress, empty results and unavailable folders without opening a new default home screen.

### LIB-3 · P0 · Playlist import and missing-track recovery

Reuse the existing M3U/M3U8 and PLS parser behavior. Add an explicit **Import playlist** action in the saved-playlists view for preview and repair. Preserve immediate Open and ADD behavior for existing users. Build a staged import so the preview and relink actions can be canceled safely.

- **Acceptance.** Preview shows playlist name and counts of resolved, missing and unsupported entries. It resolves relative paths against the playlist's folder and handles absolute Windows paths and Unicode filenames. A supported URL retains the existing stream behavior. Import preserves entry order and intentional duplicates. Cancel leaves the queue and saved playlists intact. Confirmation saves a named playlist without interrupting playback and offers an explicit way to play or queue it. A name collision offers a rename or explicit replacement.
- **Acceptance.** Choose an old folder prefix and its new location to preview replacement paths for multiple entries. Confirm applies verified matches only and keeps unmatched entries visible for later repair. Ambiguous entries are presented for user choice. Missing entries never trigger media moves or deletes. Verify persistence after restart, and regression-test legacy M3U/M3U8/PLS open and M3U export.

### LIB-4 · P0 · Performance and regression evidence

- Benchmark a reproducible **50,000-track** fixture with representative metadata, artwork, missing tags and mixed Arabic and English filenames. Document the reference Windows build, CPU, RAM, drive, fixture, and baseline build. Use a warmed index, at least 30 representative queries, and measure input-to-visible-results with playback idle and during an incremental scan. The proposed gate is **200 ms or less at the 95th percentile** in each run. Record initial scan time and peak memory as baselines for future releases.
- Complete an album playback session while indexing and confirm smooth transport, no audible dropouts, and no sustained UI stalls. Run upgrade, interrupted migration, offline-folder, Unicode import, relink and Classic control regressions in addition to the existing checks. Produce candidate screenshots, package checksums, and a pass, fail or skipped result with evidence for every P0 item.

### v0.5 P1 and deferred work

- P1 includes batch import of multiple playlists and automatic watching of network shares. Keep manual refresh available for reachable shares through the existing folder flow. Ship these additions only after P0 acceptance is complete.
- P2 includes smart playlists, batch tag edits, new decoder formats, WASAPI, deeper ReplayGain work, third-party skins and plugins, streaming-service accounts, video and mobile sync. Keep these in the roadmap after v0.5.

## Owner steering on 2026-12-08

The owner explicitly requested: “proceed with v0.5.0 and will review all together later.” Integrate LIB-1 through LIB-3 after the local patch candidate and prepare LIB-4 evidence for combined review. The earlier patch gate no longer blocks development. Unverified P0 acceptance remains open, and this is not authorization to merge or publish.

## Delivery order and release decision

1. Establish the v0.4.1 baseline with installed and portable profiles, existing commands, and Classic screenshots. Reproduce patch gaps before editing. Work PATCH-1 through PATCH-4, then package separate v0.4.2 candidates for Windows acceptance.
2. Build v0.5 in the order **LIB-1 → LIB-2 → LIB-3 → final LIB-4 acceptance**. Begin performance measurement with LIB-1 and repeat it as each workflow lands. Verify upgrades from both v0.4.1 and v0.4.2 before packaging v0.5.0.
3. For each candidate, record the commit, version, build and test commands, environment, outcomes, known gaps, and where to find logs, screenshots and package hashes. A skipped P0 check stays open until there is evidence. Report P1 deferrals in the candidate notes. Hand over the candidate and evidence for a release decision.

**Project references.** [Current behavior and commands](../README.md) · [Windows verification and open checks](v0.4-feature-report.md) · [Karaoke verification](../KARAOKE_VERIFICATION.md) · [Packaging verification](../packaging/check.ps1)

## Release preparation authorization on 2026-12-08

The owner subsequently requested merging to main and preparing the release with its release notes. This authorizes the merge and release preparation; previous merge holds are superseded. Unverified acceptance remains open and public publication is pending.

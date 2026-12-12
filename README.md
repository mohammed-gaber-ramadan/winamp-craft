# Winamp Craft 0.5.1

[![Download for Windows](https://img.shields.io/badge/Download%20for%20Windows-0969DA?style=for-the-badge&logo=github&logoColor=white)](https://github.com/mohammed-gaber-ramadan/winamp-craft/releases/latest)

Choose the **Windows installer** or the **portable ZIP** under **Assets** on the latest release page.

[تحميل أحدث إصدار لنظام Windows](https://github.com/mohammed-gaber-ramadan/winamp-craft/releases/latest) · اختر المُثبّت أو ملف ZIP المحمول من قسم **Assets**.

Contributors and AI agents must follow the [development governance workflow](GOVERNANCE.md) for every change.

A native Windows player for local music, with original demo audio, vector artwork, themes and visualizers. This is independent software and is not affiliated with Winamp.

Run **Winamp Craft.exe**. Open the lightning menu for **Music library**, **Queue and saved playlists**, **Listening quality**, **Theme editor**, **Visualizer**, **Internet radio**, and **Audio output**. The classic player, ten built-in palettes and eighteen built-in EQ presets remain available.

## Screenshots

**Classic player, equalizer and playlist**

![Winamp Craft classic player with equalizer and playlist](docs/screenshots/classic.png)

**Mini player**

![Winamp Craft mini player](docs/screenshots/mini.png)

**Themes**

![Winamp Craft theme selection](docs/screenshots/themes.png)

## Playback and collections

Local audio decodes incrementally into bounded queues. Playback starts before the complete file is decoded; seeking starts a new reader at the requested timestamp. Stop, pause, resume and track changes preserve EQ, balance, volume, live spectrum and waveform processing. The last track and position are restored paused by default. Enable **Start restored track automatically** only if desired.

Add folders from Music library and rescan in the background. Tracks stay in their original folders. Search titles, artists, albums and genres. Arabic song labels use Windows text shaping and bidirectional layout across the player, playlist, library, saved playlists, history and search. Mixed Arabic/English titles and vowel marks are supported; original Unicode titles and file paths remain unchanged. Windows supplies available metadata; ID3v2 and FLAC embedded artwork are converted to a bounded PNG cache. Missing metadata falls back to the filename and an original music emblem. Full-file fingerprints are computed in the background to reconnect uniquely matching moved files. Ambiguous duplicates remain missing for manual **Locate missing file** recovery. Queue and saved-playlist paths are repaired together.

Open music using the eject button, **L**, or **Ctrl+O** to replace the current playlist and immediately play the first selected track. Canceling the picker or importing an empty playlist keeps the current list. **ADD** appends music to the existing list. Double-click queue rows to play. Drag rows to reorder, right-click for **Play Next**, or use the move buttons. Click **CLEAR** at the bottom of the playlist to stop playback and empty the entire list, then **ADD** to start a new one. Clearing keeps your music files, library, saved playlists and history. Save and reopen named playlists from the queue window; its history contains the last 200 started tracks. M3U/M3U8 and PLS import and M3U export are retained, including supported HTTP(S) entries.

Windows system media controls expose Play, Pause, Stop, Next and Previous when available. Select a named waveOut output or the Windows default from the player menu. Output removal triggers a fallback to the default with a visible message. Hardware media-key routing, device unplugging and system flyout behavior still need a normal desktop acceptance pass.

## Listening and appearance

Compatible consecutive local tracks are preloaded and joined through the same audio output queue without padding or closing the device. The generated continuous-WAV fixture verifies exact frame continuity. Crossfade defaults to zero, so gapless album transitions work without crossfade. Optional linear crossfade is adjustable up to ten seconds. Shuffle uses ordinary track transitions.

ReplayGain offers Off, Track and Album modes, reading ID3 TXXX and FLAC Vorbis-comment gain tags. Album mode falls back to track gain when no album gain is present. Other tag containers and codec-specific encoder-delay behavior require additional fixture coverage. Gain boosts and EQ can clip loud source material; choose lower preamp/volume as needed.

Save, rename, import and export custom EQ presets in Listening quality; built-in presets are retained. The theme editor previews, saves, imports, exports and resets original palettes. Spectrum, waveform and orbit visualizers use live audio. No external skins, copyrighted recordings or third-party visualizer code are bundled.

Internet radio accepts direct HTTP(S) audio URLs supported by Windows Media Foundation and stores named favorites. Connecting, buffering, retry and unavailable-source states are shown. Failed connections retry up to three times with increasing delays; Reconnect starts another attempt. Station playlists/HLS, DRM and embedded web players are not supported. Radio/network playback is implemented but not accepted in this environment: its loopback test encounters WinINet 0x80072EE4 under the restricted account.

## Windows integration (0.4)

**Open with.** The installer registers Winamp Craft for the current user, for MP3, WAV, FLAC, M4A, AAC, WMA, AIFF, AIF, OGG, M3U, M3U8 and PLS. It appears in File Explorer's *Open with* list, in the right-click *Open with Winamp Craft* command, and in Settings > Default apps. It never makes itself the default. Uninstall removes only its own entries. Opening files while the player runs hands them to that player; a group of files opened together becomes one playlist.

**Taskbar, media keys and sound devices.** Hovering over the taskbar button shows the cover, title, artist and Previous, Play/Pause and Next buttons. The Windows media flyout and media keys control playback and show the cover. With *Windows default* chosen as the output, playback follows speaker and headphone changes and says where the sound went.

**Mini player.** Ctrl+M, the title-bar button or the tray menu switches to a small always-on-top window (title, transport, seek, volume, lyrics, sleep timer and menu). Switching *TOP* off lets it go behind other windows.

**Sleep timer.** Stops after a chosen number of minutes or at the end of the current track, with an optional fade-out. Your volume comes back for the next song.

**Lyrics.** Shows a same-name .lrc file, or lyrics embedded in the song (ID3 USLT/SYLT, FLAC LYRICS comments, or what Windows reads from other formats). Timed lines are highlighted and clickable. Arabic lines are shaped and read right to left.

**Arabic and English interface.** Choose the language in the player menu; Arabic Windows starts in Arabic. Menus, dialogs, settings, tooltips and messages are translated, and dialogs line up right to left. The classic player face keeps its English legends, like the original.

**Tag editor.** *Edit tags…* is in the playlist right-click menu, the music library and the player menu. Edit title, artist, album, track number and cover (PNG/JPEG up to 10 MB), then use *Preview changes* to compare before and after. *Save to file* only becomes available after a preview. MP3 (ID3v2.3/2.4) and FLAC tags are rewritten here, keeping all other tag fields; the audio is copied byte for byte and checked before the original file is replaced. M4A and WMA text fields are saved through Windows; Windows can't store their covers. If the song is playing, it pauses briefly while saving and then continues.

**Backup.** *Back up settings and playlists…* saves playlists, the play queue, radio favorites, custom EQ presets, themes, music folders and preferences to one `.wcbackup` file. Machine-specific paths such as the Karaoke runtime are left out. *Restore from backup…* shows what the file holds and either merges it into your collections (same-named items take the backup's version) or replaces them.

## Karaoke vocal control

Click **KARAOKE** above the song display or use **Karaoke vocal control** in the player menu. Prepare a local song in the background, then adjust **Vocals**, select **Instrumental**, or return to **Original** while preserving playback position and pause state. Preparation supports progress, cancellation, retry and a validated local cache; generated files can be cleared without touching music. An optional local Demucs runtime and model are required; CPU and automatic CUDA selection are implemented. No model or runtime is bundled. Read [KARAOKE.md](KARAOKE.md) for setup, download estimates, licensing and limitations, and [KARAOKE_VERIFICATION.md](KARAOKE_VERIFICATION.md) for actual tests and unverified model/listening quality.


## v0.5.0 library and playlists

Music library now keeps a versioned index separately from preferences. First launch seeds it from the saved library and preserves `settings.before-v0.5.0.json`; a committed index is required before settings omit the old library. Changed metadata is appended in complete transactions, interrupted final writes are ignored and repaired on retry, and the index can be rebuilt without changing music or saved playlists. Local Windows folder notifications trigger batched background reconciliation; startup and **Rescan folders** reconcile changes made while closed. Unchanged files reuse their size/modified-time stamps and metadata. Disconnected folders retain unavailable entries. **Remove folder** removes its library entries and keeps media files and saved references. Network shares use manual refresh in this candidate.

Browse **Artists**, **Albums**, **Genres**, or **Folders**, and search title, artist, album, album artist, genre or filename. Album artist separates same-named albums and groups compilations. Disc and track numbers determine album order, with the path as a stable fallback. Select an album for **Play album** (replace queue and start) or **Queue album** (append and keep playback). Unavailable tracks are skipped with a notice; an entirely unavailable album keeps the current queue.

In **Queue and saved playlists**, **Import playlist** previews M3U/M3U8 and PLS files, preserving order, Unicode and intentional duplicates. Resolved, missing and unsupported counts are shown. Choose or type an old folder prefix and a new location, preview verified paths, then apply repairs to the draft. **Locate file** lets you choose among ambiguous copies. Known library fingerprints must match; unknown entries are checked for a supported existing file. Nothing moves or deletes media. Cancel discards the entire draft. Saving requires a name and explicit replacement permission for a collision, keeps missing entries for later repair, and leaves playback intact. Saved playlists have explicit **Play**, **Queue**, and **Repair** actions. Existing Open/ADD behavior and M3U export remain available.

This library update shipped in [v0.5.0](https://github.com/mohammed-gaber-ramadan/winamp-craft/releases/tag/v0.5.0). See [candidate evidence](docs/v0.5.0-candidate.md) for verification and outstanding Windows and library acceptance.

## v0.4.2 reliability changes carried forward

Arabic library search, track search and tag fields open a small native Windows text editor when activated; English fields switch to it when Arabic is entered. Windows joins letters while editing and handles mixed-script carets, selection and paste. Apply returns a draft to the existing view; Cancel leaves that draft unchanged. Tags still require Preview and Save to file. The Classic face remains the v0.4.1 baseline.

Audio output failures at startup and while reopening now retry without terminating the worker. The track and queue remain available; after a complete output outage, playback can be resumed when an output returns. A missing named output produces a visible fallback message. Track search requests initial focus once, allowing Tab to leave the field.

Run `--native-text-check <file.png>` to capture and verify the native editor without taking focus. `packaging/candidate-check.ps1` collects isolated runtime and rendering evidence. Its forced render densities do not substitute for actual Windows scaling or monitor tests. See [candidate acceptance](docs/v0.4.2-candidate.md) for the release gate.

## Settings and Windows behavior

Portable mode uses a portable.txt marker and settings.json beside the executable. Installed mode uses %APPDATA%/Winamp Craft/settings.json. Existing executable-adjacent settings are read first. Development builds also migrate the original project settings. Before upgrading a legacy file, a settings.before-roadmap.json backup is made. Settings writes use a temporary file and rename; unknown fields are retained. An unreadable or invalid saved file is preserved and automatic saving is disabled with a visible explanation.

Close hides the player only when Windows accepted its tray icon. Tray playback continues; click the icon to reopen or use its playback menu. Choose Exit to fully quit. If tray registration fails, Close exits safely.

The new views use standard egui controls with labels, focus and keyboard navigation. Custom transports have descriptive widget metadata; sliders support arrow keys and show focus. Native Windows screen-reader integration remains incomplete because downloading the optional AccessKit dependency was blocked by the approval policy. High-DPI rendering preserves native display density; a real Narrator and multi-monitor DPI pass is still required.

## Build, test and package

Install Rust/MSVC and the Visual Studio C++ tools with a Windows SDK. From an x64 Native Tools prompt:

    build.cmd --release
    check.cmd
    powershell -NoProfile -ExecutionPolicy Bypass -File packaging/package.ps1
    powershell -NoProfile -ExecutionPolicy Bypass -File packaging/check.ps1

Use --offline after dependencies are cached. The setup EXE opens a step-by-step wizard (packaging/setup-wizard.ps1): it detects an existing installation and offers an update, lets the person choose shortcuts, Open with and Karaoke (none, CPU or NVIDIA GPU; existing Karaoke components are reused), and can start the player at the end. Run it with -Preview <page> to look at a page without installing. The program icon is drawn and embedded by build.rs; assets/winamp-craft.ico is generated from it. Settings copies are kept in the settings folder's backups subfolder (newest 10). Optional machine-specific setup goes in ignored build-local.cmd. A portable ZIP and a per-user Windows setup EXE are written to dist/. The setup installs under LocalAppData/Programs/Winamp Craft, adds a Start menu shortcut and uninstall registration, and keeps settings during upgrades/uninstall. IExpress builds from relative paths to support project paths containing spaces. Packages are unsigned.

packaging/check.ps1 tests the payload in target/install-check without changing the real Start menu or registry. A separate clean Windows machine must verify setup launch, real registration, uninstall, Windows policy/signing prompts, codec availability, system playback controls, actual tray clicks, device removal and Narrator. Do not treat the isolated payload check as a completed clean-machine acceptance test.

GitHub Actions runs Windows builds, regression tests and packaging. A version tag matching Cargo.toml prepares an unpublished draft release with the text in [RELEASE_NOTES.md](RELEASE_NOTES.md). v0.5.1 documents the development workflow for future changes. [Development governance](GOVERNANCE.md)

يوثّق الإصدار 0.5.1 آلية تطوير الإصدارات القادمة. يمكن تنزيل المُثبّت أو النسخة المحمولة من صفحة الإصدارات على GitHub. [ملاحظات الإصدار](RELEASE_NOTES.md)

Diagnostic modes (never change user settings):

- --audio-smoke-test [local-file]: Windows output, spectrum, pause/seek/resume/stop.
- --roadmap-smoke-test: requires check.cmd's generated two-hour fixture; measures startup and private memory, seeking near the end, paused restore, output switching and missing-file errors.
- --feature-smoke-test: presets and native tray lifecycle, with an explicit registration SKIP for a restricted shell.
- --windows-integration-check: on a normal desktop, checks the tray icon, taskbar buttons, the Windows media session, output switching, handing files to a running copy, the mini player and the sleep timer, using a silent tone and private settings; writes windows-integration-check.txt.
- --screenshot shots/player.png: exports the player and exits. Also --mini, --language ar|en, --show-menu, --show-lyrics, --show-sleep and --show-tags <song>. Optional --show-library, --show-karaoke, --show-listening, --show-theme-editor, --show-radio or --show-visualizer opens a new view for inspection; --theme 0..9, --show-themes and --show-presets are retained.
- Run the ignored network fixture explicitly from a normal Windows desktop: check.cmd -- --ignored.

Ctrl+M switches the mini player; L / Ctrl+O opens files; X plays; C / Space pauses/resumes; V stops; Z/B previous/next; Left/Right seek; Up/Down adjust volume; J searches; Delete removes; Ctrl+S exports M3U; Alt+G/Alt+E toggle panels. Tab navigates controls and arrow keys adjust focused sliders.

Generated fixtures, media, local settings, caches, packages and verification outputs are excluded from Git. Exact third-party dependency versions are in Cargo.lock; package notices and collected license texts accompany the binaries.

Implementation references: [Microsoft Source Reader guide](https://learn.microsoft.com/en-us/windows/win32/medfound/processing-media-data-with-the-source-reader), [supported protocols](https://learn.microsoft.com/en-us/windows/win32/medfound/supported-protocols), [supported formats](https://learn.microsoft.com/en-us/windows/win32/medfound/supported-media-formats-in-media-foundation).

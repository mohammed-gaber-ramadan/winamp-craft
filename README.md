# Winamp Craft 0.3

A native Windows player for local music, with original demo audio, vector artwork, themes and visualizers. This is independent software and is not affiliated with Winamp.

Run **Winamp Craft.exe**. Open the lightning menu for **Music library**, **Queue and saved playlists**, **Listening quality**, **Theme editor**, **Visualizer**, **Internet radio**, and **Audio output**. The classic player, ten built-in palettes and eighteen built-in EQ presets remain available.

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

## Karaoke vocal control

Click **KARAOKE** above the song display or use **Karaoke vocal control** in the player menu. Prepare a local song in the background, then adjust **Vocals**, select **Instrumental**, or return to **Original** while preserving playback position and pause state. Preparation supports progress, cancellation, retry and a validated local cache; generated files can be cleared without touching music. An optional local Demucs runtime and model are required; CPU and automatic CUDA selection are implemented. No model or runtime is bundled. Read [KARAOKE.md](KARAOKE.md) for setup, download estimates, licensing and limitations, and [KARAOKE_VERIFICATION.md](KARAOKE_VERIFICATION.md) for actual tests and unverified model/listening quality.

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

Use --offline after dependencies are cached. Optional machine-specific setup goes in ignored build-local.cmd. A portable ZIP and a per-user Windows setup EXE are written to dist/. The setup installs under LocalAppData/Programs/Winamp Craft, adds a Start menu shortcut and uninstall registration, and keeps settings during upgrades/uninstall. IExpress builds from relative paths to support project paths containing spaces. Packages are unsigned.

packaging/check.ps1 tests the payload in target/install-check without changing the real Start menu or registry. A separate clean Windows machine must verify setup launch, real registration, uninstall, Windows policy/signing prompts, codec availability, system playback controls, actual tray clicks, device removal and Narrator. Do not treat the isolated payload check as a completed clean-machine acceptance test.

GitHub Actions runs Windows builds, regression tests and packaging. A version tag matching Cargo.toml prepares an unpublished draft release with the text in RELEASE_NOTES.md. Version 0.3.0 is tagged locally as v0.3.0; nothing has been pushed or published. See VERIFICATION.md and roadmap-delivery.txt for actual results and commits.

Diagnostic modes (never change user settings):

- --audio-smoke-test [local-file]: Windows output, spectrum, pause/seek/resume/stop.
- --roadmap-smoke-test: requires check.cmd's generated two-hour fixture; measures startup and private memory, seeking near the end, paused restore, output switching and missing-file errors.
- --feature-smoke-test: presets and native tray lifecycle, with an explicit registration SKIP for a restricted shell.
- --screenshot shots/player.png: exports the player and exits. Optional --show-library, --show-karaoke, --show-listening, --show-theme-editor, --show-radio or --show-visualizer opens a new view for inspection; --theme 0..9, --show-themes and --show-presets are retained.
- Run the ignored network fixture explicitly from a normal Windows desktop: check.cmd -- --ignored.

L / Ctrl+O opens files; X plays; C / Space pauses/resumes; V stops; Z/B previous/next; Left/Right seek; Up/Down adjust volume; J searches; Delete removes; Ctrl+S exports M3U; Alt+G/Alt+E toggle panels. Tab navigates controls and arrow keys adjust focused sliders.

Generated fixtures, media, local settings, caches, packages and verification outputs are excluded from Git. Exact third-party dependency versions are in Cargo.lock; package notices and collected license texts accompany the binaries.

Implementation references: [Microsoft Source Reader guide](https://learn.microsoft.com/en-us/windows/win32/medfound/processing-media-data-with-the-source-reader), [supported protocols](https://learn.microsoft.com/en-us/windows/win32/medfound/supported-protocols), [supported formats](https://learn.microsoft.com/en-us/windows/win32/medfound/supported-media-formats-in-media-foundation).
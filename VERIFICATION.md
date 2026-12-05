# Verification and remaining acceptance work

Roadmap baseline: local main ace9111 (Publish Winamp Craft source). The worktree was clean before creating feature/winamp-craft-roadmap from local main. That initial roadmap delivery left main unchanged. The subsequent Arabic-label fix was prepared on fix/arabic-song-labels from the current roadmap application; the owner explicitly requested merging the fixed application to local main. No remote tag or release publication was performed.

## Arabic-label fix verification (2026-12-05)

- Shared Windows GDI shaping renders joined Arabic and bidirectional mixed Arabic/English song labels. Segoe UI is loaded from the local Windows installation, without redistributing the font.
- Player/marquee, numbered playlist rows, library, saved playlist names, history, search and title/path tooltips share the display renderer. Stored Unicode, file paths and search matching are unchanged.
- Native shaping regression covers vowel marks, mixed text, Arabic digits, ampersands, joining and texture reuse. Fresh offline suite: 14 passed, 0 failed, 1 existing network test ignored.
- Release Arabic fixtures in target/arabic-player.png, target/arabic-library.png, target/arabic-queue.png and target/arabic-search.png were regenerated and visually inspected. Joined letters appear without missing-glyph boxes; the main playlist keeps its numbering and durations in separate columns.
- The audio smoke check exposed a fixed-delay startup assumption while build checks were running. An isolated rerun passed; the diagnostic now waits for real output progress within its existing ten-second deadline, with failure state details.
- Saved settings SHA256 before verification: 33BCF96CF4D30D2B0A7DDDC7C2E61550AAFCFAC82609CE2A85BE378F1BD80987. Final artifact and merge results are recorded in target/arabic-fix-delivery.txt.
- Existing roadmap limitations below remain applicable; this fix does not establish normal-desktop tray acceptance or exact likeness to an original Winamp capture.

## Implemented phases

1. Bounded incremental decoding, responsive seeking and controls, actionable local-file errors, persisted paused track/position restoration.
2. Background folder and individual-file metadata indexing, tracks/artists/albums/genres search, ID3/FLAC artwork, missing-file status, unique full-content relinking and manual recovery. Original files stay in place.
3. Play Next, drag and keyboard reorder, history, named playlists, existing playlist formats, Windows System Media Transport Controls and output selection/fallback.
4. Continuous local-track mixer, track/album ReplayGain, optional crossfade, custom EQ save/rename/import/export with existing presets preserved.
5. Live spectrum/waveform/orbit views, custom theme editor with ten built-in themes retained, HTTP(S) direct-radio favorites and bounded reconnect attempts.
6. Portable ZIP, per-user installer, Windows CI and draft tag-release workflow, focus/keyboard/widget labels, safer settings migration and diagnostics.

## Actual verification

- check.cmd --offline: 13 passed, 0 failed, 1 explicitly ignored network test.
- The two-hour generated original WAV delivers samples before EOF and seeks to its final second; generated files remain ignored under target/.
- The continuous-WAV pair test verifies every joined stereo frame against the original continuous tone, with zero inserted or dropped frames.
- Filter, ReplayGain/crossfade, metadata tag, moved-file, duplicate-match, settings migration/round-trip and queue-identity regression tests pass.
- Native demo and local-file audio smoke checks pass: actual Windows output, live spectrum, pause, seek, resume and stop.
- Native roadmap diagnostic passes: two-hour startup, seek to 7,198 seconds, paused restore, output switching and missing-file error. Measured values are in target/release/roadmap-smoke-test.txt and roadmap-delivery.txt.
- Native tray lifecycle/presets check passes through its helper window. Actual Shell_NotifyIcon registration is explicitly SKIP because Windows rejected it for the restricted account. Real tray clicks have not been accepted.
- Craft Anything rebuild_check build and 688 x 870 app screenshot checks passed. The first tool call timed out at one minute, but the activity feed recorded both checks passing after 99 seconds. A final check is run after packaging the latest source.
- Release build and Windows package creation pass. packaging/check.ps1 verifies isolated payload install, upgrade with an existing settings sentinel and uninstall while preserving that sentinel.
- GitHub workflows are prepared locally and have not run remotely.

## Known incomplete or unverified requirements

- Native screen-reader integration is incomplete. The optional AccessKit dependency update was denied: MCP tool call requires approval, but approval policy is never. Widget metadata and keyboard focus are present; Narrator acceptance is still required.
- HTTP(S) radio and reconnect logic are implemented but successful network playback is unverified. The original loopback fixture fails under this account with WinINet 0x80072EE4; it remains an ignored test with an explicit explanation. Run check.cmd -- --ignored from a normal Windows desktop. External MP3/AAC/WMA station and HTTPS fixtures remain required.
- Embedded artwork extraction is covered for ID3v2 and FLAC, including native JPEG/PNG conversion; artwork in other containers is not yet extracted. ReplayGain currently covers ID3 TXXX and FLAC Vorbis comments.
- Actual hardware media keys, Windows media flyout, speaker/headphone unplugging, high-DPI multi-monitor changes and screen readers require interactive Windows acceptance.
- Clean-machine setup launch, real Start menu/uninstall registration, codec availability, upgrade from a prior installation and uninstall require a separate clean Windows machine. Isolated payload checks do not cover those OS integrations.
- Gapless frame continuity is verified for PCM WAV. Codec-specific encoder padding/delay behavior, long listening sessions and an audible hardware transition check remain required.
- Packages are unsigned candidates for review. No release was published.

## GitHub blocker

The configured GitHub search for repo:mohammed-gaber-ramadan/winamp-craft returned exactly:

    MCP tool call requires approval, but approval policy is never

The feature branch is committed locally. No push or draft pull request could be created, and no alternative credential or network route was used after that rejection.

## Reproduce

    check.cmd --offline
    build.cmd --release --offline
    target\release\winamp-craft.exe --audio-smoke-test
    target\release\winamp-craft.exe --audio-smoke-test target\two-hour-original.wav
    target\release\winamp-craft.exe --roadmap-smoke-test
    target\release\winamp-craft.exe --feature-smoke-test
    powershell -NoProfile -ExecutionPolicy Bypass -File packaging/package.ps1
    powershell -NoProfile -ExecutionPolicy Bypass -File packaging/check.ps1

The ignored test is deliberately not counted as a pass. See roadmap-delivery.txt for the final commit hashes, diagnostic reports and package hashes.

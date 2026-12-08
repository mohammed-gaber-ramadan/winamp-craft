# Winamp Craft v0.5.0

Prepared 2026-12-08. This release combines the library and playlist update with the reliability fixes developed after v0.4.1.

## Library and playlists

- Browse music by artist, album, genre or folder, with cached search and virtualized lists.
- Play or queue a complete album in disc and track order, using album-artist metadata to keep collections together.
- Keep the library up to date through local-folder notifications and incremental scans that reuse unchanged metadata. Unavailable folders remain indexed; network folders use manual refresh.
- Import Unicode M3U/M3U8 and numbered PLS playlists with missing/unsupported entry previews, duplicate preservation and explicit replacement of existing playlists.
- Repair missing playlist files through folder-prefix replacement or individual matching; play, queue or repair saved playlists.
- Store the library in a separate versioned journal with guarded migration, an original-settings backup, interrupted-write recovery, durable moved-file aliases and index rebuilding.

## Reliability fixes

- Keep the audio worker available when no output opens at startup and retry output recovery. Missing selected outputs fall back visibly to Windows default; a complete outage retains the track and queue.
- Edit Arabic and mixed-script searches and tag drafts through native Windows dialogs with joined text. Cancel preserves drafts; tag files change only after Preview and Save.
- Prevent track search from repeatedly taking focus, and allow Escape to dismiss it while its field has focus.
- Retain the Classic layout, shortcuts, immediate Open/ADD behavior and M3U export.

## Packages and upgrade

Use Winamp-Craft-0.5.0-Setup.exe for the installed player or extract Winamp-Craft-0.5.0-Portable.zip for a separate portable profile. SHA256SUMS.txt identifies both packages. Both include these notes and license information. Back up settings and playlists before upgrading; library migration also preserves the original settings file.

## Verification and known limitations

The local release build and 56 automated tests passed; one pre-existing network fixture remains ignored. A synthetic 50,000-entry native search probe measured about 32 ms at the 95th percentile; this is not physical 50,000-file acceptance. Detailed evidence and remaining checks are in docs/v0.5.0-candidate.md and docs/v0.4.2-candidate.md.

Manual acceptance remains open for real installed-profile upgrades, removable drives and outputs, full playlist import/save/restart workflows, physical Arabic keyboard/IME editing, Windows media keys and tray interactions, actual DPI/monitor changes and Narrator. Taskbar and media-service diagnostics failed in the restricted session. Original Winamp likeness is unverified; Classic comparisons use the existing Craft baseline.

Automatic network-share watching, multiple-playlist batch import, radio network acceptance and fresh real CPU/GPU Karaoke setup remain deferred. The owner authorized merging to main and preparing this release; public publication and completion of the remaining acceptance checks are separate steps.

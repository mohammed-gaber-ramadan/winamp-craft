# Winamp Craft v0.3.0

Winamp Craft 0.3 adds karaoke vocal control, better Arabic song titles and simpler playlist handling to the classic-style Windows player.

## Highlights

- **Karaoke vocal control.** Prepare a local song in the background, then switch between Original, Reduced Vocals and Instrumental. Your position, pause state, volume and EQ stay the same. Prepared songs are saved in a local cache and reused, and that cache can be cleared without touching your music. CPU and automatic NVIDIA CUDA processing are supported through an optional local runtime, which is not bundled. See KARAOKE.md for setup.
- **Synced lyrics.** A local .lrc file with the same name as the song is shown in time with the music. Nothing is downloaded.
- **Arabic song labels.** Arabic and mixed Arabic/English titles use Windows text shaping and right-to-left layout everywhere in the app.
- **Playlist.** Opening music now replaces the playlist and starts playing. The new **CLEAR** button stops playback and empties the list.

## Windows downloads

- Portable ZIP: unpack and run.
- Per-user Windows installer.
- SHA256SUMS.txt to check the downloads.

The packages are unsigned. The release build, 28 regression tests (one network test skipped) and isolated install, upgrade and uninstall checks passed. Karaoke was tested with real Arabic and English recordings on CPU and CUDA. Still to check on a clean machine: real tray-icon clicks, Narrator, live internet radio, hardware media keys and how good the karaoke separation sounds.

# Winamp Craft v0.4.1

A fix release for 0.4.0.

- **Step-by-step installer.** Setup is now a normal Windows wizard: Welcome, Options, Karaoke, Installing and Finished, with Back, Next and Cancel. If Winamp Craft is already installed, it offers to update it and saves a copy of your settings first. It closes a running player for you.
- **Installer options.** Start menu entry, desktop shortcut, and "Open with Winamp Craft" for music files. You can also start the player when setup finishes.
- **Karaoke choice in setup.** Choose not now, the processor (CPU, about 0.5–0.7 GB) or NVIDIA graphics (GPU, about 3 GB, only offered when a card is found). Karaoke parts already on the PC are found and kept, so nothing is downloaded twice. Download progress is shown and can be cancelled.
- **Karaoke in the player.** The Karaoke window now shows a clear "Karaoke components" box. It says whether the parts are installed, lets you use ones already on the PC, or offers the CPU or GPU download. A graphics-card set-up is now also used for processor mode instead of asking to download again.
- **Program icon.** The gold lightning icon is built into the program, so Start, the taskbar, File Explorer and Apps & features show it.
- **Crash fixed.** The player could stop with "Winamp Craft.exe has stopped working" when the taskbar preview refreshed during startup. Windows callbacks can no longer stop the program.
- **Settings protection.** Test runs never save settings. The player keeps the last 10 copies of your settings, and *Restore earlier settings…* in the menu brings one back.

# Winamp Craft v0.4.0

Winamp Craft 0.4 fits in better with Windows. It adds a mini player, a sleep timer, offline lyrics, an Arabic interface, a tag editor and one-file backups.

## Highlights

- **Open with Winamp Craft.** The installer adds Winamp Craft to File Explorer's *Open with* list and right-click menu for MP3, WAV, FLAC, M4A, AAC, WMA, AIFF, OGG, M3U, M3U8 and PLS files, and to Settings > Default apps. It never takes over a file type by itself. Files opened while the player is running go to that player. Several files opened together become one playlist.
- **Taskbar controls.** Hover over the taskbar button to see the cover, title, artist and Previous, Play/Pause and Next buttons.
- **Media keys and sound devices.** The Windows media flyout and keyboard media keys control playback and show the cover. When the output is set to *Windows default*, playback follows you as you switch between speakers and headphones.
- **Mini player.** A compact window with the title, playback buttons, seek and volume. It stays above other windows if you want. Open it with Ctrl+M, the new title-bar button or the tray menu.
- **Sleep timer.** Stops playback after 15–180 minutes, or when the current song ends. It can fade out gently first.
- **Offline lyrics.** Shows a matching .lrc file or lyrics stored inside the song (MP3 and FLAC, plus whatever Windows reads from other formats). With timestamps, the current line is highlighted and you can click a line to jump there. Arabic lyrics read right to left.
- **Arabic and English interface.** A language switch in the menu translates menus, dialogs, settings and messages. In Arabic, windows read right to left. Arabic Windows starts in Arabic.
- **Music tag editor.** Edit the title, artist, album, track number and cover art. You see a preview before anything is saved. MP3 and FLAC support everything; M4A and WMA support the text fields only. The audio is copied unchanged and checked before the original file is replaced.
- **Settings and playlist backup.** Save playlists, the play queue, radio favorites, custom EQ presets, themes and preferences to one `.wcbackup` file. Restore it on another PC by merging or replacing.

## Windows downloads

- Portable ZIP: unpack and run.
- Per-user Windows installer.
- SHA256SUMS.txt to check the downloads.

The packages are unsigned. See `docs/v0.4-feature-report.md` for what was tested and what still needs a person at the keyboard.

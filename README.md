# Winamp Craft

A native Windows music player with the classic three-panel arrangement, smooth high-DPI typography, shared vector icons in the titlebar and both playback rows, beveled silver transport buttons and a gold lightning emblem. Button labels fit and center within their faces, with theme-aware hover, pressed and keyboard-focus states. Run **Winamp Craft.exe** or use Craft Anything's Open app button.

## Themes and equalizer

Click the gold lightning button at the lower right of the main player, or choose **Themes (10)** from the top-left lightning menu. A preview list offers ten smooth interpretations: Winamp Classic, Winamp Modern, Bento, Big Bento, MMD3, Multipass, Nucleo NLog, Spirit, Quinto Black CT and Fusion AMPdeck. They share the classic layout and apply immediately. These are original built-in palettes inspired by familiar skins; they are not the original downloadable skins or a claimed popularity ranking. No external skin loader is included.

Choose **PRESETS** in the equalizer, or **Equalizer presets (18)** in the player menu. Options include Flat, Rock, Pop, Jazz, Classical, Dance, Electronic, Hip-hop, Bass boost, Bass & treble, Treble boost, Vocal, Acoustic, Live, Full bass, Headphones, Soft and Speech. The active name appears above the response curve; moving a band changes it to Custom. The presets process actual audio and enable the EQ. Boosted presets reduce preamp to provide headroom; you can adjust it afterwards. RESET restores a flat response. Double-click a band to reset that band.

Theme choices, audio settings, panel sizes and playlist are saved locally in settings.json. Existing saved playlists and EQ values are retained when upgrading.

## Notification area

Close (X or Alt+F4) hides the window to the Windows notification area by default and music continues. Click the gold lightning tray icon to reopen, or right-click it for Show, Play / Pause, Previous, Next and **Exit Winamp Craft**. Opening the executable again also restores the running player. Windows controls whether the icon appears directly on the taskbar or inside its hidden-icons popup.

To fully stop the application, choose **Exit Winamp Craft** in the tray or player menu. Disable **Close to notification area (keep playing)** in the player menu if Close should exit instead. If Windows cannot register the notification icon, Close exits rather than hiding an inaccessible player. The icon is removed on exit and registered again if Windows Explorer restarts.

## Music and shortcuts

Press L to add music, or drop audio files onto the window. Double-click a playlist row to play. Three original synthesized demo tunes are included.

- X play; C / Space pause or resume; V stop; Z / B previous / next.
- Left / Right seek five seconds; Up / Down volume; mouse wheel over player adjusts volume.
- J find a track; Delete remove selected; Ctrl+S save M3U.
- Alt+G / Alt+E show equalizer / playlist.
- Right-click or use the top-left lightning menu for files, folders, themes, presets, size and options.
- Double-click the title to fold the player; drag the title to move it.

Windows Media Foundation decodes local music; Windows waveOut supplies audio. Format support (MP3, WAV, FLAC, M4A/AAC, WMA, Ogg, etc.) depends on installed Windows codecs. DRM files and online playlist URLs cannot be played. Local M3U/M3U8 and PLS import and M3U export are supported. Large files are decoded in a background thread before playing and can take time and memory. The spectrum is computed from decoded audio. No original recordings, skin assets or plug-in code are bundled.

## Build and verification

Install Rust with the MSVC toolchain and the Visual Studio C++ build tools with a Windows SDK. From a Visual Studio **x64 Native Tools Command Prompt**, run `build.cmd` (or `cargo build --locked`) in the repository folder. The first build downloads the dependencies recorded in Cargo.lock; after they are cached, `build.cmd --offline` works without network access. Run `target\debug\winamp-craft.exe`, or copy it to `Winamp Craft.exe` in the repository folder for Craft Anything. `check.cmd` runs the audio filter, real WAV decoder and settings migration/round-trip tests; `check.cmd --offline` uses cached dependencies.

Machine-specific toolchain setup can be placed in an optional `build-local.cmd`, called by both scripts and excluded from Git. The published source contains Cargo.toml, Cargo.lock, both build scripts and all Rust modules. Generated executables, caches, screenshots, verification reports, local settings, playlists, credentials and media files are excluded by .gitignore. The three demo tunes and vector artwork are generated in Rust; there are no separate assets to redistribute. Third-party dependencies retain their own licenses. This is an independent project and is not affiliated with Winamp.

- `winamp-craft.exe --screenshot shots/example.png` exports a nonblank PNG and exits without saving settings or creating a tray icon. Optional `--theme 0` through `--theme 9`, `--show-themes`, and `--show-presets` capture specific appearances. Screenshot mode uses an inactive bottom-level window.
- `winamp-craft.exe --audio-smoke-test [local-file]` checks Windows output, decoded playback, spectrum, pause, seek, resume and stop. Without a file it uses a built-in synthesized demo. For a file-based check, provide your own local audio file at least 12 seconds long; test recordings are excluded from the source repository.
- `winamp-craft.exe --feature-smoke-test` uses isolated default settings to verify all 18 presets reach the live audio state, notification icon registration, native window hiding on Close, continued audio while hidden, native tray Show/Exit command delivery and window restoration. It exits and writes feature-smoke-test.txt on successful lifecycle checks. If the restricted build account cannot register with the Windows shell, the report explicitly marks icon registration SKIP and tests the remaining lifecycle with an unregistered helper window. This allowance exists only in verification mode; normal use never hides without an accepted icon. It does not overwrite user settings. Run it with no existing player instance.

Theme-name references: [MMD3 archive](https://winampheritage.com/skin/mmd3/122902), [community skin discussion](https://getwacup.com/community/index.php?topic=2560.0), [Winamp skin archive](https://qmmp.ylsoftware.com/files/skins/winamp-skins/). Names acknowledge their inspiration; artwork and palettes here are independently drawn.

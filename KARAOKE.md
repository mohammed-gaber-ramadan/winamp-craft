# Karaoke and synced lyrics (Windows)

Open a supported local audio track and click the Karaoke mode indicator above its title, or choose Karaoke from the player menu.

- **Original** plays the untouched original mix.
- **Reduced Vocals** enables the slider, labeled **Vocals 30%**, for example.
- **Instrumental** mutes the separated vocal stem.
- The selected button is highlighted. The mode stays visible above the title when the panel closes.

Switching modes preserves position, pause/play state, volume and EQ. Preparation and cache hits retain your selected mode. A saved non-Original selection can resume from a valid cache after restart.

## Prepare once, replay from cache

The player checks its existing cache automatically when a local track changes and when Karaoke opens. Full source/model/stem content validation runs on a background worker. A valid hit shows **Karaoke ready**, without starting Python or separation. The original Demucs worker and cache identity were retained, so existing compatible results remain reusable.

Use **Processing device** at the top to choose **CPU** or **NVIDIA GPU** for future preparation. The detected GPU name and acceleration readiness appear beneath it. Changing this choice never starts reprocessing or interrupts playback. A saved result keeps its actual processor origin, even if a different processor is now selected.

If a result is missing or invalid, choose **Prepare on CPU** or **Prepare on NVIDIA GPU**. **Reprocess on CPU / NVIDIA GPU** explicitly runs separation again; a failure or cancellation retains any previously valid result. The progress view reports Reading track, Separating vocals and Saving result, with measurable progress. Closing the panel leaves preparation running. Reopen it for status and Cancel preparation; completion posts a notice in the player without changing playback.

Changing tracks cancels the old job and disconnects its events. A stale result cannot attach to another track. Source/model content changes invalidate cache keys; size/time changes also invalidate active results. Original files are read-only.

## Set up Karaoke in the app

On first use choose **Set up Karaoke / Retry setup**. Estimated download budgets appear before starting:

- CPU: approximately 400–700 MB; allow 2 GB free.
- Optional NVIDIA GPU: approximately 3 GB; allow 6 GB free.
- The model checkpoint itself is about 80 MiB.

Download sizes depend on upstream dependencies. Downloads with known byte lengths show a percentage; installation stages use a spinner. Setup can be canceled and retried. Advanced setup contains manual runtime/model selection and diagnostic details.

Existing installations are detected, including the CPU runtime/model in app/target/debug. Newly installed runtimes live under **%LOCALAPPDATA%\\Winamp Craft\\karaoke**, with separate CPU and GPU installations shared by debug/release builds and retained across app updates. An active installation pointer is written only after verification succeeds. Failed/canceled GPU setup leaves CPU files and the current backend selection intact. Incomplete setup directories may remain for diagnosis; no music is stored there.

The app verifies Python 3.11, Demucs 4.0.1, PyTorch 2.5.1, the full checkpoint SHA256, model structure and (for GPU activation) a CUDA device allocation. CPU is the default. Optional compatible NVIDIA systems include RTX 3070; driver and PyTorch CUDA availability are verified rather than assumed from the device name. A previously saved GPU preference can fall back to a valid CPU runtime. Actual processing backend/device and CPU fallback appear in the ready status and cache manifest.

If no usable Python 3.11 is present, explicit setup downloads a private [official Python NuGet distribution](https://docs.python.org/3.11/using/windows.html#the-nuget-org-packages). Setup only accesses the network for software/model downloads; music is processed locally and is never uploaded.

For advanced/manual installation, run the supplied PowerShell script, optionally with -Cuda, -PythonExe or -Destination. Its default destination is a per-user manual-cpu/manual-gpu folder. Select/check that installation in Karaoke. The PowerShell 5.1 quoting fix is preserved.

## Arabic and English timed lyrics

A same-name .lrc file is loaded from beside each local track. **Choose .lrc file…** selects another local file. UTF-8 (with/without BOM) and UTF-16 BOM files are supported.

Use timestamps such as:

    [00:00.00]Welcome 123
    [00:02.50]الموسيقى مستمرة Hello 456

Repeated timestamps, metadata and millisecond [offset:...] tags are supported. The audio position determines the active line; it highlights and scrolls into view. Clicking a timed line seeks there while retaining pause/play state. Seeking or switching modes needs no lyric clock reset. Arabic uses the existing native Windows text shaping/bidirectional renderer, including mixed English and numbers. Missing/invalid lyrics show a message and leave playback/Karaoke available. Files are bounded to 2 MiB and 20,000 timed lines.

## Storage, limits and quality

Generated synchronized stereo float32 stems are stored separately in %LOCALAPPDATA%\\Winamp Craft\\karaoke-cache. A four-minute track takes about 162 MiB for both stems, plus temporary decode space during preparation. CPU inference is limited to four threads to leave capacity for the player.

Local tracks up to 20 minutes are supported through Windows Media Foundation. Radio, built-in demos, DRM and unsupported/corrupt media cannot be separated. Crossfade/gapless preloading pauses while playing stems and returns in Original. Separation is approximate: reverb/backing vocals may remain, and instruments resembling voices can lose detail.

Cache keys include complete source/model content and pipeline/adapter identity; both stems' lengths and content are checked. Cache fingerprints detect accidental changes and are not a security boundary. **Clear generated Karaoke files** removes generated data in the background and preserves the original music and installations. Select only trusted runtime/checkpoint files.

No Python distribution, model, checkpoint or test media is bundled with the player. The first-party worker/verifier/setup script are embedded. [Demucs and its MIT license](https://github.com/facebookresearch/demucs), the [official checkpoint manifest](https://github.com/facebookresearch/demucs/blob/main/demucs/remote/files.txt), and [PyTorch installation versions](https://pytorch.org/get-started/previous-versions/) describe upstream components. Checkpoint redistribution remains excluded; review upstream rights/notices before any future bundled distribution.

See KARAOKE_UX_VERIFICATION.md for processor UX checks and screenshots, and KARAOKE_VERIFICATION.md for earlier actual results and remaining acceptance. Environment defaults WINAMP_KARAOKE_PYTHON, WINAMP_KARAOKE_MODEL and WINAMP_KARAOKE_CACHE support isolated diagnostics without changing the person's settings.

# Karaoke vocal control (Windows)

Open a local track, click **KARAOKE** above the song display (or use the player menu), then **Prepare current track / Retry**. Original playback continues during preparation. Cancel leaves Original available. Once ready, move **Vocals** to lower the separated singer, or choose **Instrumental** to mute the vocal stem. **Original** returns to the original file at the current position, with the same playing/paused state. EQ, volume, balance and ReplayGain still apply.

The first run requires the optional local model/runtime below. The application never downloads a model or sends music over the network. Radio, built-in demos, DRM, corrupt/unsupported files, and tracks longer than 20 minutes are unsupported. Errors leave normal playback available. Changing tracks cancels preparation; completed results never switch playback automatically. Karaoke uses one frame clock for both stems. Crossfade/gapless preloading is suspended while using separated stems and returns in Original.

## Setup

Install **64-bit Python 3.11** from [python.org](https://www.python.org/downloads/windows/). Python 3.14 is not the supported runtime for this pinned integration.

From PowerShell in the folder containing the player and this guide:

    powershell -NoProfile -ExecutionPolicy Bypass -File .\karaoke-setup.ps1

For an NVIDIA GPU such as RTX 3070, use:

    powershell -NoProfile -ExecutionPolicy Bypass -File .\karaoke-setup.ps1 -Cuda

If the Python launcher cannot locate 3.11, pass its full path:

    powershell -NoProfile -ExecutionPolicy Bypass -File .\karaoke-setup.ps1 -PythonExe "C:\Path\To\Python311\python.exe"

The setup script creates a private virtual environment beside the executable, installs Demucs 4.0.1 with PyTorch/torchaudio 2.5.1 and NumPy 1.26.4, and downloads the official htdemucs checkpoint. It does not change system Python packages or music files. Setup needs internet access and disk space. Reopen Karaoke after setup and press Retry. For a development executable in target/release, run setup with -Destination pointing to that folder, or select the installed python.exe and model using **Model setup** in Karaoke. Choices persist in player settings. Environment defaults WINAMP_KARAOKE_PYTHON and WINAMP_KARAOKE_MODEL are also supported.

Download budget: the htdemucs checkpoint is approximately **80 MiB**; CPU runtime dependencies require hundreds of MB of downloads and more installed space; CUDA wheels require several GB. Exact dependency download sizes vary by Python/platform. These are estimates, not measured downloads in this builder. Setup checks the official checkpoint's published SHA256 prefix (8726e21a) and preserves a partial download on failure for inspection.

**Use CPU** forces the CPU path. Otherwise CUDA is selected when PyTorch reports support; a CUDA runtime error retries on CPU. The progress/ready message records the backend actually used, and the cache manifest records its device. Having a GPU in Device Manager alone does not mean CUDA inference was tested.

## Local cache and source protection

Generated float32 stems and manifests live in %LOCALAPPDATA%\Winamp Craft\karaoke-cache, separately from music folders. A four-minute song uses about 162 MiB for the two stems. Temporary decoding adds about 81 MiB while processing; model inference also needs RAM/VRAM. CPU threads are limited to four to leave room for playback/UI.

Reuse checks complete source and checkpoint content fingerprints, pipeline/adapter identity, both generated file lengths and content fingerprints. Changing the source file, model bytes or adapter invalidates previous results on the next preparation; source/model size or modification-time changes also invalidate ready controls during the session. Invalid/truncated output is rejected. Files with identical source content can share the same cache entry. The non-cryptographic cache fingerprints detect accidental changes and are not a security boundary.

**Clear generated karaoke files** cancels preparation, restores Original, detaches the generated cache, and removes it in the background after open handles close. It does not remove the installed model, runtime or any original music. Interrupted work can leave temporary files; Clear removes those too. Runtime/checkpoint paths must point to trusted files: Python checkpoints can execute code when loaded.

## Model and redistribution decision

No Python runtime, third-party model code, checkpoint or music is bundled in the player. The small first-party Python adapter is embedded in the executable. Setup is optional and explicit.

The official [Demucs repository](https://github.com/facebookresearch/demucs) identifies the project as MIT; its [license](https://github.com/facebookresearch/demucs/blob/main/LICENSE) requires retaining the copyright and permission notice in copies or substantial portions. The official [checkpoint manifest](https://github.com/facebookresearch/demucs/blob/main/demucs/remote/files.txt) maps htdemucs signature 955717e8 to [955717e8-8726e21a.th](https://dl.fbaipublicfiles.com/demucs/hybrid_transformer/955717e8-8726e21a.th). The repository does not give a separate checkpoint-specific license statement in that manifest. We therefore keep checkpoint redistribution out of this release; review weight permissions and include all required notices before a future bundled distribution.

[PyTorch](https://github.com/pytorch/pytorch/blob/main/LICENSE) and its runtime dependencies have their own license/notice requirements; a future bundled runtime must collect those as well. The setup script installs upstream packages directly for the user. [Official PyTorch version/install reference](https://pytorch.org/get-started/previous-versions/).

## Quality and verification

Source separation is approximate. Reverb, doubled/backing vocals may remain in Instrumental, while instruments resembling voices may lose detail. Original always reads the untouched source mix. See KARAOKE_VERIFICATION.md for measured results and explicit skips. Generated tones verify synchronized mixing and playback mechanics, not singer-removal quality. Arabic/English real-song listening and actual CPU/CUDA model inference must be verified with authorized recordings in an environment with the optional runtime installed.

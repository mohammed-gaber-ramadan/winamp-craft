# Karaoke verification — Windows, 2026-12-06

Branch: feature/karaoke-vocal-control, created from clean local main (d03bbc9237baf07a7c0e4a87ab3c0f0dd22f3afb). No unrelated uncommitted changes were present. No merge or publication is part of this delivery. Use git log -1 on the feature branch for its final commit.

## Hardware and actual backend

Observed: Intel Core i7-10870H @ 2.20 GHz, NVIDIA GeForce RTX 3070 Laptop GPU, 8192 MiB VRAM, driver 617.14 (nvidia-smi).
Native mixing/output and generated-fixture tests ran on CPU through Windows Media Foundation / waveOut.

**No actual separation inference backend ran.** Installed Python is 3.14.3 and has no torch, demucs or numpy. The Python 3.11 shim points to a missing installation. Direct package/network access fails with WinError 10013; the Craft Anything package command returns "MCP tool call requires approval, but approval policy is never". Installing the optional runtime/model and testing inference on either CPU or the visible RTX 3070 could not be completed in this builder.

The implemented adapter has a forced CPU path, automatic CUDA selection and runtime-error fallback to CPU. Those model paths are implemented but **not runtime-verified**. No claim of audible singer removal or RTX acceleration is made.

## Test material and quality

No authorized real songs were supplied in project attachments/inbox. We used first-party generated WAV and float32 fixtures: a 440 Hz stand-in voice plus a 220 Hz accompaniment, including filenames such as "Arabic English 123 - تجربة.wav", "تجربة English 456.wav", and "English العربية 789.wav". They test Unicode paths, frame synchronization, gain, playback and file handling; they contain no Arabic or English singing.

Original, 30% vocals and Instrumental are numerically checked against the known isolated fixture samples. Both channels match and seeking retains exact fixture frame count. Native Windows output exercises the same controls. **Listening to Arabic and English real songs, audible reduction, vocal bleed and lost instrumental detail are unverified**. Reverb/backing vocals and instrument attenuation remain possible limitations of source separation.

## Verification results

| Check | Result |
| --- | --- |
| Windows release build, build.cmd --release --offline | PASS; initial COM HRESULT compile error corrected |
| Existing regressions plus new Karaoke tests | PASS: 20 passed, 0 failed, 1 pre-existing network test ignored |
| Fixture mixing at full/reduced/zero vocals, seek synchronization | PASS |
| Native Karaoke pause, resume, seek, Stop, Original switching and position retention | PASS |
| Track changes and rejecting stale prepared stems | PASS |
| Background subprocess cancellation, partial-file cleanup and retry | PASS |
| Cache reuse without rerunning processor; source/model content invalidation; corrupt stem rejection | PASS |
| Source or model changes during processing | PASS: detected before committing cache output |
| Missing model/runtime, unsupported/corrupt source, failed processor | PASS; actionable errors |
| Missing playback stem falls back to Original with playback continuing | PASS |
| Original source files | Read-only; Clear test confirms source remains |
| Existing audio-smoke-test | PASS: playback, spectrum, pause/seek/resume/stop |
| Existing roadmap-smoke-test | PASS: native two-hour playback, seek, restore, output switching, missing-file errors |
| Existing feature-smoke-test and GUI launch | PASS; actual Shell_NotifyIcon registration explicitly SKIPPED by restricted account |
| Portable and Windows installer build / isolated install-upgrade-uninstall | PASS; Karaoke guide and optional setup script included |
| Python adapter and PowerShell setup syntax | PASS |
| Screenshot | PASS: target/karaoke-final.png captured and visually inspected; initial destination shots/karaoke.png was not writable |
| UI responsiveness under real model load | UNVERIFIED; processing/hash/decode run on a background thread, but model runtime is unavailable |
| Actual CPU and RTX 3070 separation inference | SKIPPED: dependencies/model unavailable and installation blocked |
| Real Arabic/English song listening and separation quality | SKIPPED: no authorized recordings or runnable model |
| rebuild_check | REQUESTED; timed_out after two minutes. Tool says the running build took the check but had not completed; no fresh passing result available at report time |

## Timing

Measured on this Windows hardware with a one-second generated fixture and a deliberately labeled **fixture processor**, not Demucs:
first background decode/subprocess/cache preparation **546.076 ms**; full validated cache reuse **2.4817 ms**.
These numbers measure orchestration only, not model performance. Actual first-time separation and cached startup for full Arabic/English songs remain unmeasured.

Native existing two-hour playback startup: 1.651209 s. Screenshot launch rendered successfully. User settings SHA256 remained 33BCF96CF4D30D2B0A7DDDC7C2E61550AAFCFAC82609CE2A85BE378F1BD80987 through the final verification.

## Remaining acceptance

Run karaoke-setup.ps1 with Python 3.11 on an internet-enabled Windows desktop, choose CPU then CUDA, and prepare at least one authorized Arabic and English song. Record ready-message backend/device and first/cache times. Listen at Original, reduced vocals and Instrumental, including reverb/backing vocals and instrumental detail, and check UI responsiveness during actual inference. Re-run the Windows commands above. This is required before treating separation quality and CPU/RTX inference as accepted.

KARAOKE.md documents installation, estimated download sizes, source protection, cache behavior and the decision to bundle no model/runtime. Karaoke currently supports local tracks up to 20 minutes. There are no synced lyrics.
Final release executable (also copied to app/Winamp Craft.exe) SHA256: 26C4A020E3E648106B988688B76A524B85C443D3170DE92973A168AFC1129D2A. Final GUI launch exit 0; final portable/installer payload checks passed. Saved settings hash matched the value above.

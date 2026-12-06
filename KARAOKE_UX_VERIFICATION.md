# Karaoke processor UX verification — 6 December 2026

Branch: `feature/karaoke-vocal-control`. Review only; no merge, push or release.

## Result

Processing device is at the top beside Prepare/Reprocess. CPU and NVIDIA GPU are explicit selected choices, with the GPU name and readiness shown beneath. A separate line identifies the saved result. Choosing a processor changes future preparation only; running jobs retain their captured configuration. Verification no longer overwrites a saved GPU preference when the runtime needs CPU fallback.

One prominent status uses the actual job backend or validated cache manifest, with elapsed preparation time for new results. CUDA failure/unavailability shows the CPU retry message and keeps its technical reason under Details. The playback modes stay together; the percentage slider appears only in Reduced Vocals. Lyrics remain directly reachable. Setup, paths and raw diagnostics are below playback, with download budgets visible before setup starts.

The working CPU and GPU environments and checkpoint were reused without installation or dependency changes. The audio algorithm is unchanged. The stable adapter identity retains existing compatible caches, including older manifests without timing; future inference/format changes must bump PIPELINE. Source/model/stem validation is retained.

## Observed native acceptance

The fixture is the existing locally generated eight-second stereo English test WAV with three original timed lyric lines. It is a signal test, not a human singing quality assessment. Timings include local preparation overhead and are observations, not a controlled CPU/GPU benchmark.

| Scenario | Observed result |
| --- | --- |
| Real CPU preparation | PASS: CPU, 16.8 s; running status Separating vocals on CPU; ready status Processed on CPU |
| Real CUDA preparation | PASS: installed PyTorch 2.5.1+cu121, NVIDIA GeForce RTX 3070 Laptop GPU; successful CUDA tensor allocation and actual Demucs inference, 8.8 s |
| GPU request with CPU-only runtime | PASS: actual CUDA-unavailable fallback; prominent retry status, technical reason in Details, CPU result in 15.2 s |
| Fresh process with GPU selected and CPU cache | PASS: cache-only command, 0.139 s lookup; Using saved result from CPU; no separation invoked |
| Switch device after preparing, while Instrumental plays | PASS on CPU, CUDA, fallback and cache runs: ready stems/status retained, no new job, playback position continues advancing |
| Pause, seek, resume, all modes, volume and EQ | PASS, including near-end seeks and exact eight-second synchronized stems |
| Existing mixed Arabic/English CPU cache | PASS: reused with GPU selected, Instrumental and mixed timed lyrics; no cache regeneration |
| Normal and doubled pixels-per-point screenshots | PASS: inspected text, selected processor/mode, wrapped GPU completion status, Arabic shaping and mixed-language lyric highlight |
| Saved personal settings | SHA256 unchanged: 33BCF96CF4D30D2B0A7DDDC7C2E61550AAFCFAC82609CE2A85BE378F1BD80987 |

Native evidence: [CPU](docs/karaoke-ux/cpu.json), [CUDA](docs/karaoke-ux/gpu.json), [fallback](docs/karaoke-ux/fallback.json), [cross-device cached replay](docs/karaoke-ux/cross-device-cache.json).

## Screenshots

These are native app captures using isolated screenshot/preview inputs; they never load or save the person's settings. CPU/GPU captures run actual preparation. Cached captures use validated real results. The GPU capture's duration can wrap onto a second line at normal DPI without clipping.

- [CPU selected and completed](docs/karaoke-ux/cpu.png)
- [NVIDIA GPU selected and actual CUDA completed](docs/karaoke-ux/gpu.png)
- [GPU selected, saved CPU result, Reprocess on NVIDIA GPU](docs/karaoke-ux/cross-device-cache.png)
- [Doubled DPI, Arabic/mixed lyrics, saved CPU result](docs/karaoke-ux/arabic-high-dpi.png)

## Build and regressions

- `build.cmd --release --offline`: PASS.
- `check.cmd --offline -- --test-threads=1`: PASS, 28 passed, zero failed; one pre-existing network test ignored under this restricted Windows account.
- New regressions cover worker/backend reporting independent of current preference, simulated CUDA out-of-memory display transition, actual result timing, cross-device cache wording and old-manifest compatibility. Existing setup regression additionally checks that verification preserves a GPU preference during CPU fallback.
- The out-of-memory event in the unit test is **simulated protocol input**, not an observed RTX failure. Real CUDA success and actual CUDA-unavailable fallback were observed separately above.
- Debug build and `rebuild_check`: PASS; checker reports Build succeeded and The program starts and draws (688 × 870). A previously running debug preview locked Cargo's executable; its image was renamed in the same output directory so the preview can continue while a new executable is built.

## Remaining limits

No new functional issue was observed in these scenarios. A real CUDA device failure during inference was not deliberately induced; that transition is simulated in the regression. Fresh network installation and real tray registration remain outside this UX change and retain their earlier environment limitations. These generated signals and screenshots do not replace the owner's confirmed listening assessment on music.

The pre-existing uncommitted edits in KARAOKE_VERIFICATION.md were preserved and excluded from this change's commit.

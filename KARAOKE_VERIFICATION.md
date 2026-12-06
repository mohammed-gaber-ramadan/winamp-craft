# Karaoke enhancement verification — Windows, 2026-12-06

Branch: **feature/karaoke-vocal-control**, starting at 7d9881ac594c683577f1f24b2f258baa40a30c33. The only pre-existing worktree change was the two-line PowerShell 5.1 quoting fix in karaoke-setup.ps1; both corrected command forms are preserved. No merge, push, tag, package publication or release was performed. Earlier delivery commits are recorded in this branch's Git history; this English verification follow-up updates the acceptance record. On 2026-12-06 the branch was merged locally into **main** at the user's request; nothing was pushed, tagged or published.

## English saved-library verification — 2026-12-06

The current saved library now contains **58 tracks**, including the user's selected **Pharrell Williams - Happy.mp3**. This follow-up supersedes the earlier English-recording availability limitation. No production behavior change was needed: the existing Karaoke pipeline passed on this full English vocal recording.

| Check | Result |
| --- | --- |
| Full recording | MP3; original decoder duration 240.744 s, separated duration 240.733 s (11.9 ms difference) |
| Fresh local Demucs preparation | PASS; CPU, 187.86 s; isolated cache under target/library-acceptance/english-happy-cache |
| Separate-process automatic cache lookup | PASS; --cache-only, 0.316 s; manifest SHA256 and modification time unchanged |
| Original / Reduced Vocals / Instrumental | PASS; paused and playing transitions, seek, volume and EQ preserved |
| Seek one second before the end and switch all modes | PASS; position preserved within 30 ms |
| Native app screenshot | PASS; saved title renders, Instrumental selected, existing CPU cache reused |
| Original recording and both settings files | PASS; SHA256 unchanged before/after |
| Release rebuild | PASS; build.cmd --release --offline |
| Regression suite | PASS; 26 passed, 0 failed, 1 existing network test ignored |
| rebuild_check | Initial call returned PASS for build and app-screenshot (688 × 870); final call after the report edit was accepted but timed out after one minute. Tool directs no retry; final automatic check is pending. |

Machine-readable evidence: [fresh preparation](target/library-acceptance/happy-first.json), [restarted cache playback](target/library-acceptance/happy-restarted.json), and [native Instrumental screenshot](target/library-acceptance/happy-instrumental.png). These private/local artifacts and generated stems stay under ignored target/ and are excluded from releases.

Original MP3 SHA256: **76B53D838F8FC291606EB429827FAE09CAA85E9B873C2F7CB90CA29F89474728**. Per-user settings SHA256: **470B165949B3CB59DAA03ED0A648FCB7006611BD4549616B8B77F5C346B766FF**; app/settings.json: **33BCF96CF4D30D2B0A7DDDC7C2E61550AAFCFAC82609CE2A85BE378F1BD80987**. Release and root executable SHA256 both remain **47458C257126CB9C03661FF1E2E34C6A46BDBEBFC5B67797A32E357EF9F2A43D**.

This verifies real English-recording processing, alignment, playback controls and cache reuse. Human listening quality, GPU performance and real-song lyric synchronization remain unverified: Happy has no same-name local LRC, and the app correctly shows “Lyrics missing. Choose a local .lrc file.” No lyrics were invented or downloaded. The earlier sections below are historical results; their English-availability and rebuild_check timeout notes are superseded by this follow-up.

## Saved-library follow-up — 2026-12-06

The user explicitly authorized tracks already saved in Winamp Craft's library. The current per-user settings contain **57 available tracks, all MP3**. Three full saved recordings were checked directly, without adding music or changing the collection:

| Saved track | Duration | Fresh preparation | Restarted cache lookup |
| --- | --- | --- | --- |
| Cairokee — تاتا تاتا | 168.07 s | 92.91 s, CPU fallback from automatic GPU request; background cancel/retry passed | 0.256 s |
| Amr Diab — ١٢ بالليل | 152.52 s | 86.06 s, CPU | 0.244 s |
| Amr Diab — بابا | 198.32 s | Reused the person's existing prepared cache; no separation requested | 0.295 s |

The first two preparations used the existing verified CPU runtime/model and an isolated cache under ignored target/library-acceptance/cache. Separate subsequent processes used **--cache-only**, which fails rather than preparing on a miss. Cache manifest hashes and modification times stayed unchanged. The third recording exercised the original per-user cache directly and passed both before and after the diagnostic update.

Extended src/karaoke_check.rs to compare the original and separated durations and verify all three modes at a seek position one second before the end of a full recording. All three saved recordings passed these checks, plus position, pause/resume, volume and EQ preservation. MP3 original/stem duration differences were about 11–12 ms, within the 100 ms acceptance tolerance; near-end position preservation is checked within 30 ms. Original source bytes were identical before/after every successful run.

The saved mixed-language filename, Amr Diab Mix 2025 _ كوكتيل اغاني عمرو دياب.mp3, is 27 minutes 56 seconds long. Actual preparation correctly rejected it with "Karaoke currently supports local tracks up to 20 minutes. Original playback is available." It was not counted as a successful separation.

No same-name local .lrc was present for these three songs. Native playback and Karaoke stayed available with the explicit missing-lyrics message. Native app screenshots were inspected: [saved Cairokee track with Instrumental selected](target/library-acceptance/cairokee-instrumental.png) and [existing saved بابا cache with Karaoke closed](target/library-acceptance/baba-cached-panel-closed.png). Arabic titles render correctly; the closed panel retains the Instrumental indicator.

Final fresh release build passed, and the freshly compiled regression suite passed **26 tests, 0 failed, 1 existing network test ignored**. The root Winamp Craft.exe was refreshed; SHA256 is **47458C257126CB9C03661FF1E2E34C6A46BDBEBFC5B67797A32E357EF9F2A43D**. Both settings files stayed unchanged: per-user SHA256 **9C9E086D53EB8F702AF89DC25FC86A28B5D1CEDE5688CF5F06A59681A15BCF1E** and app/settings.json SHA256 **33BCF96CF4D30D2B0A7DDDC7C2E61550AAFCFAC82609CE2A85BE378F1BD80987**.

Machine-readable first-run, restarted-cache and limit reports are under ignored target/library-acceptance. Private recordings, generated stems and screenshots remain outside Git and release payloads. This follow-up verifies processing and playback of real saved Arabic recordings; it does **not** establish subjective separation quality, English vocal quality, real-song lyric synchronization, or GPU performance. The saved library offers no second format; earlier generated WAV/MP3 format checks below remain separately identified. No download or speech-generation attempt was repeated.

The sections below describe the earlier implementation acceptance. Their generated-fixture results remain valid; the earlier missing authorization for Arabic recordings is superseded by this follow-up.

## Delivered behavior

Automatic background cache discovery on current-track changes and Karaoke opening; distinct Prepare track and forced Reprocess actions; Original, Reduced Vocals and Instrumental with percentage slider; persistent visible mode above the title; background progress/cancel/retry and completion notice; reusable verified CPU installation discovery; explicit per-user CPU/optional NVIDIA setup with transactional activation; same-name/manual local LRC loading, native Arabic/English shaping, highlighting, scroll and click-to-seek.

The embedded Demucs separation worker remains byte-identical to the previous commit. Its FNV adapter identity is **9a68cb6cd9af5489**, matching the existing cache on this PC. Progress/display changes therefore do not unnecessarily invalidate previously prepared compatible tracks.

## Hardware and runtime actually observed

- Intel Core i7-10870H CPU @ 2.20 GHz (current Windows hardware registry).
- NVIDIA GeForce RTX 3070 Laptop GPU, 8192 MiB, driver 617.14 (nvidia-smi).
- Existing app/target/debug/karaoke-runtime: Python 3.11.18, torch 2.5.1+cpu, Demucs 4.0.1; CUDA unavailable in this CPU runtime.
- Existing app/target/debug/karaoke-models/955717e8.th: 84,141,911 bytes.
- Verified checkpoint SHA256: 8726E21A993978C7BA086D3872E7608D7D5BFCA646CA4ACA459FFDA844FAA8B4.

The release executable reused this debug CPU runtime, loaded/validated the full model and performed **actual Demucs CPU inference**. This supersedes the previous report's unavailable-runtime result.

## Test material and measured timing

Two first-party, locally generated eight-second stereo test tracks were created under ignored app/target/karaoke-media:

| Track | Format | Actual processing | Preparation | Final process-restart cache lookup |
| --- | --- | --- | --- | --- |
| English test.wav | PCM WAV, 44.1 kHz stereo | CPU; automatic-GPU request exercised CPU fallback | 16.94 s | 0.213 s |
| Arabic English 123 - تجربة.mp3 | MP3, 192 kbps | CPU | 16.50 s | 0.193 s |

These signals contain a modulated harmonic stand-in voice and accompaniment. **They are not Arabic/English speech or singing.** Their same-name LRC files contain original English, Arabic, mixed-language and numbered text at known timestamps. They verify paths, formats, real model invocation, synchronized stem playback and lyric mechanics; they do not establish vocal separation quality on language recordings.

An earlier independent CPU cancellation/retry run completed successfully; the native GUI acceptance also canceled during actual inference, retried and completed. There is no GPU timing to compare.

Timing JSON files are in target/karaoke-media (english-final-first.json, mixed-final-first.json, english-final-restarted.json, mixed-final-restarted.json). Cache manifest modification times were unchanged across the final cache-only process restarts. Each restart command refuses to prepare on a miss, so these passes cannot silently rerun separation.

## Actual checks

| Check | Result |
| --- | --- |
| Windows release build: build.cmd --release --offline | PASS; final executable refreshed locally |
| Regression suite: check.cmd --offline -- --test-threads=1 | PASS: 26 passed, 0 failed, 1 pre-existing network test ignored |
| Actual CPU model inference on WAV and mixed-name MP3 | PASS; outputs have exact synchronized frame counts |
| Separate process restart, automatic lookup, Instrumental from cache | PASS on both formats; also observed in native GUI with Karaoke closed |
| Existing cache compatibility | Original worker bytes/adapter key preserved; current pre-existing cache prefix matches |
| Source/model content invalidation, same-size source edits, damaged stems | PASS in regression fixtures; content keys change and damaged data is rejected |
| Source/model changes during processing or before UI consumes completion | PASS; invalid results cannot attach |
| All modes, 30% and zero-vocal numerical mix, seek | PASS on known-stem fixtures; actual-model native checks also passed |
| Position, pause/resume, volume, EQ during mode switches | PASS on both actual-model tracks and native regression |
| GUI: close Karaoke during actual preparation, reopen for status, cancel, retry | PASS; original playback advanced while the panel was closed |
| GUI completion preserves Original, paused state and position | PASS |
| End-of-last-track preparation | Fixed: preparation is tied to current track identity rather than the playing/loaded flag |
| English/Arabic/mixed LRC highlighting, seek and paused clock | PASS on both native test tracks; Arabic rendering visually inspected |
| LRC repeat tags, offsets, invalid timestamps | PASS in parser regression; missing/invalid lyrics remain independent of playback |
| CPU runtime reuse and full model verification | PASS from the release build |
| Missing runtime validation, cancellation and retry with existing CPU | PASS in setup regression |
| Older automatic-GPU preference with CPU-only runtime | PASS; verification reports CPU fallback and keeps CPU usable |
| Clear cache preserves originals and rejects custom locations containing source/unrelated files | PASS |
| PowerShell 5.1 parser and existing fixed quoting | PASS; actual setup reached dependency installation |
| Python worker/verifier syntax | PASS |
| Existing audio smoke check | PASS |
| Existing two-hour playback/seek/restore/output smoke check | PASS; startup 869 ms |
| Existing feature/native window lifecycle smoke check | PASS; actual Shell_NotifyIcon registration remains explicitly skipped by the restricted account |
| Native app launch and screenshots | PASS; final screenshot launches exited 0 |
| rebuild_check, requested with two-minute wait | **TIMED OUT**, not a passing result; tool says the running build accepted the check and automatic checking follows turn completion |

The native GUI acceptance report is target/release/karaoke-ui-check.txt. GUI acceptance is isolated through explicit screenshot/test flags and never saves the person's collection or preferences. CLI --karaoke-check similarly uses isolated state.

## Setup tests and exact blockers

**First-run attempt:** the setup script found no launcher-provided Python 3.11 and reached “Downloading private Python (about 20 MiB).” The HTTPS request to the official Python NuGet package failed with HttpRequestException / “An error occurred while sending the request.” See target/first-run-setup-test.log. A successful clean-machine download/install is therefore **not verified**.

**Optional GPU attempt:** a separate target/gpu-setup-test runtime was created, preserving the working CPU environment. Fetching torch==2.5.1 from https://download.pytorch.org/whl/cu121 failed on each retry with **WinError 10013: An attempt was made to access a socket in a way forbidden by its access permissions**. Pip then reported no matching distribution because no index connection succeeded. See target/gpu-setup-test.log. This is a network restriction, not proof that RTX 3070 is incompatible. No CUDA inference or CPU/GPU benchmark comparison is claimed.

**Recovery:** subsequent existing-CPU validation and actual processing passed. Missing/canceled validation and retry are covered by the real-runtime setup regression. New installation directories and backend activation are separate, so optional GPU failures cannot overwrite CPU files. Successful network installation and cross-update activation of a newly downloaded per-user environment remain clean-machine acceptance items.

**Earlier language-recording limitation (Arabic authorization superseded above):** no authorized real Arabic/English vocal recordings were selected for the initial generated-fixture run. A local Windows speech-generation attempt was denied (Arabic HRESULT 0x80045040; English E_ACCESSDENIED); the connected command tool's automatic approval review also rejected speech generation because the session policy is “never.” We used owned generated signals instead and make no real-language listening claim.

## Screenshots and preserved state

- [Karaoke controls and English lyrics](target/karaoke-controls.png)
- [Arabic/mixed lyrics and highlighted Instrumental](target/karaoke-arabic-lyrics.png)
- [Restarted cached Instrumental with the panel closed](target/karaoke-cached-instrumental.png)
- [First-use setup action and size estimate](target/karaoke-first-use.png)

The original settings.json SHA256 stayed **33BCF96CF4D30D2B0A7DDDC7C2E61550AAFCFAC82609CE2A85BE378F1BD80987**. Diagnostic source bytes were checked before/after processing and remained unchanged. Test media, LRC fixtures, caches, logs and screenshots are under ignored target/; no audio or LRC is tracked by Git. Existing packaging uses an explicit payload allowlist that excludes these directories and media. No new release package was published.

Earlier implementation-build app/Winamp Craft.exe SHA256 (superseded by the follow-up build above): **A0B15C1315BCA9DF0A01853D96508FBE80EFE7F9A241AAAD72D8D9231F6501E5**.

## Remaining acceptance

Perform a human listening assessment of the verified saved Arabic recordings and English Happy recording for audible reduction, vocal bleed and lost instrumental detail; verify real-song timed lyrics when available. Complete CPU/GPU downloads on a network-enabled Windows account, verify cancel/retry during a large transfer, validate a newly installed per-user runtime across debug/release and an app update, and benchmark CPU versus CUDA on the same track/model. Current rebuild_check build and screenshot results pass as recorded above; confirm real tray registration. Current local separation remains limited to supported non-DRM files up to 20 minutes; backing vocals/reverb may remain.

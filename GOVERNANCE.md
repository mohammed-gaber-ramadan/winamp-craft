# Winamp Craft development governance

This is the required workflow for every change to Winamp Craft: features, fixes, refactors, packaging and documentation. It applies to people and to AI coding agents (Claude Code, Codex, Craft Anything builders and others). [AGENTS.md](AGENTS.md) and [CLAUDE.md](CLAUDE.md) point agents here automatically.

A task is only **complete** when every gate in this document has passed, or the owner has accepted a stated exception in writing.

---

## Gate 0: Read before you start

1. Read this file, the [README](README.md) and the newest record in `docs/` for the area you are changing.
2. Write down in one or two sentences what the owner should be able to do when the task is finished. These are the **acceptance criteria**.
3. List the existing features and business workflows the change touches, with how they behave today. Examples:
   - **Open** replaces the queue and starts playback. **ADD** appends. Canceling the file picker leaves the queue unchanged.
   - Settings are written through a temporary file and rename. Unknown fields are kept. An unreadable settings file is preserved, and automatic saving is turned off.
   - **Close** hides to the tray only when Windows accepted the tray icon. Otherwise it exits safely.
   - Tag edits need **Preview** and then **Save to file**.
   - Arabic fields open the native Windows text editor. **Apply** returns the draft. **Cancel** leaves it unchanged.

   These are the **protected workflows**. They must behave the same after the change.

## Gate 1: Create a feature branch before any edit

Run these from `app/`:

```
git status --short --branch          # see where you are and what is uncommitted
git switch main && git pull          # or the base the owner named, e.g. a release branch
git switch -c feature/<short-task-name>
git branch --show-current            # confirm before the first edit
```

- Name branches by kind: `feature/…` for new behavior, `fix/…` for bugs, `docs/…` for documentation only, `release/…` for release preparation.
- Never edit directly on `main` or a `release/…` branch.
- If uncommitted work is already present, don't discard it. Ask the owner, or continue on the branch it belongs to.
- When resuming a task, switch to its existing branch instead of creating a new one.
- Merging into `main`, pushing, tagging and publishing need the owner's explicit approval each time.

## Gate 2: Choose the AI model and reasoning level

Match the model to the task's complexity, and record your choice and the reason in the final report. Reassess if the task turns out larger than expected.

| Task size | Examples | Model tier (examples) | Reasoning / effort |
|---|---|---|---|
| **Small** and well-defined | Typo, label or translation fix, a single setting default, a doc update | Fast, lightweight model (e.g. Claude Haiku, a "mini" model) | Low |
| **Medium**, familiar patterns | New dialog or menu item that follows an existing screen, a new hotkey, a simple playlist or library option | General coding model (e.g. Claude Sonnet, a standard Codex model) | Medium |
| **Large** or risky | Changes across several workflows, audio pipeline, threading or concurrency, settings migration, packaging or installer, Windows integration, hard-to-reproduce bugs, Arabic right-to-left layout or text shaping | Strongest available model (e.g. Claude Opus, the top Codex model) | High / extended thinking |

If a lighter model fails the same step twice, move up one tier. Don't move down mid-task on risky work.

## Gate 3: Build with the same look and feel

New features must look and behave like part of the existing player:

- **Start from the closest existing screen or command** and reuse its controls, palette, spacing, fonts, wording, keyboard behavior and feedback. Don't introduce a new visual style.
- **The classic player face is the baseline.** Keep its pixel layout, English legends and transport behavior unless the owner asks for a change.
- **Themes.** Use the theme palette, not hard-coded colors. Check the change in Classic and at least one other built-in palette.
- **Languages.** Every new user-facing string must be added in **English and Arabic**. Arabic dialogs must lay out right to left with correctly joined text.
- **Keyboard and accessibility.** New controls need labels, Tab focus and arrow-key behavior that matches the existing sliders and lists.
- **Diagnostics.** Keep the existing `--screenshot` and `--show-…` options working. Add a `--show-…` option for a new view so it can be captured without clicking.

## Gate 4: Don't break existing features or business workflows

- Keep every protected workflow from Gate 0 working unchanged.
- Preserve user data. Existing playlists, saved queues, settings files, library data, themes and karaoke components must still load. Any change to a file format needs a migration and a backup, following the existing `settings.before-roadmap.json` and backups-folder pattern.
- Use disposable copies or private settings for any test that writes data. Never test against the owner's real settings or library.
- Don't remove or rename a menu item, hotkey, command-line option or setting without the owner's approval. Document any approved removal in the release notes.
- Keep `Cargo.lock` dependencies pinned. Adding a dependency needs a reason in the final report and an update to `THIRD_PARTY_NOTICES.txt`.

## Gate 5: Update the user guide in every supported language

Supported interface languages: **English** and **Arabic**. Add any new language to this list when the app gains it.

For every user-facing change, on the same branch:

1. Update the [README](README.md) and any feature guide the user follows, such as [KARAOKE.md](KARAOKE.md).
2. For each language, describe:
   - where to find the feature (menu path or button)
   - the steps to use it
   - the expected result, and what Cancel or an error looks like
3. Use the exact labels the app shows in that language. Copy the Arabic labels from the app's translations (`src/i18n.rs`), not from a fresh translation.
4. Check both sets of instructions against the running feature.
5. Add the change to [RELEASE_NOTES.md](RELEASE_NOTES.md).

## Gate 6: Test the feature, then the system, and fix every bug

Run this order before marking anything complete:

1. **Feature test.** Use the feature through its normal entry point. Check the acceptance criteria, the Cancel and error paths, both languages and the affected themes. Capture a screenshot with `--screenshot` (plus `--language ar` and the relevant `--show-…` option) and look at it.
2. **Regression test.** Add an automated test when the existing suite wouldn't catch a break in this feature or a bug you fixed.
3. **System test**, from `app/`:
   - `check.cmd --release`: the full automated suite
   - `build.cmd --release`: the release build
   - `--audio-smoke-test`, `--roadmap-smoke-test`, `--feature-smoke-test` and `--windows-integration-check` (the same native checks as the Windows CI workflow)
   - `packaging/package.ps1` and `packaging/check.ps1` when packaging, settings or install paths changed
   - In Craft Anything, `rebuild_check` against the project
   - Launch the rebuilt player and walk through every protected workflow from Gate 0
4. **Fix and repeat.** For each bug found, fix it, repeat the failing scenario, then rerun the affected checks and the full suite on the corrected build.
5. **Push the branch** (with owner approval) and confirm the GitHub Actions Windows workflow is green.

A check that needs hardware or a desktop session you don't have (real audio output, tray clicks, Narrator, multi-monitor DPI, a clean machine) is marked **pending**, not passed. The task stays incomplete until it runs, or the owner accepts the gap.

## Gate 7: Definition of done

Mark the task complete only when every box is ticked:

- [ ] Work is on its own feature branch, not `main`.
- [ ] The model and reasoning level are recorded with a reason.
- [ ] The acceptance criteria are met.
- [ ] Look and feel match the existing player in Classic, another theme, English and Arabic.
- [ ] Every protected workflow behaves as before, and user data loads unchanged.
- [ ] The guide and release notes are updated in English and Arabic.
- [ ] Feature tests, the full suite, the release build and the native checks pass.
- [ ] `rebuild_check` results were reviewed.
- [ ] Every bug found is fixed and retested, or listed as open with the owner's agreement.
- [ ] The final report has been shared.

## Gate 8: Share the final result report

Give the owner a short report in plain language using this template, and save a copy as `docs/<branch-name>-report.md`:

```
# <Feature name> — result report

Status:          Complete | Not complete (blocked by …)
Branch:          feature/<name>  (base: main @ <commit>)
Model used:      <model> at <reasoning level>, because <reason>

What changed
- <one line per user-visible change>

Guide updates
- English: <sections>
- Arabic:  <sections>

Tests
- Feature tests:     pass / fail (details)
- Regression tests:  <tests added>
- Full suite:        check.cmd --release → pass / fail
- Release build:     build.cmd --release → pass / fail
- Native checks:     audio / roadmap / feature / windows-integration → results
- Craft Anything:    rebuild_check → summary
- CI:                GitHub Actions → green / red / not pushed

Protected workflows checked
- <workflow> → unchanged / issue

Bugs found and fixed
- <bug> → <fix> → retested

Open items
- <skipped or pending checks, with what is needed to run them>

Next step for the owner
- <e.g. approve merge to main>
```

---

## Changing this document

Changes to this governance file follow the same workflow: use a `docs/…` branch, get the owner's approval and record the change in the final report.

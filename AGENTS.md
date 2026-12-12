# Winamp Craft: instructions for AI coding agents

Before any development work in this repository, read and follow **[GOVERNANCE.md](GOVERNANCE.md)**. It is the required workflow for every change.

Summary of the gates (GOVERNANCE.md has the details):

1. **Read first.** Write the acceptance criteria and list the existing workflows the change touches.
2. **Branch first.** Run `git status --short --branch`, create `feature/<name>` (or `fix/…`, `docs/…`) from the agreed base, and confirm with `git branch --show-current` before the first edit. Never work on `main`. Merging, pushing, tagging and publishing need the owner's approval.
3. **Choose the model.** Use a lightweight model at low reasoning for small edits, a general coding model at medium for familiar features, and the strongest model at high for risky or multi-workflow work. Record the choice and the reason.
4. **Same look and feel.** Reuse the closest existing screen's controls, palette, spacing, wording and keyboard behavior. Check Classic plus one other theme, English, and Arabic right to left.
5. **Don't break anything.** Keep existing features, business workflows and user data (playlists, settings, library) working. Test with disposable copies.
6. **Update the guide** (README, feature guides, release notes) in every supported language, currently English and Arabic, using the app's own labels.
7. **Test, then fix.** Run the feature test, then `check.cmd --release`, `build.cmd --release`, the native smoke checks and `rebuild_check`. Fix every bug and retest before marking the task complete. Checks that need unavailable hardware are *pending*, not passed.
8. **Report.** Share the final result report using the template in GOVERNANCE.md, and save it in `docs/`.

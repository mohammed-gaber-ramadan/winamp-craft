# Winamp Craft v0.4.2 candidate

Unpublished reliability patch based on published v0.4.1 (b4d2c82). The Classic player face, transport, equalizer, playlist, mini player and shortcut assignments are retained.

- Audio now keeps its worker alive when no output opens at startup and retries failed output recovery. Missing named outputs visibly fall back to Windows default. A complete outage preserves the track and queue for resuming after recovery.
- Arabic and mixed-script text in library search, track search and tag drafts uses a native Windows editing dialog with joined text. Apply returns the draft; Cancel leaves it unchanged. Tag files still change only after Preview and Save.
- Track search no longer repeatedly steals keyboard focus from the following control.
- Added repeatable native text and candidate capture diagnostics.

This candidate is NOT release-approved. Clean-profile setup/upgrade/uninstall, real Explorer batches, physical media keys, removable outputs, actual Windows DPI/monitor changes, mixed-language physical editing and Narrator require acceptance evidence. The restricted-session taskbar/media failures remain open. See docs/v0.4.2-candidate.md for the full matrix and package evidence.

Radio network acceptance and fresh real CPU/GPU Karaoke setup are P1 deferrals. Existing optional setup choices are retained from v0.4.1 without new verification claims. v0.5.0 library integration waits for the patch gate and release decision.

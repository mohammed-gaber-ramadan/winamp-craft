# README download button result report

**Acceptance criteria.** The repository README shows a prominently labeled Windows download button directly below the title. The destination resolves to the latest GitHub release and gives readers a choice of installer or portable ZIP.

**Branch.** `docs/readme-download-button`, based on `main` at `74f4846`.

**Model.** Codex GPT-6 with inherited reasoning for a small documentation edit and release-link verification.

**Changes.** Added the Download for Windows badge and short English and Arabic directions. The affected workflow is finding the Windows downloads from the repository README. The app, packaging scripts and published release assets are outside this change.

**Verification.** GitHub's Markdown renderer produced the labeled link. The badge endpoint served SVG and the version-independent URL redirected to the published v0.5.1 page. GitHub listed both Windows packages on that release. The pull request records the Windows CI results. The v0.5.1 release report records native playback and packaging verification for the same application source.

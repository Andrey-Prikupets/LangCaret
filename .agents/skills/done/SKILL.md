---
name: done
description: >-
  Release and specification workflow triggered by /done (optionally with an
  explicit tag, e.g. /done v0.2.0). Updates docs/functional-spec.md with changes
  since the last commit, commits and pushes, creates and pushes the next
  release tag, monitors GitHub Actions via scripts\release_watch.cmd, fixes
  any build errors, and downloads LangCaret.exe to dist\LangCaret.exe.
---

# `/done` Release & Spec Skill

When the user invokes `/done` (optionally with an explicit tag, e.g. `/done v0.2.0`):

1. **Update Functional Spec (`docs/functional-spec.md`)**
   - Inspect all changes since the last commit (`git status`, `git diff`, `git diff --cached`).
   - Update `docs/functional-spec.md` (and `README.md` if user-facing behavior or build details changed) so it accurately reflects all changes since the last commit.

2. **Commit & Push**
   - Stage all changes with `git add .`.
   - Write a concise commit message to `.commit_msg`, run `git commit -F .commit_msg`, and immediately remove `.commit_msg`.
   - Push the current branch with `git push` (as a separate command).

3. **Tag, Push & Monitor Release Build**
   - If no explicit tag was specified, run `cmd /c scripts\release.cmd` (parameterless, outside the sandbox). It automatically reads the latest `v*` tag, increments the patch version, creates and pushes the tag, watches `.github/workflows/release.yml`, and downloads `LangCaret.exe` to `dist\LangCaret.exe`.
   - If the user specified an explicit tag (e.g. `v0.2.0`), create it (`git tag <tag>`), push it (`git push origin <tag>`), and run `cmd /c scripts\release_watch.cmd <tag>` (outside the sandbox).
   - **If the build fails:**
     - Read the failure log printed by `release_watch.cmd` (or `gh run view <run_id> --log-failed`).
     - Fix the build errors in the codebase (and update `docs/functional-spec.md` if behavior changed).
     - Commit (`git add .`, `git commit -F .commit_msg`, remove `.commit_msg`) and `git push`.
     - Run `cmd /c scripts\release.cmd` again to increment the tag, push, watch, and download `dist\LangCaret.exe`.
     - Repeat until the release build succeeds and `dist\LangCaret.exe` is downloaded.

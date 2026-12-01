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

3. **Create & Push Release Tag**
   - If the user specified a tag (e.g. `v0.2.0`), use that tag.
   - Otherwise, list existing `v*` tags (`git tag -l "v*" --sort=-v:refname`), take the latest `vX.Y.Z` tag, and increment the patch component `Z` by 1 (e.g. `v0.1.3` -> `v0.1.4`; if no `v*` tag exists, start at `v0.1.0`).
   - Create the tag (`git tag <tag>`) and push it (`git push origin <tag>`).

4. **Monitor GitHub Actions & Download Built Binary**
   - Run `scripts\release_watch.cmd <tag>` (outside the sandbox so `gh` can access GitHub) to wait for `.github/workflows/release.yml` to finish and download `LangCaret.exe` to `dist\LangCaret.exe`.
   - **If the build fails:**
     - Read the failure log printed by `release_watch.cmd` (or `gh run view <run_id> --log-failed`).
     - Fix the build errors in the codebase (and update `docs/functional-spec.md` if behavior changed).
     - Commit (`git add .`, `git commit -F .commit_msg`, remove `.commit_msg`) and `git push`.
     - Increment to the next patch tag (e.g. `v0.1.4` -> `v0.1.5`), push the new tag (`git push origin <new_tag>`), and re-run `scripts\release_watch.cmd <new_tag>`.
     - Repeat until the release build succeeds and `dist\LangCaret.exe` is downloaded.

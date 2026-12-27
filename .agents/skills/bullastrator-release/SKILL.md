---
name: bullastrator-release
description: >-
  Prepare and publish a Bullastrator release by verifying and updating
  CHANGELOG.md and CHANGELOG.web.md, bumping versions in Cargo.toml, Cargo.lock,
  package.json, package-lock.json, and tauri.conf.json, creating an annotated
  v* git tag, and pushing the tag to trigger the release workflow. Use when the
  user asks to cut, prepare, tag, or publish a Bullastrator release.
---

# Bullastrator Release

Use this skill to cut a release for Bullastrator safely and consistently.

## Pre-flight Checks

1. Resolve the target version as `X.Y.Z` (strip any leading `v` for file versions; the git tag is always `vX.Y.Z` because `.github/workflows/release.yml` only triggers on `v*`).
2. Inspect repository state:
   - `git status -s`
   - `git branch --show-current`
   - `git tag --sort=-v:refname | head -n 5`
   - `git log <last-tag>..HEAD --oneline`
3. Safety stops before modifying or pushing:
   - If the target tag `vX.Y.Z` already exists locally or on `origin`, stop and report it.
   - If the current branch is **not** `main`, warn the user and confirm they want to tag and trigger `Publish Release` from this branch before creating or pushing the tag.
   - If there are unrelated uncommitted changes, leave them untouched and exclude them from any release commit.

## Step 1: Verify & Update Changelogs

Check whether both `CHANGELOG.md` (Desktop) and `CHANGELOG.web.md` (Web/CLI) already contain a `### [X.Y.Z] - DD-MM-YYYY` section.

- **If both already have accurate entries for `X.Y.Z`:** leave them unchanged and continue to Step 2.
- **If either is missing or incomplete:** inspect the real commits and diffs since the previous `v*` tag (`git log <last-tag>..HEAD` and targeted `git show` calls) and prepend a new section matching the existing format:

```markdown
### [X.Y.Z] - DD-MM-YYYY

#### Added
- **Area**:
  - Concrete change derived from commits.

#### Changed
- **Area**:
  - Concrete change derived from commits.

#### Fixed
- **Area**:
  - Concrete fix derived from commits.
```

Rules:
- Omit empty subsections (`Added` / `Changed` / `Fixed`).
- Keep `CHANGELOG.md` focused on desktop and shared changes.
- Keep `CHANGELOG.web.md` focused on web, CLI, RBAC, API, and shared changes.
- Never invent features or fixes that are not in the commits/diffs.

## Step 2: Update Version Numbers

Run the helper script to update all Bullastrator version files in one step:

```bash
python3 .agents/skills/bullastrator-release/scripts/bump-version.py X.Y.Z
```

This updates:
- `crates/Cargo.toml` (`[workspace.package] version`)
- `crates/Cargo.lock` (`bullastrator-cli`, `bullastrator-core`, `bullastrator-desktop`, `bullastrator-storage`, `bullastrator-web`)
- `package.json` (`version`)
- `package-lock.json` (top-level `version` and `packages[""].version` if present)
- `crates/bullastrator_desktop/tauri.conf.json` (`version`)

You can run with `--check` first (or after) to verify every file matches `X.Y.Z`:

```bash
python3 .agents/skills/bullastrator-release/scripts/bump-version.py X.Y.Z --check
```

If any version files already match `X.Y.Z`, the script leaves them unchanged.

## Step 3: Verify & Commit

1. Review `git diff` across all modified changelog and version files.
2. Confirm no stray previous Bullastrator version strings remain outside `CHANGELOG*.md` and third-party lockfile entries:
   ```bash
   rg -n "<prev-version>" --glob '!node_modules/**' --glob '!crates/target/**' --glob '!.svelte-kit/**' --glob '!build/**' --glob '!CHANGELOG*.md'
   ```
3. If any changelog or version files were modified, stage only those release files, commit them (`vX.Y.Z`), and push the branch only after confirming with the user if the branch is not yet pushed or not `main`.

## Step 4: Create & Push the `v*` Tag

Create an **annotated** tag matching repository convention:

```bash
git tag -a vX.Y.Z -m "Release vX.Y.Z"
git push origin vX.Y.Z
```

Note: Do not create a tag without the `v` prefix; `.github/workflows/release.yml` watches `tags: ["v*"]`.

## Step 5: Verify & Report

1. Confirm locally and remotely:
   ```bash
   git show vX.Y.Z --no-patch
   git ls-remote --tags origin vX.Y.Z
   ```
2. Report:
   - Version & branch tagged (`vX.Y.Z` on `<branch>` at `<short-sha>`)
   - Whether `CHANGELOG.md` / `CHANGELOG.web.md` were already up to date or updated
   - Which version files changed
   - Tag push confirmation (noting that `Publish Release` runs on `v*` tags)
   - Any blocker (e.g., auth/network failure, existing tag, or unpushed branch commit)

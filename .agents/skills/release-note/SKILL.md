---
name: release-note
description: Write PR entries and prepare versioned release notes for the OMMX Python and Rust SDKs.
---

# Release Note Writer

For a single PR, follow the steps below. When preparing a release, compare
each affected SDK against its own previous release tag and check the merged
PRs for missing entries and ordering. Use the [shared entry format](#shared-entry-format).

## Scope

OMMX has separate release note surfaces:

- **Python SDK**: `docs/en/release_note/ommx-{version}.md` and `docs/ja/release_note/ommx-{version}.md`
- **Rust SDK**: release-line pages under
  `rust/ommx/doc/release_note/{major}.{minor}.md` (for example,
  `rust/ommx/doc/release_note/3.1.md`).

`rust/ommx/doc/release_note.md` is only the release-line index. Update it when
adding or renaming a release line, but never append individual release entries
to the index.

Add entries only to the surfaces affected by the PR.

For the **Python SDK** release note, include changes visible to Python users:
- New Python API, classes, methods, properties
- Behavior changes in Python SDK
- Bug fixes affecting Python users
- Adapter changes

For the **Rust SDK** release note, include changes visible to Rust crate users:
- New or changed public Rust API
- Behavior changes in the Rust SDK
- Bug fixes affecting Rust SDK users
- Serialization, schema, or error-surface changes exposed through Rust APIs

Do NOT include:
- Rust SDK internal changes that do not affect the public Rust API or user-visible behavior
- Python SDK internal changes that do not affect Python users
- CI/CD, documentation-only, or tooling changes
- AGENTS.md or development workflow changes

## Steps

1. Identify the current PR:
   ```
   gh pr view --json number,title,body,url
   ```

2. Understand what changed by reviewing the full diff against main:
   ```
   git diff main...HEAD
   ```

3. Decide which release note surfaces are affected:
   - Python SDK changes go to both language files:
     - `docs/en/release_note/ommx-{version}.md`
     - `docs/ja/release_note/ommx-{version}.md`
   - Rust SDK changes go to the affected release-line page.
   - If a PR affects both SDKs, update all affected files.

4. Apply GitHub Release labels to the PR before writing entries.
   - Read and follow `../ommx-pr-labeling/SKILL.md`.
   - Audit the live PR diff, `.github/release.yml`, and current PR labels, then
     apply every semantically correct Release label while preserving unrelated
     labels.
   - Use the resulting labels to choose the release-note surfaces and entry
     categories. Resolve any mismatch between the labels and the proposed
     release-note placement before editing the notes.

5. Determine the target SDK release line for every affected surface.
   - For Python, use `$ARGUMENTS` (e.g. "3.1") when provided; otherwise infer
     from the latest file in `docs/en/release_note/`.
   - For Rust, select the matching file under
     `rust/ommx/doc/release_note/`. Use `rust/ommx/doc/release_note.md` only to
     confirm how release-line pages are routed from the index.

6. Read the affected pages. For a new minor line, add the Python pages to
   both language toctrees or register the Rust page in the release-line
   index and `rust/ommx/src/lib.rs` under `doc::release_note` (e.g. `v3_1`).

7. Check whether the same user-facing behavior is already explained in Tutorial
   or User Guide pages under `docs/en/` and `docs/ja/`. When detailed docs
   already exist, keep the release note concise and link readers to the
   relevant Tutorial/User Guide section instead of duplicating the full explanation.
   For Rust SDK changes, also check `rust/ommx/doc/` and prefer concise links to
   existing Rust docs such as the migration guide when appropriate.

8. Write the affected entries using the [shared entry format](#shared-entry-format)
   and the SDK-specific guidance below.

9. Show the user the diff of what was added for review.

## Shared entry format

Use this format for the Python SDK and for the Rust SDK from 3.1 onward.
Keep one page per minor line in each language.

- Add new PRs under `## Unreleased` at the top of the page, immediately
  after the page title. Create the section if needed.
- When preparing a release, move its entries into `## <version>` directly
  below `## Unreleased`. Keep unreleased changes at the top and list
  versions newest first, including prereleases and patch releases.
- Give each PR its own `###` heading with emoji, title and PR link directly
  under its version. Use the following order without category headings.

1. 🛠 Bug fixes
2. ⚠ Breaking changes
3. 🆕 New features

Within each category, put the most recently merged PR first. Use merge order
even when PR numbers suggest a different order. Insert an open PR at the top
of its category and check the order when preparing the release. For a change
with multiple markers, list them in category order and sort by the first one
(e.g. `🛠 ⚠` for a fix that breaks compatibility). Place other categories used
by the release line after these three.

## Python SDK

Write the English entry first, then translate it naturally into Japanese.
Include a code example for new APIs. Use the same markers, PR links and
entry order in [English](../../../docs/en/release_note/ommx-3.1.md) and
[Japanese](../../../docs/ja/release_note/ommx-3.1.md).

English and Japanese examples for the same feature:

```markdown
### 🆕 Construct a Polynomial from a coefficient mapping ([#1421](https://github.com/Jij-Inc/ommx/pull/1421))
```

```markdown
### 🆕 係数のマッピングから Polynomial を構築 ([#1421](https://github.com/Jij-Inc/ommx/pull/1421))
```

## Rust SDK

Write in English for docs.rs. Explain the behavior change or migration
step for Rust users and link public items with Rustdoc syntax, as in
[Rust SDK 3.1.x](../../../rust/ommx/doc/release_note/3.1.md).

```markdown
### 🆕 Identify the constraint or variable in conflict ([#1479](https://github.com/Jij-Inc/ommx/pull/1479))

Downcast the error to [`InfeasibilityLocation`](crate::InfeasibilityLocation)
to retrieve the conflicting ID.
```

**Rust SDK 3.0 only.** Preserve the [redesign overview](../../../rust/ommx/doc/release_note/3.0.md)
organized by topic with `Related PR` or `Related PRs` links. Append 3.0
patch entries under the final `## 3.0.x updates` section.

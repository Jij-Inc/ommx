---
name: release-note
description: Append release note entries for the current PR to both English and Japanese release notes
argument-hint: "[version e.g. 3.0]"
disable-model-invocation: true
allowed-tools: "Bash(git *) Bash(gh *) Read Edit"
---

# Release Note Writer

Write release note entries for the current branch's PR in both English and Japanese.

## Scope

This is the **Python SDK** release note. Only include changes visible to Python SDK users:
- New Python API, classes, methods, properties
- Behavior changes in Python SDK
- Bug fixes affecting Python users
- Adapter changes

Do NOT include:
- Rust SDK internal changes (unless they surface as Python API changes)
- CI/CD, documentation-only, or tooling changes
- CLAUDE.md or development workflow changes

## Steps

1. Determine the target version from `$ARGUMENTS` (e.g. "3.0"). If not provided, infer from the latest file in `docs/en/release_note/`.

2. Identify the current PR:
   ```
   gh pr view --json number,title,body,url
   ```

3. Understand what changed by reviewing the full diff against main:
   ```
   git diff main...HEAD
   ```

4. Read the existing release note files:
   - `docs/en/release_note/ommx-{version}.md`
   - `docs/ja/release_note/ommx-{version}.md`

5. Follow the shared [Python SDK entry format](../../../.agents/skills/release-note/SKILL.md#python-sdk-entry-format) for heading examples, emoji, and sort order. Include a code example for new APIs. Write the English entry first, then translate it naturally into Japanese.

6. Show the user the diff of what was added for review.

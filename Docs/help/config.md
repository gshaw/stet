# .stet.toml

Each knowledge repo has a `.stet.toml` at its root. It holds only what that repo does
differently from the shared setup; everything else is built into stet. stet writes the
tool configs from it into its cache on every run. `stet sync` writes the few files a repo
keeps, and `stet check` fails when one differs.

```toml
# Top-level keys come before any [table].
kind = "notes"   # or "code": a code repo keeps its own mise.toml and CI (default notes)
ci = true        # write .github/workflows/static-analysis.yml (default: true for notes)
publish = true   # `stet publish` may copy notes from this repo (default true)
never_publish = ["HomeAutomation/"]   # paths publish refuses even so

[[ignore]]
paths = ["Journal/Diary/2*.md", "Writing/pieces/"]
tools = ["rumdl", "rules"]   # default: both
reason = """
Why these are skipped. Written as a comment beside the paths in the tool configs."""

[frontmatter]
allow = ["Cooking/drafts/"]   # on top of AgentSkills/ and .claude/

[mise]
check_tasks = ["index-check"]   # the repo's own tasks that check and CI run too
```

## Paths

Patterns are gitignore-style, from the repo root. A trailing `/` means a folder and
everything in it: `Writing/pieces/`. A glob matches files: `Journal/Diary/2*.md`.

`tools` names who skips the paths: `rumdl`, the Markdown formatter and linter, and `rules`
for stet's house rules. Leave it out to skip them everywhere. `prettier` and
`markdownlint` still work and mean `rumdl`, which replaced both. `cspell` and a
`[cspell]` table do nothing now that stet doesn't spell-check; `stet check` warns about
them (`retired-config`) until they're removed.

Every repo also skips `Inbox/`, `node_modules/` and `**/.build/` everywhere.

## The files in the repo

- `.mise.toml`: stet's down to the marker line
  `# ---- Below this line: this repo's own tasks. …`. It pins stet, at the version that
  last ran `stet sync`, and hk. Add the repo's own tasks below it; a task that needs a
  tool names it with `tools = { node = "24" }`.
- `hk.pkl`: stet's down to the marker line
  `// ---- Below this line: this repo's own steps. …`. The pre-commit hook, check-only
  with no stash: `stet check --check-only` on the whole repo in a knowledge repo, or
  `--files` on the staged files in a code repo (with none, as when a commit stages only
  images, it checks nothing), then the repo's own steps, set below the marker as
  `local repo_steps = new Mapping<String, Step> { … }`. hk's global hook runs it; turn
  that on once per Mac with `hk install --global --mise`.
- `.github/workflows/static-analysis.yml` when `ci` is true: installs stet with mise and
  runs `stet check --check-only`.

A code repo (`kind = "code"`) gets only `hk.pkl`. It pins
`"github:gshaw/stet"` and hk in its own `mise.toml`, with `use_versions_host = false`
under `[settings]` (`stet check` says when any of it is missing or behind), and runs
`stet check --check-only` in its own CI. Frontmatter is allowed in
`.github/` in every repo, for GitHub's issue templates.

rumdl keeps no config in the repo. An older stet wrote `.prettierrc.yaml`,
`.prettierignore`, `.markdownlint-cli2.yaml` and a `.cspell.yaml` of words; `stet sync`
removes them. A `.cspell.yaml` the repo wrote itself stays.

After editing `.stet.toml`, run `stet sync`, then `mise run check`, and commit both.

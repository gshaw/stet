# stet: keep the knowledge repos in shape

`stet` is a small Rust CLI for Gerry's Markdown knowledge repos (Workshop, Life, Health,
Finances, Arniston). It does the mechanical parts of the pattern in Workshop's
`Meta/README.md`; judgment stays with the agents.

_Stet_ is the proofreader's mark for "let it stand", written in the margin to keep text
that was crossed out. That's the superseded-block rule: old text stays, marked and dated.
stet is one of the three Bunter tools, beside [rota](https://github.com/gshaw/rota) and `am`.

## Install

A repo pins stet in `.mise.toml`, and mise installs it from the GitHub releases:

```toml
[tools]
"github:gshaw/stet" = "0.1.0"
```

stet brings its own Prettier, cspell and markdownlint-cli2: it installs each once, with
`npm ci` from a lockfile built into stet, and runs it on mise's Node, for every repo. A repo
pins nothing else for its Markdown.

For Gerry's own build, `mise run publish` checks, tests, builds, signs and installs
`~/.local/bin/stet`. It signs with the certificate in `ROTA_SIGN_IDENTITY`, rota's, set
once per Mac with `mise set -g`; without it, stet installs unsigned with a warning.

## Checking a repo

```sh
mise run check            # in a knowledge repo: runs stet check
stet check                # the same: format, spell-check, lint, house rules
stet check --check-only   # change nothing, as CI does
stet check --warnings     # list the warnings too, not just the count
stet check --all          # every repo in ~/.config/stet/config.toml
stet check --check-only --files a.md b.md   # only findings in these, as a code repo's hook does
stet sync                 # rewrite .mise.toml, hk.pkl and CI from .stet.toml
stet doctor               # mise, Node and the tools run; every repo is in sync
```

Each repo's `.stet.toml` holds only what it does differently; `stet help config` has every
key, and `stet help rules` the house rules. Every command takes `--json`; the documents
and exit codes are in [Docs/json-contract.md](Docs/json-contract.md). How stet works is
in [Docs/design.md](Docs/design.md), and why in [Docs/decisions.md](Docs/decisions.md).

## The pre-commit hook

Every repo stet looks after, knowledge or code, has a generated `hk.pkl`: before each
commit, [hk](https://hk.jdx.dev) runs `stet check --check-only`, check-only and without a
stash. A knowledge repo checks the whole repo, since the hook is its only check; a code
repo checks only the staged files (`--files`; none, as when only images are staged,
passes) and leaves the rest to CI. A code repo adds its own steps
(rustfmt, SwiftLint) below the marker line at the end. Turn hk on once per Mac:

```sh
hk install --global --mise
```

`stet doctor` fails a repo without it.

## Starting a repo

```sh
stet init ~/Documents/Music
```

The bootstrap from Workshop's `Meta/README.md` as one command: `git init`, `.stet.toml`
and the generated configs, `.gitignore`, a `README.md` and an `AGENTS.md` with the
universal rules and ❌ where only a person can fill in, the `CLAUDE.md` symlink, and an
untracked `Inbox/`. The new repo passes `stet check` as it stands. It prints what's left:
the GitHub repo, the config entry, the first content.

## The inbox

```sh
stet inbox          # what's waiting in every repo's Inbox/
stet inbox --mail   # and where each repo says mail goes
stet inbox --json   # both, for the nightly mail run
```

The repos come from `~/.config/stet/config.toml` (`repos = [...]`). The mail rules are
each repo's "Mail that belongs here" section in its `AGENTS.md`, read as data: the
bullets, the "Not here:" line, and any notes. The prose stays the source.

## Publishing a note

```sh
stet publish ~/Documents/Workshop/Web/web-app-recovery.md
```

Copies one note into the site repo from `[publish]` in the config file (gshaw.ca's
`content/articles/`) as a Hugo draft: front matter with the title, today's date and
`draft: true`. It refuses a note from a repo with `publish = false` (Health, Finances,
Arniston), under a repo's `never_publish` paths (Workshop's `HomeAutomation/`), flagged
⚠️ publish-review, or that looks like it holds a key, token, password, account or card
number. Links into the private repos become plain text and their images are dropped. It
prints the new file's path and never commits, pushes or deploys: Gerry reads it first.

## Developing

`mise run test`, `mise run check` (format and lint everything: stet, rustfmt, clippy),
`mise run lint` (the same, check-only), and `mise run snapshots` to review changed
snapshots. stet checks its own docs and spelling: the hook runs the released stet pinned in
`mise.toml`, then rustfmt and clippy, on the staged files. CI runs those on the whole repo,
plus the tests. To release, bump `version` in
`Cargo.toml` and merge, then run `mise run release` from main: it pushes the matching tag
(`v0.2.0`) and waits while the release workflow builds the Mac and Linux binaries and
attaches them to a GitHub release. Agents working on this repo start with
[AGENTS.md](AGENTS.md).

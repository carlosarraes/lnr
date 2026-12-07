# lnr

Requires Rust 1.94 or newer.

A Rust CLI for Linear workflows used by agents and humans. Read issue context,
search work, update issues, add comments, manage relations, and inspect projects
without writing GraphQL.

```sh
cargo install --path . --locked
lnr auth login
# Or reuse an existing CLI credential:
lnr auth import-linear --workspace YOUR_WORKSPACE
lnr issue list --assignee me --state started --json
lnr issue context ENG-123 --json
lnr project list --mine --json
```

Alternatively, provide `LINEAR_API_KEY` through your shell's secret management.
`--workspace SLUG` selects a stored workspace even when that variable is set.
Import reads the existing schpet Linear CLI credentials. On macOS, credentials
are stored in `~/.config/lnr/credentials.json` with mode `0600`, inside a `0700`
directory. This works in SSH and agent shells without Keychain prompts. Linux
uses that file when it already exists and otherwise defaults to Secret Service.
Secrets never appear in command output.

Run `lnr` (or `lnr --workspace SLUG`) in a terminal to open the read-only Ratatui
project overview. It shows project progress with details below the selected row.
`Tab` switches All/Mine; `/` searches project names; `f` filters by team, status,
and involvement. In filters, Tab changes group, Space toggles, Enter applies,
and Escape cancels. Mine includes projects you lead, belong to, or have assigned
issues in.

Use arrows or `j`/`k` to move, Enter to open project issues and discussion, and
Escape to go back. `n` loads the next page, `r` refreshes, PageUp/PageDown scroll
details, `?` shows help, and `q` quits the overview. Ctrl-C exits from any screen.
Projects at 100% progress are hidden by default. Uppercase `C` toggles their
visibility immediately using loaded data; missing progress remains visible.
Counts distinguish visible and loaded results; incomplete pages are labeled. The minimum
viewport is 60 columns by 18 rows. Narrow terminals hide secondary columns.

The TUI does not edit Linear data. Existing CLI commands keep their output
contracts. Redirected input/output and explicit JSON mode never launch the TUI;
use `lnr --help` for command help.

## Agent usage

Piped output defaults to JSON. Use `--json` explicitly when invoking from an
agent's terminal. `lnr schema` describes commands, flags, output shapes, and exit
codes without authentication. Only `auth login` requires browser authorization.

```sh
lnr issue list --team ENG --search timeout --limit 20 --json
lnr issue search timeout --team ENG --json # Shorthand for issue list --search
lnr issue list --project appraiser --title inconclusive --json
lnr issue list --team ENG --created-since 7d --json # Created in the last 7 days
lnr issue view ENG-123 --json # Includes relations and all comments, newest last
lnr issue get ENG-123 --json # Alias of issue view
lnr issue view ENG-123 --no-comments --json
lnr issue view ENG-123 --field state.name # Bare value, for scripts and grep
lnr issue view ENG-123 --field title,state.name,assignee.name # key: value lines
lnr issue view ENG-123 --output text # Title, state, assignee, labels, description, relations
lnr issue ready --team Engineering --json # My unstarted issues with no unfinished blockers
lnr issue context ENG-123 --limit 10 --json
lnr issue update ENG-123 --state 'In Progress' --assignee me --json
lnr issue comment add ENG-123 --body-file report.md --json
lnr issue comments ENG-123 --json # Alias of issue comment list
lnr issue comment edit COMMENT_ID --body 'Updated report' --mention carlos --json
lnr issue comment delete COMMENT_ID --json
lnr issue relation add ENG-123 --blocks ENG-456 --json
lnr project issues PROJECT_UUID --assignee me --all --json
```

Use file inputs for long text; `--body-file -` and `--description-file -` read
stdin without changing line breaks. Lists expose cursors; `--all` explicitly
fetches every page. Context has independent cursors for comments, children,
outgoing relations, and incoming relations.

`--description TEXT` accepts inline issue descriptions. `--title TEXT` on issue
lists is a case-insensitive title filter, while `--search TEXT` searches full
issue content; `lnr issue search TEXT` is shorthand for `issue list --search TEXT`. Projects resolve by case-insensitive exact name or unique
prefix/slug. Comment add/edit support repeatable `--mention NAME`, prepend the
resolved profile URLs, and report `mentioned_users`. Notification delivery is
unverified.

`--created-since WHEN` on `issue list`, `issue search`, `issue ready` and
`project issues` keeps issues created at or after WHEN. WHEN is a duration ago
(`30m`, `12h`, `7d`, `2w`), an ISO 8601 date (`2026-12-01`), or a datetime with
offset (`2026-12-01T09:00:00-03:00`). Linear applies it server-side, so it
combines with the other filters, `--limit` and `--all`. Any other value exits 2
before a request is sent.

### JSON output

Every command that returns issues uses the same envelope and issue object:

- `issue create`, `issue update`, `issue view`/`get`: `data` is one issue object.
- `issue list`, `issue search`, `issue ready`, `project issues`: `data` is an
  array of issue objects, with no `nodes` or `issues` wrapper, and `meta.page`
  holds `end_cursor`, `has_more` and `complete`.
- Each issue object has the keys `id`, `identifier`, `title`, `description`,
  `url`, `priority`, `state {id,name,type}`, `team {id,key,name}`,
  `assignee`, `project {id,name}`, `parent {id,identifier,title}`,
  `branch_name`, `creator`, `created_at` and `updated_at`. Absent
  values are `null`, never missing keys. `issue view` adds `labels`,
  `relations` and (unless `--no-comments`) `comments`.
- `assignee`, `creator` and each comment's `user` are user objects
  `{id,name,email,key,type}`: `name` is the user's display name, or the full
  name when the display name is empty, and `email` is `null` when Linear omits
  it. State, team and project objects have no `email` key.
- `meta.identifiers` lists the identifiers in `data`, in order: one for
  single-issue commands, the whole page for lists.

```sh
lnr issue create --team ENG --title 'Fix timeout' --json
# {"schema_version":1,"data":{"id":"…","identifier":"ENG-1","title":"Fix timeout",…},
#  "meta":{"identifiers":["ENG-1"]}}
lnr issue search timeout --json
# {"schema_version":1,"data":[{"id":"…","identifier":"ENG-1",…},{"id":"…","identifier":"ENG-7",…}],
#  "meta":{"complete":true,"page":{"end_cursor":null,"has_more":false,"complete":true},
#          "identifiers":["ENG-1","ENG-7"]}}
lnr issue list --team ENG --json | jq -r '.meta.identifiers[]' # Works for every command above
```

`lnr schema` publishes the same contract under `issue_json`.

A missing issue exits 4 and names the active credential's workspace and its
source (`LINEAR_API_KEY` or the stored workspace in `config.toml`), never the
key. A card from another workspace looks missing, so check that before retrying.

See [CLI contracts and examples](docs/cli.md) for authentication, field clearing,
error recovery, and raw API access.

## Development

The justfile follows the build and sync commands used in our other Rust CLIs:

```sh
just build           # Install lnr and a linear symlink into ~/.local/bin
just sync            # Also install on mac, building there when OS/arch differ
just sync HOST       # Install on another SSH host
just check           # Formatting, Clippy, and tests
just release 0.0.1   # From clean, pushed main: verify, tag, push, publish via CI
```

Sync requires SSH, rsync, and Rust on the destination when building there.
Release requires Python 3 and the `upstream` Git remote. It updates Cargo's
package version and lockfile, then pushes the release commit and tag atomically.
Failed checks leave local changes available to inspect. Release archives contain
binaries for Linux x86_64 and macOS Apple Silicon and Intel.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
python3 scripts/measure.py
```

Integration tests run the real binary against local HTTP fixtures. They never
modify a Linear workspace. Built-in GraphQL documents compile against a checked-in
schema. `src/service` contains reusable asynchronous workflows; `src/cli` owns
argument parsing and presentation.

The reference schema's source and attribution are in [graphql/README.md](graphql/README.md).

See [verification results and known limits](docs/verification.md) for the Linux/macOS
checks, independent review, and repeatable measurements.

## Authentication and agent shells

`lnr auth status` lists configured and importable workspaces without requiring
keychain access. `lnr auth default mondrio` sets the default. A single configured
workspace is selected automatically; `--workspace` overrides the default and
`LINEAR_API_KEY`. Without `--workspace`, issue keys such as `MON-123` and
`--team MON` select the configured workspace (or environment key) that owns the
team. Team keys are cached in `${XDG_CACHE_HOME:-~/.cache}/lnr/teams.json`
(no secrets) and refreshed by probing on a miss, `lnr team list`, and
`lnr auth status --check`. A team key owned by two workspaces, or keys from two
workspaces in one command, exit 2 and ask for `--workspace`.
`lnr auth status --workspace mondrio` verifies a stored credential with Linear.
`lnr auth status --check` verifies the active credential, including an environment key.

OAuth uses PKCE, stores access and refresh tokens in the same credential store, and refreshes
before expiry. To replace an imported API key with OAuth, run
`lnr auth login --workspace mondrio --replace` in your Mac terminal. macOS no longer requires an unlocked keychain.

After upgrading from the Keychain-backed version, run
`lnr auth import-linear --workspace mondrio` once to populate the file store.
`lnr auth status` reports the active `credential_store`. `XDG_CONFIG_HOME`
overrides `~/.config`. Set `LNR_CREDENTIAL_STORE=file` to use the file store on
Linux, or `LNR_CREDENTIAL_STORE=keyring` to explicitly opt into Keychain/Secret Service.
Use the same override for import/login and subsequent commands.

The default OAuth client ID and `http://127.0.0.1:8484/callback` come from the
original lnr implementation. Use `--client-id` or `LNR_CLIENT_ID` for your own
Linear OAuth application and register the callback URL; `--port` changes it.
For a browser on another machine, forward port 8484 to the host running lnr and
use `lnr auth login --no-browser`. The authorization URL is printed on stderr.

`just build` and `just sync` install an executable `linear` symlink, so scripts do
not depend on an interactive alias. Both names use lnr syntax. Ensure zsh agents
can find them by putting this in `~/.zshenv`:

```sh
export PATH="$HOME/.local/bin:$PATH"
```

Existing shells may need to reload their environment. Other shells must inherit
that PATH or use `~/.local/bin/lnr` directly.

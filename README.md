# lnr

A Linear CLI for agents and humans: read, search, update and comment on issues without writing GraphQL.

## Install

Download the archive for your platform (Linux x86_64, macOS Apple Silicon or Intel) from [GitHub releases](https://github.com/carlosarraes/lnr/releases/latest) and put `lnr` on your PATH:

```sh
curl -fsSL https://github.com/carlosarraes/lnr/releases/latest/download/lnr-x86_64-unknown-linux-gnu.tar.gz | tar xz -C ~/.local/bin lnr
```

Or build from a checkout with `just build` (installs `lnr` and a `linear` symlink into `~/.local/bin`).

## Auth

```sh
lnr auth login                                   # browser OAuth
lnr auth import-linear --workspace YOUR_WORKSPACE # reuse an existing Linear CLI credential
```

`LINEAR_API_KEY` also works. Credentials are stored in `~/.config/lnr/credentials.json` (mode 0600) on macOS; Linux uses that file if it exists, otherwise Secret Service. `--workspace SLUG` picks a stored workspace.

## Use

```sh
lnr issue list --assignee me --state started --json
lnr issue search timeout --team ENG --json
lnr issue view ENG-123 --json                      # with relations and comments
lnr issue context ENG-123 --json                   # plus project, parent, children
lnr issue update ENG-123 --state 'In Progress' --assignee me --json
lnr issue comment add ENG-123 --body-file report.md --json
lnr project list --mine --json
```

Piped output is JSON. `lnr` with no command opens a read-only project overview in the terminal. `lnr schema` describes commands, flags and output shapes; more contracts are in [docs/cli.md](docs/cli.md).

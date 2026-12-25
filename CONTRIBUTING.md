# Contributing

Thanks for wanting to help! Shelldon is small on purpose, so it's easy to find your way around.

## Layout

Shelldon is one Rust program, `ait`, and two thin shell plugins. The program is the daemon, the client, the menus and the command. Only what must run inside your shell (keys, ghost text, the prompt) is shell code.

| Path | What lives there |
|---|---|
| `plugin/zsh/`, `plugin/bash/` | The shell side, one file per feature; `plugin/ai-terminal.{zsh,bash}` load them |
| `src/cli/` | The `ait` command |
| `src/client/` | Talks to the daemon, starts and stops it |
| `src/daemon/` | The background process: socket, one instance per socket, request router |
| `src/protocol.rs` | What the plugins and the daemon say to each other |
| `src/ask/` | Everything that asks the SI: explain, `# requests`, `why`, suggestions |
| `src/ask/prompts/` | Every prompt, as plain text |
| `src/llm/` | AI providers; add one in `src/llm/registry/` |
| `src/complete/` | Instant suggestions without a model: branches, files, scripts, subcommands |
| `src/project/` | Reads a folder: kind of project, setup, next steps (`ait here`) |
| `src/predict/` | Guesses the next command for an empty prompt |
| `src/habits/` | What's learned from the commands you run, and the `ait me` page |
| `src/menu/` | The menu |
| `src/privacy.rs`, `src/risk.rs` | Redaction, and the check for commands that can lose data |
| `src/shell/`, `src/storage/`, `src/text/` | Helpers: paths and git, files on disk, colours and frames |
| `tests/` | The real daemon, and both plugins in a real terminal |
| `examples/bench/` | Scores `# requests` with a local model |
| `daemon/aitd/` | Keeps terminals opened before the move from Python to Rust working; goes away in 0.5 |
| `docs/` | The logo and how to use it, the demo and the script that records it |

## Getting started

You need [Rust](https://rustup.rs) 1.88 or later.

```bash
git clone https://github.com/thejunghare/shelldon.git
cd shelldon
./install.sh
cargo test
```

After a change, run `cargo build --release` and open a new tab: it replaces the running daemon by itself. `ait daemon --foreground` shows the log in the terminal (after `ait stop`).

Before a pull request, run what CI runs:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Before and after changing a prompt, run the benchmark (it needs Ollama):

```bash
cargo run --release --example bench -- --model llama3.2:3b --repeat 3
```

## How the code is written

These rules come from guides worth reading: the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/checklist.html), [Command Line Applications in Rust](https://rust-cli.github.io/book/), [The Rust Book on modules](https://doc.rust-lang.org/book/ch07-05-separating-modules-into-different-files.html) and Google's [Shell Style Guide](https://google.github.io/styleguide/shellguide.html).

- **One job per file.** A file that needs "and" to describe it should be two.
- **Names and types first, comments second.** Comments say why, not what. Everything public has one.
- **Errors are values.** No `unwrap`, `expect` or `panic!` outside tests; Clippy checks it. An error's text is shown to the user, so write it for them, with what to do next.
- **No `unsafe`.** The compiler refuses it.
- **Never block the daemon.** Files, git and other programs go through `App::blocking`.
- **Shell code stays small.** If it could be Rust, it should be. Keep the bash plugin compatible with bash 3.2.
- **Tests sit next to what they test**, and say in their name what should be true. Model tests go through real HTTP to a fake server (`src/testing/model.rs`).

## What Shelldon must always do

- **Never auto-run something risky.** Anything that can lose data must ask first.
- **Keep it native.** Output should look like it belongs in Terminal.app: use its own colours through `text::Theme`, a frame only for menus and pages you ask for, and nothing extra around answers.
- **Don't send more than needed** to the model provider, and keep redaction in front of it.
- Keep pull requests focused, and describe how you tested them.

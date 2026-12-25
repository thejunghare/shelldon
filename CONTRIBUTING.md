# Contributing

Thanks for wanting to help! Shelldon is small on purpose, so it's easy to find your way around.

## Layout

| Path | What lives there |
|---|---|
| `plugin/ai-terminal.zsh` | The zsh side: key bindings, ghost suggestions, `why`, `ait` command |
| `plugin/ai-terminal.bash` | The bash side: `# requests` via `PROMPT_COMMAND`, `why`, `ait`; keys on bash 4+ |
| `bin/ait` | The `ait` command as an executable (linked into `~/.local/bin`); the plugins hand most subcommands to it |
| `daemon/aitd/client.py` | Tiny socket client the bash plugin uses (keep its imports light) |
| `daemon/aitd/` | The Python daemon: talks to the model providers |
| `daemon/aitd/complete.py` | Instant suggestions without a model: branches, files, scripts, subcommands |
| `daemon/aitd/project.py` | Reads a folder: kind of project, setup, next steps (`ait here`) |
| `daemon/aitd/habits.py`, `me.py` | What's learned from the commands you run, and the `ait me` page |
| `daemon/aitd/menu.py` | The menu: runs in the terminal, so keep its imports light |
| `daemon/aitd/ui.py` | Colours and frames shared by the menu and panels |
| `daemon/aitd/predict.py` | Guesses the next command for an empty prompt |
| `daemon/aitd/suggest.py` | SI suggestions, and the checks an answer must pass before it's shown |
| `daemon/aitd/prompts.py` | Every prompt sent to the model |
| `daemon/aitd/render.py` | How explanations are drawn in the terminal |
| `tests/` | Unit tests (`python -m unittest discover tests`) |
| `tests/bench.py` | Scores `# requests` with a local model; run it before and after changing a prompt |
| `docs/logo/` | The logo, its colours and how to use it |
| `docs/record_demo.py` | Records the README's demo from a real session |

## Getting started

```bash
git clone https://github.com/thejunghare/shelldon.git
cd shelldon
./install.sh
python3 -m unittest discover tests     # run from the repo root, using .venv/bin/python
zsh -n plugin/ai-terminal.zsh          # syntax checks
/bin/bash -n plugin/ai-terminal.bash   # macOS /bin/bash is 3.2: keep the bash plugin 3.2-compatible
```

After changing the daemon run `ait restart`; after changing the plugin open a new tab.

## Guidelines

- **Never auto-run something risky.** Anything that can lose data must ask first.
- **Keep it native.** Output should look like it belongs in Terminal.app: use its own colours through `ui.py`, a frame only for menus and pages you ask for, and nothing extra around answers.
- **Don't send more than needed** to the model provider, and keep redaction in front of it.
- Keep pull requests focused, and describe how you tested them.

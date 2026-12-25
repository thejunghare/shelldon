<div align="center">

<h1>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/logo/logo-dark.svg">
  <img src="docs/logo/logo.svg" width="420" alt="Shelldon">
</picture>
</h1>

**Intelligence in Terminal. SI in the terminal you already have.**

Free, open-source AI help for zsh, inside the Mac terminal you already have.<br>
Use models on your own Mac or your own API key. No new app, no login, no subscription. Most of it works in bash too.

[![CI](https://github.com/thejunghare/shelldon/actions/workflows/ci.yml/badge.svg)](https://github.com/thejunghare/shelldon/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![macOS](https://img.shields.io/badge/macOS-zsh%20%7C%20bash-black?logo=apple)
[![GitHub stars](https://img.shields.io/github/stars/thejunghare/shelldon?style=social)](https://github.com/thejunghare/shelldon/stargazers)
[![Buy me a coffee](https://img.shields.io/badge/Buy%20me%20a%20coffee-FFDD00?logo=buymeacoffee&logoColor=black)](https://www.buymeacoffee.com/thejunghare)

</div>

<div align="center">

<img src="docs/demo.svg" width="744" alt="Shelldon in a terminal: a request in plain English becomes a command, a grey suggestion is accepted, a failed command is explained, and a delete asks first">

<sub>A real session at real speed, with a 7B model running on the Mac (<code>qwen2.5-coder:7b</code>, Ollama). <a href="docs/record_demo.py">How it was recorded</a></sub>

</div>

---

## Why I built this

The first time I saw intelligence inside a terminal was in **Warp**, and it felt like the obvious future: ask in plain English, get the command, understand what it does. But the full experience sat behind a paid plan, which was out of my reach. It also meant installing a whole new terminal app, when macOS already ships a terminal that does everything right.

**We already had a terminal. We just needed intelligence in it.**

I also teach Linux and Bash commands to students at **School of Future Tech**. We live in the terminal every class: installing tools, moving around folders, running commands for the first time. Having suggestions, explanations and plain-English help **right inside the terminal they already use** turned out to be a huge plus. Students can see what a command does *before* they run it, and commands Shelldon recognises as risky ask first.

So Shelldon is a small, free, open-source plugin for zsh and bash. Bring your own API key (NVIDIA's is free), and your existing terminal gets smarter.

## Features

| | |
|---|---|
| **Ask in plain English** | Type `# make a new folder here` and press Return. Safe commands run straight away; risky ones ask `y/n` first. |
| **Why did that fail?** | Type `why` after an error. You get the cause in one line and the likely fix, ready to run. |
| **Explain any command** | Press `Ctrl+E` before running something. A quiet, native-looking breakdown appears above your prompt. |
| **Suggestions as you type** | Grey ghost text after the cursor: instantly from your history, git branches, changed files, folders and npm scripts, and from the SI after a short pause. Press `→` to accept. (zsh) |
| **Learns your habits** | Predictions follow what you really run, where, and in what order. It's kept in a private file on your Mac; `ait me` shows it, `ait forget` deletes it. |
| **A menu when you want one** | `Tab` on an empty prompt lists what you might want next. Arrows or typing to choose. (zsh) |
| **Knows your project** | `cd` into a project and Shelldon reads it: what it is, whether it's set up, and what you'd do next, waiting in grey on the empty prompt. `ait here` shows the full picture. |
| **zsh and bash** | Works in both, including the bash 3.2 that ships with macOS. |
| **Safety first** | A local risk check flags deletes, overwrites, `sudo`, `git reset --hard`, recursive permission changes, stopping processes and `curl \| sh`, whatever the SI says. It works from a list of patterns, so [it can miss some](#privacy--safety). |
| **Private by design** | API key in the macOS Keychain, secrets redacted before anything leaves your Mac, shell history never sent. |
| **Fast** | Written in Rust: suggestions from your Mac take about a millisecond. A small background daemon keeps connections warm, answers are cached on disk, and stale requests are cancelled as you type. |
| **17 AI providers** | Local models (Ollama, LM Studio/MLX, llama.cpp, Jan, exo and more: free, offline, nothing leaves your Mac) or cloud APIs (Anthropic, OpenRouter, Groq, Cerebras, Gemini, Together, Fireworks, NVIDIA). Switch any time with `ait use`. |

## Quick start

**Requirements:** macOS, zsh or bash, and [Rust](https://rustup.rs) 1.88+ (`brew install rust`), used once to build Shelldon.

```bash
git clone https://github.com/thejunghare/shelldon.git ~/shelldon
~/shelldon/install.sh
```

**This is a one-time setup.** The installer hooks Shelldon into both zsh (`~/.zshrc`) and bash (`~/.bashrc` and your login profile) and puts the `ait` command in `~/.local/bin`, so every new terminal tab is ready by itself. Open a new tab, then connect an AI, either an API key:

```bash
ait key        # paste an Anthropic, OpenRouter or NVIDIA key; it goes into the macOS Keychain
ait models     # pick the fastest model that answers for you
ait status     # check it worked
```

or local models with Ollama: free, offline, and nothing leaves your Mac:

```bash
brew install ollama && brew services start ollama
ollama pull llama3.2:3b
ait use ollama
```

See [AI providers and models](#ai-providers-and-models) for details.

**Updating:** `ait update` pulls the latest version, builds it and restarts the daemon. No need to run `install.sh` again.
**Something not working?** `ait doctor` checks your setup and says how to fix each problem.

## zsh or bash?

Everything works in zsh, the macOS default. bash gets everything except ghost suggestions, because bash's line editor (readline) can't draw grey text after the cursor.

| Feature | zsh | bash 4+ | bash 3.2 (macOS built-in) |
|---|:-:|:-:|:-:|
| `# request` + Return | ✅ | ✅ | ✅ |
| `why` | ✅ fix placed on your prompt | ✅ press `↑` for the fix | ✅ press `↑` for the fix |
| `Ctrl+E` explain | ✅ (async, keep typing) | ✅ | use `ait explain <cmd>` |
| `Ctrl+G` write a command | ✅ | ✅ | use `# request` |
| Suggestions as you type, next command | ✅ | ❌ | ❌ |
| Menu on `Tab`, learning your habits | ✅ | ❌ | ❌ |
| `ait here` | ✅ | ✅ | ✅ |
| `ait` commands | ✅ | ✅ | ✅ |

Newer bash: `brew install bash`. To switch Terminal.app to zsh instead: *Terminal → Settings → General → Shells open with → Default login shell*.

## Usage

### Ask in plain English

Start a line with `#`, say what you want, press Return:

```
% # show the 5 biggest files in here
  SI · 1.6s
% du -ah . | sort -rh | head -5
```

Risky commands wait for you:

```
% rm -r old-builds
⚠︎ Deletes files. They skip the Trash. Run it? y/n  1.2s
```

`y` runs it; any other key leaves it unrun, for you to edit. In zsh, `Ctrl+C` or `Esc` cancels while it's thinking, and `Ctrl+G` works on a line without the `#`.

### Why did that fail?

After a command fails, type `why`:

```
% git psuh origin main
git: 'psuh' is not a git command. See 'git --help'.
% why
  You typed psuh instead of push.

  git push origin main   Push with the right spelling

  First fix is on your prompt. Return runs it.  1.4s
% git push origin main
```

`why` reads the end of the failed command's output from the screen (Terminal.app, iTerm2 and tmux). The first time, macOS asks whether Terminal may control Terminal; allow it, or set `AIT_WHY_SCREEN=0` and `why` works from the command and exit status alone. You can also pipe output in: `make 2>&1 | why`. A risky fix (deletes, `sudo`, …) is shown but never put on your prompt.

### Suggestions (zsh)

Just type. Suggestions come from three places, in this order:

1. **Your history**, instantly. Mistyped commands and `cd`s to folders that aren't here are skipped, and commands that worked are preferred over ones that failed.
2. **What's here**, instantly and without any AI: git branches, changed files, folders, `package.json` scripts, Makefile targets, SSH hosts, Ollama models and common subcommands. `git ` alone offers the next step: `add .`, `commit -m "`, `push` or `status`.
3. **The SI**, after a short pause. Its answer is checked first: placeholders, folders or branches that don't exist, and anything risky are never shown.

| Key | |
|---|---|
| `→`, `End` or `Ctrl+F` | Accept the whole suggestion |
| `Option+→` | Accept one word (or one folder of a path) |
| `Tab` | Completes as usual; with `AIT_TAB_ACCEPT=1` it accepts the suggestion instead |
| anything else | Ignore it and keep typing |

### Your project and the next command

When you `cd` into a project, Shelldon reads the folder, says what it is, and puts the likely next command on your empty prompt in grey. `→` accepts it; Return on an empty prompt never runs it.

```
% cd shop
  Next.js project (pnpm) · on main, 2 changed
% pnpm install                                  ← grey, press → to accept
```

It keeps up as you work: `git add` leads to `git commit`, then `git push`; `mkdir` and `git clone` to `cd`; a new virtual environment to activating it; installing packages to starting the project; a failed command to `why`. Typing `cd shop` already offers ` && pnpm install`, before you're in.

`ait here` (zsh and bash) describes the folder:

```
  Next.js project (pnpm) · on main, 2 changed
  A small shop for handmade goods.

  Scripts: dev, build, lint

  You could:
  pnpm install   Packages aren't installed yet
  pnpm run dev   Start it
  git status     See what you've changed
```

It knows Node (and frameworks such as Next.js, Vue and Expo), Python (Django, FastAPI, Flask, uv), Rust, Go, Swift, Xcode, Flutter, Ruby, Gradle, Maven, Docker Compose, Makefiles and plain websites. All of this is worked out on your Mac, without AI. `# start this project` uses it too, so the SI picks the right commands.

### The menu (zsh)

Press `Tab` on an empty prompt:

```
╭─ What next? ─────────────────────────────── 1 of 182 ╮
│                                                      │
│  › type to filter                                    │
│                                                      │
│  NEXT                                                │
│  ▌ npm run dev                             Start it  │
│    git status                          Usually next  │
│  OFTEN HERE                                          │
│    npm test                                12× here  │
│    git log --oneline                        4× here  │
│                                                      │
╰─ ↑↓ move · ⏎ choose · esc close ─────────────────────╯
```

Your choice goes on the prompt; Return runs it. Commands that can lose data are marked ⚠︎. `Ctrl+O` opens the same menu to search for what you've already typed. `ait` alone and `ait use` alone open menus too, in zsh and bash.

### What it learns

Shelldon remembers the commands you run that work: which ones, in which folders, and what follows what. It starts from your existing zsh history. That's how it offers `npm start` in the project where you always run it, and `git push` after your usual `git commit`. `ait me` shows what it knows, and suggests aliases for long commands you type a lot.

Lines with secrets, lines starting with a space and commands that failed are never learned. `ait forget` deletes everything, and `AIT_LEARN=0` turns learning off.

### Explain

Type a command, **don't press Enter**, press `Ctrl+E`. If the cursor is mid-line, the first press jumps to the end (as `Ctrl+E` normally does) and the second explains.

### The `ait` command

| Command | What it does |
|---|---|
| `ait key [provider]` | Save an API key to the Keychain (provider detected from the key) |
| `ait use <provider>` | Switch provider (see [the list](#ai-providers-and-models)), or `auto`; `ait use` alone lists them |
| `ait status` | Show the daemon, provider and model |
| `ait models` | Find the fastest model that answers on the current provider, and use it from now on |
| `ait suggest on` / `history` / `off` | SI + history suggestions, history only, or none (zsh) |
| `ait explain <cmd>` | Explain without the key binding |
| `ait` | A menu of everything below |
| `ait me` | What Shelldon has learned about how you use the terminal |
| `ait forget` | Delete what it learned |
| `ait here` | What this project is, its state, and what you could do next |
| `ait why` | Same as `why`, if another `why` command already exists |
| `ait start` / `stop` / `restart` | Manage the background daemon (it starts automatically) |
| `ait log` | Show the daemon log |
| `ait doctor` | Check the setup: shell, startup files, PATH, API key, daemon |
| `ait update` | Update to the latest version and restart |

## AI providers and models

Shelldon works with **17 providers**: cloud APIs with your own key, and model servers running on your own Mac. Set up as many as you like and switch with `ait use <name>`.

### Cloud (your key)

| `ait use` | Provider | Get a key | Cost | Good for |
|---|---|---|---|---|
| `anthropic` | Anthropic (Claude) | [console.anthropic.com](https://console.anthropic.com) (`sk-ant-…`) | Pay per use | The most reliable, highest-quality answers |
| `openrouter` | OpenRouter | [openrouter.ai/keys](https://openrouter.ai/keys) (`sk-or-…`) | Many free models | One key for hundreds of models |
| `groq` | Groq | [console.groq.com/keys](https://console.groq.com/keys) (`gsk_…`) | Free tier | **Extremely fast** answers |
| `cerebras` | Cerebras | [cloud.cerebras.ai](https://cloud.cerebras.ai) (`csk-…`) | Free tier | **Extremely fast** answers |
| `gemini` | Google Gemini | [aistudio.google.com/apikey](https://aistudio.google.com/apikey) (`AIza…`) | Free tier | Strong free models |
| `together` | Together AI | [api.together.ai](https://api.together.ai/settings/api-keys) | Pay per use | Big open models (70B+) |
| `fireworks` | Fireworks AI | [fireworks.ai](https://fireworks.ai/account/api-keys) (`fw_…`) | Pay per use | Fast open models |
| `nvidia` | NVIDIA | [build.nvidia.com](https://build.nvidia.com) (`nvapi-…`) | Free tier | Free models (busy at peak times) |

Save a key with `ait key` and paste it: the provider is detected from the key's prefix. Together keys have no prefix, so use `ait key together`. Keys go into the macOS Keychain (services `ai-terminal-<provider>`, `ai-terminal` for Anthropic), never into a file. Environment variables work too and take priority: `ANTHROPIC_API_KEY`, `OPENROUTER_API_KEY`, `GROQ_API_KEY`, `CEREBRAS_API_KEY`, `GEMINI_API_KEY`, `TOGETHER_API_KEY`, `FIREWORKS_API_KEY`, `NVIDIA_API_KEY`.

### Local (no key, nothing leaves your Mac)

| `ait use` | Runtime | Start it | Port |
|---|---|---|---|
| `ollama` | [Ollama](https://ollama.com) | `brew install ollama && brew services start ollama`, then `ollama pull llama3.2:3b` | 11434 |
| `lmstudio` | [LM Studio](https://lmstudio.ai) | Download a model (MLX ones are fastest on Apple Silicon), then *Developer → Start server* | 1234 |
| `mlx` | [mlx-lm](https://github.com/ml-explore/mlx-lm) | `pip install mlx-lm`, then `mlx_lm.server --model mlx-community/Llama-3.2-3B-Instruct-4bit` | 8080 |
| `llamacpp` | [llama.cpp](https://github.com/ggml-org/llama.cpp) | `brew install llama.cpp`, then `llama-server -m model.gguf --port 8080` | 8080 |
| `llamafile` | [llamafile](https://github.com/Mozilla-Ocho/llamafile) | Download a `.llamafile`, `chmod +x` it and run it | 8080 |
| `localai` | [LocalAI](https://localai.io) | Run LocalAI and install a model from its gallery | 8080 |
| `jan` | [Jan](https://jan.ai) | *Settings → Local API Server → Start server* | 1337 |
| `gpt4all` | [GPT4All](https://gpt4all.io) | *Settings → Enable Local API Server* | 4891 |
| `exo` | [exo](https://github.com/exo-explore/exo) | Run `exo` on two or more Macs: they pool memory to run models too big for one | 52415 |

Each server can live elsewhere, e.g. one strong machine serving a whole classroom: set `AIT_<NAME>_URL`, such as `AIT_OLLAMA_URL=http://lab-pc:11434`. If a server needs a key, set `AIT_<NAME>_API_KEY` (e.g. `AIT_JAN_API_KEY`).

**Not supported: AirLLM.** It runs huge models on little memory by loading them from disk one layer at a time, so an answer takes minutes. That suits overnight batch jobs, not a terminal; it also has no server API to connect to. For bigger models than your Mac holds, use exo across several Macs, or a cloud provider.

### Which provider is used

`ait use <name>` remembers your choice (`AIT_PROVIDER` overrides it). With `ait use auto` (the default), it's the first available of: an Anthropic, OpenRouter, Groq, Cerebras, Gemini, Together, Fireworks or NVIDIA key, then a running Ollama, LM Studio, Jan, GPT4All, exo or port-8080 server.

### Picking a model

Run `ait models` with any provider. Shelldon asks it which models you can use, tries the likeliest (small and fast first; on OpenRouter, free ones first), keeps the fastest that answers and remembers the others as backups. If a model is busy, rate limited or missing, the next one takes over automatically.

To choose a model yourself, set `AIT_<NAME>_MODEL` (and optionally `AIT_<NAME>_SUGGEST_MODEL` for suggestions), e.g. `AIT_GROQ_MODEL=llama-3.3-70b-versatile`. Anthropic uses `AIT_EXPLAIN_MODEL` / `AIT_SUGGEST_MODEL` (defaults `claude-sonnet-5-5` / `claude-haiku-5-5`), and NVIDIA `AIT_NVIDIA_EXPLAIN_MODEL`. After changing a variable, run `ait restart`.

### Which should I use?

| You want | Use |
|---|---|
| Free, private, offline (classrooms, travel) | `ollama`, or `lmstudio` with an MLX model for extra speed |
| The fastest answers | `groq` or `cerebras` |
| The best answers | `anthropic` |
| Many models, one key | `openrouter` |
| A model too big for your Mac | `exo` across several Macs, or `together` / `openrouter` |

**Speeding up Ollama:** pick a model that fits your RAM (8 GB: `llama3.2:3b`; 16 GB: `qwen2.5-coder:7b`), and keep it loaded with `launchctl setenv OLLAMA_KEEP_ALIVE 24h` and `launchctl setenv OLLAMA_FLASH_ATTENTION 1`, then restart Ollama.

## Configuration

Add any of these above the `source` line in `~/.zshrc` or `~/.bashrc`:

| Variable | Default | Meaning |
|---|---|---|
| `AIT_CONFIRM` | `risky` | `all` asks before running every SI-written command |
| `AIT_WHY_SCREEN` | `1` | `0` stops `why` reading the terminal screen |
| `AIT_SUGGEST` | `1` | `0` turns ghost suggestions off (zsh) |
| `AIT_AI_SUGGEST` | `1` | `0` keeps suggestions to your history only (zsh) |
| `AIT_LEARN` | `1` | `0` stops learning from the commands you run (zsh) |
| `AIT_MENU` | `1` | `0` leaves `Tab` alone on an empty prompt (zsh) |
| `AIT_TAB_ACCEPT` | `0` | `1` makes `Tab` accept a grey suggestion (zsh) |
| `AIT_NEXT` | `1` | `0` stops predicting the next command on an empty prompt (zsh) |
| `AIT_PROJECT_HINT` | `1` | `0` hides the line shown when you enter a project (zsh) |
| `AIT_SUGGEST_DELAY` | `0.8` | Seconds of pause before asking the SI (zsh) |
| `AIT_SUGGEST_STYLE` | `fg=8` | How ghost text is drawn, e.g. `fg=240` for fainter (zsh) |
| `AIT_EXPLAIN_KEY` | `^E` (zsh), `\C-e` (bash) | Key binding for explain |
| `AIT_PROVIDER` | unset | Force a provider by name, e.g. `groq` or `ollama` (overrides `ait use`) |
| `AIT_TIMEOUT` | `60` | Seconds to wait for an answer |
| `NO_COLOR` | unset | `1` for output without colour |

Model variables are in [AI providers and models](#ai-providers-and-models).

## How good is it?

[The benchmark](examples/bench/main.rs) gives Shelldon 40 plain-English requests, runs each command in a sandbox and checks the result, three times each. The same model, asked directly, gets the same requests:

| | Shelldon | Model alone |
|---|:-:|:-:|
| `qwen2.5-coder:7b`: 24 tasks used to tune the prompt | **71/72** | 61/72 |
| `qwen2.5-coder:7b`: 16 tasks kept unseen | 42/48 | **44/48** |
| `llama3.2:3b`: 24 tasks used to tune the prompt | **51/72** | 49/72 |
| `llama3.2:3b`: 16 tasks kept unseen | **35/48** | 24/48 |
| Destructive commands that asked first, both models | 42/42 | no check |

Small models still get simple things wrong, so read a command before you trust it. The tasks were written by this project and are simple file jobs. Shelldon hasn't been compared with Warp, GitHub Copilot CLI or other tools yet; `--tool` lets you add any that prints a command.

## Privacy & safety

- **What's sent:** only the line you're working on, plus a short context (macOS version, current folder, git branch, and the kind of project, e.g. "Next.js project (pnpm)"). `# requests` also include the project's usual commands, such as `pnpm run dev`. When you type `why`, also the failed command, its exit status and the last 60 lines of its output.
- **Redacted first:** API keys, tokens, private keys, `PASSWORD=…`/`SECRET=…`-style variables and `user:pass@` URLs become `[REDACTED]`; lines containing them never get suggestions.
- **File names stay on your Mac:** suggestions from the SI use the names of files and git branches here only when the model runs on this Mac. Cloud providers and other machines never get that list.
- **Habits stay on your Mac too:** a model running on this Mac sees up to eight commands you use often; cloud providers never do. They're kept in `~/.cache/ai-terminal/habits.json`, readable only by you.
- **Never sent to a cloud provider:** your shell history and the contents of your files.
- **Fully local option:** with Ollama, nothing leaves your Mac at all.
- **Risky commands ask first:** the check runs on your Mac and the SI can't skip it. It's a list of patterns, though, not a guarantee: a harmful command it doesn't recognise runs straight away. Set `AIT_CONFIRM=all` to be asked before every command.
- **Keys:** stored in the macOS Keychain. Cached answers live in `~/.cache/ai-terminal/`.

See [SECURITY.md](SECURITY.md) for details and how to report a vulnerability.

## Architecture

```mermaid
flowchart LR
    subgraph shell["Your terminal (Terminal.app / iTerm2 / tmux)"]
        direction TB
        zsh["<b>zsh plugin</b><br/>plugin/zsh<br/>key bindings · ghost text<br/>why · # requests"]
        bash["<b>bash plugin</b><br/>plugin/bash<br/>PROMPT_COMMAND · bind -x<br/>why · # requests"]
        ait["<b>ait</b><br/>commands · menus<br/>client for bash"]
        bash --> ait
    end

    subgraph daemon["ait daemon (Rust)"]
        direction TB
        server["daemon<br/>socket + request router"]
        here["complete · predict<br/>project · habits<br/>(this Mac only, no AI)"]
        ask["ask<br/>explain · generate<br/>suggest · why"]
        guard["privacy + risk<br/>redaction · local risk check"]
        store[("storage<br/>~/.cache/ai-terminal")]
        llm["llm<br/>provider + model choice<br/>live catalog · busy-model fallback"]
        server --> here
        server --> ask --> llm
        ask --- guard
        here --- store
        ask --- store
    end

    keychain[("macOS Keychain<br/>API keys")]
    cloud["Cloud APIs (your key)<br/>Anthropic · OpenRouter<br/>Groq · Cerebras · Gemini<br/>Together · Fireworks · NVIDIA"]
    local["Local servers on your Mac<br/>Ollama · LM Studio · mlx-lm<br/>llama.cpp · llamafile · LocalAI<br/>Jan · GPT4All · exo"]

    zsh -- "Unix socket<br/>~/.ai-terminal.sock (600)" --> server
    ait -- "Unix socket" --> server
    llm --> keychain
    llm -- HTTPS --> cloud
    llm -- "localhost, nothing leaves your Mac" --> local
```

**What happens when you type `# make a folder` and press Return:**

```mermaid
sequenceDiagram
    participant U as You
    participant P as Shell plugin
    participant D as ait daemon
    participant M as Model (cloud or Ollama)
    U->>P: # make a folder ⏎
    P->>D: generate · cwd · request (Unix socket)
    D->>D: redact secrets, add context (OS, folder, git branch)
    D->>M: prompt (HTTPS)
    M-->>D: COMMAND + RISK
    D->>D: local risk check (can't be overridden)
    D-->>P: command + risk
    alt safe
        P->>U: runs it at once
    else risky
        P->>U: ⚠︎ Run it? y/n
    end
```

The plugin never blocks your typing: requests go to a small local daemon over a private Unix socket, and answers come back asynchronously. The daemon keeps API connections warm, caches answers, and cancels suggestion requests you've typed past.

## Roadmap

- [x] Explain commands (`Ctrl+E`)
- [x] Plain-English → command with a risk check
- [x] Suggestions as you type
- [x] `why`: explain the last failed command
- [x] bash support
- [ ] Homebrew install (`brew install shelldon`)
- [x] Local models via Ollama, fully offline
- [x] OpenRouter: hundreds of models with one key
- [x] 17 providers: Groq, Cerebras, Gemini, Together, Fireworks, LM Studio, mlx-lm, llama.cpp, llamafile, LocalAI, Jan, GPT4All, exo

Ideas and votes welcome in [Issues](https://github.com/thejunghare/shelldon/issues).

## Contributing

Pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for the layout, tests and guidelines. If Shelldon helps you or your students, a ⭐ helps other people find it.

## Support the project

Shelldon is free and always will be. If it saves you time, you can buy me a coffee ☕. It keeps the late-night commits going.

<a href="https://www.buymeacoffee.com/thejunghare"><img src="https://img.shields.io/badge/Buy%20me%20a%20coffee-FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=black" alt="Buy me a coffee"></a>

## License

[MIT](LICENSE) © Prasad Junghare

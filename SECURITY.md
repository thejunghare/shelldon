# Security

Shelldon sits inside your shell, so it is built to be careful:

- **Your API key** is stored in the macOS Keychain, never in a file or in your shell history.
- **Secrets are redacted** (API keys, tokens, private keys, `PASSWORD=…`/`SECRET=…`-style variables, `user:pass@` URLs) before anything is sent to a model provider, and lines containing one never get SI suggestions.
- **Fully local option.** With Ollama (`ait use ollama`), requests go to `localhost` only and nothing leaves your Mac.
- **Shell history and habits are never sent to a cloud provider.** What Shelldon learns (commands that worked, where, and in what order) is kept in `~/.cache/ai-terminal/habits.json` (mode 600), without lines holding secrets. A model running on this Mac sees up to eight commands you use often. `ait forget` deletes it; `AIT_LEARN=0` turns it off.
- **Reading a project happens on your Mac.** Only its kind (e.g. "Next.js project") and usual commands are part of what a provider sees; README and `package.json` text is not. Names found in a project (branches, scripts) are only offered when they can't smuggle in another command.
- **File and branch names** are listed for suggestions only to a model running on this Mac, never to a cloud provider or another machine.
- **Command output is only sent when you type `why`**: the last 60 lines of the failed command's output, redacted like everything else. Set `AIT_WHY_SCREEN=0` to stop `why` reading the screen.
- **Commands recognised as risky ask first.** Commands the SI writes from a plain-English request that delete (also inside loops, `xargs` or `find -exec`), overwrite, discard git work, use `sudo`, run `eval`, change permissions recursively, stop processes or run downloaded scripts always ask `y/n` first, and a risky fix from `why` is shown but never put on your prompt. Risky commands from the SI are never shown as suggestions either. This check runs locally and does not depend on the SI. It is a list of patterns, so it can miss a harmful command written in a way it doesn't know; please report any you find.
- The daemon listens on a Unix socket only you can access (`~/.ai-terminal.sock`, mode 600).

## Reporting a vulnerability

Please **don't open a public issue** for security problems. Use GitHub's
[private vulnerability reporting](https://github.com/thejunghare/shelldon/security/advisories/new)
instead, and include steps to reproduce. You'll get a reply as soon as possible.

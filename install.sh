#!/usr/bin/env bash
# Installs Shelldon: builds the program and loads the plugin in zsh and bash.
# `ait update` runs it again with --quiet.
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
QUIET=0
[[ ${1:-} == --quiet ]] && QUIET=1

# Prints where cargo is. Rust's own installer and Homebrew don't always put it on the PATH.
find_cargo() {
  local place
  for place in "$(command -v cargo || true)" "${CARGO_HOME:-$HOME/.cargo}/bin/cargo" \
               /opt/homebrew/opt/rustup/bin/cargo /usr/local/opt/rustup/bin/cargo; do
    if [[ -n $place ]] && "$place" --version >/dev/null 2>&1; then
      echo "$place"
      return
    fi
  done
  return 1
}

build() {
  local cargo
  if ! cargo=$(find_cargo); then
    echo "Shelldon is written in Rust and needs it once, to build itself." >&2
    echo "Install it from https://rustup.rs (or: brew install rust), then run this again:" >&2
    echo "  $ROOT/install.sh" >&2
    exit 1
  fi
  echo "→ Building Shelldon (about a minute the first time)"
  # cargo starts its helpers by name, so its own folder must be on the PATH.
  PATH=$(dirname "$cargo"):$PATH "$cargo" build --release --locked --quiet \
    --manifest-path "$ROOT/Cargo.toml" --target-dir "$ROOT/target"
}

# add_line <file> <line>: adds a line to a startup file, once.
add_line() {
  local file=$1 line=$2 name=${1/#"$HOME"/\~}
  grep -qF "$line" "$file" 2>/dev/null && return
  if [[ -e $file && ! -w $file ]]; then       # e.g. a profile an installer made with sudo
    echo "⚠︎ Can't add Shelldon to $name: it's owned by $(stat -f %Su "$file")."
    echo "  Fix: sudo chown $USER \"$file\"   then run this installer again."
    return
  fi
  echo "→ Adding Shelldon to $name"
  printf '\n# Shelldon\n%s\n' "$line" >>"$file"
}

# Prints the file login bash (Terminal.app) reads: the first of these that exists. A new
# ~/.bash_profile must never hide an existing ~/.profile.
bash_profile() {
  local file
  for file in "$HOME/.bash_profile" "$HOME/.bash_login" "$HOME/.profile"; do
    if [[ -f $file ]]; then
      echo "$file"
      return
    fi
  done
  echo "$HOME/.bash_profile"
}

load_plugins() {
  local for_bash="source \"$ROOT/plugin/ai-terminal.bash\""
  add_line "$HOME/.zshrc" "source \"$ROOT/plugin/ai-terminal.zsh\""
  add_line "$HOME/.bashrc" "$for_bash"        # bash that isn't a login shell
  add_line "$(bash_profile)" "[ -n \"\$BASH_VERSION\" ] && $for_bash"
}

# Makes `ait` a real command, so it works in any shell and before the plugin loads
# (`ait doctor` explains why it didn't).
link_command() {
  local file line
  mkdir -p "$HOME/.local/bin"
  ln -sf "$ROOT/bin/ait" "$HOME/.local/bin/ait"
  case ":$PATH:" in *":$HOME/.local/bin:"*) return ;; esac
  # shellcheck disable=SC2016  # the startup file expands it
  line='case ":$PATH:" in *":$HOME/.local/bin:"*) ;; *) export PATH="$HOME/.local/bin:$PATH" ;; esac'
  for file in "$HOME/.zshrc" "$HOME/.bashrc" "$(bash_profile)"; do
    add_line "$file" "$line"
  done
}

say_what_next() {
  cat <<'EOF'

Done. This is a one-time setup: every new terminal tab loads Shelldon by itself.
Later, to get new versions: ait update     If something seems off: ait doctor

Next:
  1. Open a new terminal tab
  2. Run: ait key        # paste a key (Anthropic, OpenRouter, Groq, …); saved in Keychain
     or:  ait use        # pick a model server on this Mac, such as Ollama
  3. Type: # make a new folder here      (then Return)
EOF
  if [[ $(ps -o comm= -p "$PPID" 2>/dev/null) == *bash ]]; then
    echo
    echo "You're in bash: plain-English requests, why and ait all work. Suggestions as you"
    echo "type need zsh, and Ctrl+E / Ctrl+G need bash 4+ (brew install bash)."
  fi
}

build
load_plugins
link_command
(( QUIET )) || say_what_next

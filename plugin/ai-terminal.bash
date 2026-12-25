# Shelldon (Intelligence in Terminal) for bash: SI help inside your normal bash prompt.
#
#   # ...    type a request in plain English after #, press Return: the SI writes the
#            command. Safe ones run straight away; risky ones ask "Run it? y/n" first.
#   why      after a command fails: explains why. Press ↑ for the likely fix.
#            Also takes output from a pipe:  make 2>&1 | why
#   Ctrl+E   (bash 4+) explain the typed command; the first press still jumps to end of line
#   Ctrl+G   (bash 4+) turn the typed line into a command, without running it
#   ait      everything else; run it alone for a menu
#
# Works with the bash 3.2 that ships with macOS; the key bindings need bash 4+
# (brew install bash). Ghost suggestions need zsh: readline can't draw them.
#
# This file only loads the parts in plugin/bash. Settings: plugin/bash/settings.bash.

# Must stay POSIX so other shells can parse it: bail out before any bash-only syntax.
if [ -z "$BASH_VERSION" ]; then
  echo "shelldon: ai-terminal.bash is for bash. In zsh, source ai-terminal.zsh instead." >&2
  return 1 2>/dev/null || exit 1
fi
case $- in *i*) ;; *) return 0 ;; esac          # interactive shells only

AIT_ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

for _ait_part in settings client output generate why prompt command; do
  source "$AIT_ROOT/plugin/bash/$_ait_part.bash"
done
unset _ait_part
if [ "${BASH_VERSINFO[0]}" -ge 4 ]; then        # keys need READLINE_LINE
  source "$AIT_ROOT/plugin/bash/keys.bash"
fi

# Start the daemon, or replace one from an older build, so `ait restart` is never needed.
# In the background, so opening a shell never waits for it.
[ -x "$AIT_BIN" ] && ( _ait_program refresh </dev/null >/dev/null 2>&1 & )

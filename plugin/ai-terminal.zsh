# Shelldon (Intelligence in Terminal): SI help inside your normal zsh prompt.
#
#   typing   grey "ghost" suggestion after the cursor: from your history or from what's
#            here (branches, files, scripts) instantly, from the SI after a short pause.
#            → or End accepts it, Option+→ accepts one word. On an empty prompt it's
#            the likely next command, from the project you're in and what you just ran.
#   Tab      on an empty prompt: a menu of commands you might want. Ctrl+O searches it.
#   Ctrl+E   on a typed command: explain it (first press still jumps to end of line).
#            You can keep typing while it works; the answer prints above the prompt.
#   # ...    type a request in plain English after #, press Return: the SI writes the
#            command. Safe ones run straight away; risky ones ask "Run it? y/n" first.
#            Ctrl+G does the same for any line without the #.
#   why      after a command fails: explains why, and puts the likely fix on the prompt.
#            Also takes output from a pipe:  make 2>&1 | why
#   ait      everything else; run it alone for a menu
#
# This file only loads the parts in plugin/zsh. Settings: plugin/zsh/settings.zsh.

# Must stay POSIX so bash can parse it: bail out before any zsh-only syntax.
if [ -z "$ZSH_VERSION" ]; then
  echo "shelldon: needs zsh, but this shell isn't zsh. Run 'zsh' first." >&2
  return 1 2>/dev/null || exit 1
fi

typeset -g AIT_ROOT=${${(%):-%x}:A:h:h}

zmodload zsh/net/socket 2>/dev/null || {
  print -u2 "shelldon: zsh/net/socket unavailable"
  return 1
}
zmodload zsh/parameter zsh/datetime 2>/dev/null

for _ait_part in settings client output ghost history suggest next explain generate \
                 accept menu why command bindings; do
  source $AIT_ROOT/plugin/zsh/$_ait_part.zsh
done
unset _ait_part

# Start the daemon, or replace one from an older build, so `ait restart` is never needed.
# In the background, so opening a shell never waits for it.
[[ -x $AIT_BIN ]] && ( _ait_program refresh >/dev/null 2>&1 </dev/null ) &!

# Explaining the last failed command, from its output on the screen or from a pipe.

_ait_last_cmd= _ait_last_status=0

# Prints the end of this terminal's scrollback; fails where it can't be read.
_ait_screen() {
  [ "$AIT_WHY_SCREEN" = 1 ] || return 1
  local app= text
  case $TERM_PROGRAM in
    tmux)           text=$(tmux capture-pane -p -J -S -300 2>/dev/null) ;;
    Apple_Terminal) app='tell application "Terminal" to get history of selected tab of front window' ;;
    iTerm.app)      app='tell application "iTerm2" to get contents of current session of current window' ;;
    *)              return 1 ;;
  esac
  [ -n "$app" ] && text=$(osascript -e "$app" 2>/dev/null)
  [ -n "$text" ] || return 1
  printf '%s' "$text" | tail -c 20000
}

_ait_why() {
  local command= st=$_ait_last_status from=none output= reply started=$EPOCHREALTIME
  if [ ! -t 0 ]; then                       # some-command 2>&1 | why
    read -r _ command <<<"$(HISTTIMEFORMAT= builtin history 1)"
  fi
  case $command in
    *\|*) command=${command%|*} st='?' from=pipe
          output=$(tail -c 20000) ;;
    *)    command=$_ait_last_cmd
          output=$(_ait_screen) && from=screen ;;
  esac
  command=${command%"${command##*[![:space:]]}"}     # drop trailing spaces
  if [ -z "${command//[[:space:]]/}" ]; then
    echo "Nothing to explain yet. Run a command first, then: why"
    return 1
  fi

  _ait_status "Looking into it…"
  if ! reply=$(printf '%s\037%s\037%s\037%s' "$st" "$command" "$from" "$output" \
               | _ait_call "why:$(_ait_columns)"); then
    _ait_clear_status
    _ait_warn "$reply"
    return 1
  fi
  _ait_clear_status
  _ait_show_diagnosis "$reply" "$(_ait_took "$started")"
}

# _ait_show_diagnosis <reply> <time>: prints the answer and keeps its fix for ↑. `why` runs
# in a subshell when piped, so the fix reaches the next prompt through a file.
_ait_show_diagnosis() {
  local note=$2
  printf '\n%s\n\n' "${1%%$'\x1e'*}"
  case $1 in
    *$'\x1e'*) printf '%s' "${1#*$'\x1e'}" >"$AIT_SOCK.fix"
               note="Press ↑ for the first fix.  $note" ;;
  esac
  _ait_dim "$note"
  echo
}

# `why` unless something else already has the name; `ait why` always works.
if ! alias why >/dev/null 2>&1 && ! type -P why >/dev/null; then
  why() { _ait_why; }
fi

# Ctrl+E and Ctrl+G, for bash 4 and later.

# The first press goes to the end of the line, as usual; the next one explains.
_ait_explain_line() {
  if [ -z "${READLINE_LINE//[[:space:]]/}" ] || [ "$READLINE_POINT" -lt "${#READLINE_LINE}" ]; then
    READLINE_POINT=${#READLINE_LINE}
    return
  fi
  local out
  if out=$(printf '%s' "$READLINE_LINE" | _ait_call "explain:$(_ait_columns)"); then
    printf '\n%s\n\n' "$out"
  else
    _ait_warn "$out"
  fi
}

_ait_generate_line() {
  local request=${READLINE_LINE#"${READLINE_LINE%%[![:space:]#]*}"} out
  if [ -z "$request" ]; then
    _ait_dim "Type what you want, then Ctrl+G. For example: make a new folder here"
    return
  fi
  if ! out=$(printf '%s' "$request" | _ait_call generate); then
    _ait_warn "$out"
    return
  fi
  READLINE_LINE=${out%%$'\n'*}
  READLINE_POINT=${#READLINE_LINE}
  case $out in *$'\n'?*) _ait_warn "⚠︎ ${out#*$'\n'}" ;; esac
}

bind -x "\"$AIT_EXPLAIN_KEY\": _ait_explain_line"
bind -x '"\C-g": _ait_generate_line'

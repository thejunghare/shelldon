# Explaining the typed command (Ctrl+E), while you can keep typing.

typeset -g _ait_explain_fd=0 _ait_explain_t0=0

# The first press goes to the end of the line, as usual; the next one explains.
_ait_explain() {
  if [[ -z ${BUFFER//[[:space:]]/} || $CURSOR -lt ${#BUFFER} ]]; then
    zle end-of-line
    return
  fi
  if (( _ait_explain_fd )); then              # a newer request replaces the pending one
    zle -F $_ait_explain_fd 2>/dev/null
    exec {_ait_explain_fd}<&-
    _ait_explain_fd=0
  fi
  if ! _ait_send "explain:${COLUMNS:-80}" "$BUFFER" start; then
    zle -M "Can't reach Shelldon. Try: ait restart"
    return
  fi
  _ait_explain_fd=$REPLY
  _ait_explain_t0=$EPOCHREALTIME
  zle -F -w $_ait_explain_fd _ait_explain_ready
  zle -M "Explaining…"
}

_ait_explain_ready() {
  _ait_receive $1
  local answer=$REPLY
  _ait_explain_fd=0
  zle -M ""
  if [[ -z $answer || $answer == ERR:* ]]; then
    answer=${${answer#ERR: }:-No answer. The daemon may have restarted.}
    _ait_print_above $'\n  \e[33m'"$answer"$'\e[0m\n'
    return
  fi
  _ait_elapsed $_ait_explain_t0
  _ait_print_above $'\n'"$answer"$'\n\n  \e[2m'"$REPLY"$'\e[0m\n'
}

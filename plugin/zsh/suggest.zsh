# Suggestions while you type: from history at once, then from what's in this folder, then,
# after a pause, from the SI. Each step only happens when the one before found nothing.

typeset -g _ait_suggest_for=                          # the line a suggestion is wanted for
typeset -g _ait_local_fd=0 _ait_timer_fd=0 _ait_suggest_fd=0 _ait_next_fd=0

_ait_cancel_suggest() {
  local fd
  for fd in $_ait_local_fd $_ait_timer_fd $_ait_suggest_fd $_ait_next_fd; do
    (( fd )) || continue
    zle -F $fd 2>/dev/null
    exec {fd}<&-
  done
  _ait_local_fd=0 _ait_timer_fd=0 _ait_suggest_fd=0 _ait_next_fd=0
}

# The SI is only asked to finish a real command's arguments, not prose or half a name.
_ait_worth_asking() {
  setopt localoptions extendedglob
  (( AIT_AI_SUGGEST && ${#BUFFER} >= 3 )) || return 1
  local -a words=(${(z)BUFFER})
  [[ $BUFFER == [[:space:]]#[^[:space:]]##[[:space:]]* && $words[1] != \#* ]] || return 1
  whence -- ${(Q)words[1]} >/dev/null
}

# Whether the line is still the one a suggestion was asked for.
_ait_still_wanted() {
  [[ $BUFFER == "$_ait_suggest_for" && $CURSOR -eq ${#BUFFER} && -z $_ait_ghost ]]
}

_ait_on_redraw() {
  (( AIT_SUGGEST )) || return
  [[ $BUFFER == "$_ait_seen" ]] && return
  local before=$_ait_seen full=$_ait_seen$_ait_ghost
  _ait_seen=$BUFFER
  _ait_cancel_suggest

  # Typed the next characters of the ghost: keep showing the rest of it.
  if [[ -n $_ait_ghost && $BUFFER == "$before"* && $full == "$BUFFER"?* ]]; then
    _ait_show_ghost "${full#"$BUFFER"}"
    return
  fi
  _ait_hide_ghost
  [[ $CURSOR -eq ${#BUFFER} && -n ${BUFFER//[[:space:]]/} ]] || return

  if _ait_history_suffix "$BUFFER"; then
    _ait_show_ghost "$REPLY"
  elif _ait_worth_asking; then
    _ait_suggest_for=$BUFFER
    _ait_send complete "$BUFFER" || return       # instant, and stays on this Mac
    _ait_local_fd=$REPLY
    zle -F -w $_ait_local_fd _ait_local_ready
  fi
}

_ait_local_ready() {
  _ait_receive $1
  _ait_local_fd=0
  _ait_still_wanted || return
  if [[ -n $REPLY && $REPLY != ERR:* ]]; then
    _ait_show_ghost "${REPLY%%$'\n'*}"
    zle -R
    return
  fi
  exec {_ait_timer_fd}< <(sleep $AIT_SUGGEST_DELAY; print .)   # a pause in typing, then ask
  zle -F -w $_ait_timer_fd _ait_timer_fired
}

_ait_timer_fired() {
  _ait_receive $1
  _ait_timer_fd=0
  _ait_still_wanted || return
  _ait_send suggest "$BUFFER" || return          # never block typing to start the daemon
  _ait_suggest_fd=$REPLY
  zle -F -w $_ait_suggest_fd _ait_suggest_ready
}

_ait_suggest_ready() {
  _ait_receive $1
  _ait_suggest_fd=0
  [[ -n $REPLY && $REPLY != ERR:* ]] || return
  _ait_still_wanted || return
  _ait_show_ghost "${REPLY%%$'\n'*}"
  zle -R
}

# Plain English to a command: "# request" and Return, or Ctrl+G. The SI's command replaces
# the line. Safe ones run at once; risky ones (all of them with AIT_CONFIRM=all) wait for
# y. Questions back from the SI never run. This waits in place, because you just pressed
# Return and want the result; Ctrl+C or Esc cancels.

_ait_generate_widget() {
  if [[ -z ${BUFFER//[[:space:]]/} ]]; then
    zle -M "Type what you want, then Ctrl+G. For example: make a new folder here"
    return
  fi
  _ait_generate
}

_ait_generate() {
  local started=$EPOCHREALTIME
  _ait_cancel_suggest
  _ait_hide_ghost
  if ! _ait_send generate "$BUFFER" start; then
    zle -M "Can't reach Shelldon. Try: ait restart"
    return
  fi
  zle -M "Thinking…"
  zle -R
  if ! _ait_await $REPLY $started; then
    zle -M "$REPLY"
    return
  fi
  local command=${REPLY%%$'\n'*} risk=
  [[ $REPLY == *$'\n'* ]] && risk=${REPLY#*$'\n'}
  _ait_elapsed $started
  _ait_offer "$command" "$risk" "$REPLY"
}

# _ait_await <fd> <started>: waits for the whole reply. REPLY is the reply, or, on failure,
# what to tell you.
_ait_await() {
  local fd=$1 key first= rest= cancelled=0
  setopt localoptions localtraps
  trap 'cancelled=1' INT                      # Ctrl+C arrives as a signal, not a key
  until IFS= read -r -k 1 -t 0.1 -u $fd first; do
    if (( cancelled )) || { read -k 1 -t 0 key && [[ $key == $'\e' ]] }; then
      REPLY="Cancelled."
    elif (( EPOCHREALTIME - $2 > AIT_TIMEOUT )); then
      REPLY="No answer after ${AIT_TIMEOUT}s. Try again."
    else
      continue
    fi
    exec {fd}<&-
    return 1
  done
  IFS= read -r -d '' -u $fd rest
  exec {fd}<&-
  REPLY=$first$rest
  [[ -n $REPLY && $REPLY != ERR:* ]] && return
  REPLY=${${REPLY#ERR: }:-No answer. Try again.}
  return 1
}

# _ait_offer <command> <risk> <time>: puts the command on the line, and runs it if it may.
_ait_offer() {
  local command=$1 risk=$2 took=$3 key
  if [[ $command == \#* ]]; then              # the SI is asking for more detail
    _ait_set_line "$command"
    zle -M "Needs more detail. Edit the line and press Return.  $took"
    return
  fi
  if [[ -z $risk && $AIT_CONFIRM != all ]]; then
    zle -M ""
    _ait_print_above $'  \e[2m'"SI · $took"$'\e[0m'   # the request is still on the line here,
    _ait_set_line "$command"                          # so it stays visible above
    _ait_run_line
    return
  fi
  _ait_set_line "$command"
  zle -M "${risk:+⚠︎ $risk }Run it? y/n  $took"
  zle -R
  read -k 1 key
  if [[ $key == [yY] ]]; then
    zle -M ""
    _ait_run_line
  else
    zle -M "Not run. Edit it, or press Return to run it."
  fi
}

_ait_set_line() {
  BUFFER=$1
  CURSOR=${#BUFFER}
  _ait_seen=$BUFFER                           # no ghost over this
}

_ait_run_line() {
  _ait_cancel_suggest
  _ait_hide_ghost                             # don't leave grey text in the scrollback
  zle .accept-line
}

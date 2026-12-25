# Plain English to a command. Safe ones run at once; risky ones (all of them with
# AIT_CONFIRM=all) wait for y. Questions back from the SI never run.

# Names start with _ait_ because the command that runs at the end can see them.
_ait_ask() {
  local _ait_out _ait_c _ait_risk= _ait_t0=$EPOCHREALTIME
  _ait_status "Thinking…"
  if ! _ait_out=$(printf '%s' "$1" | _ait_call generate) || [ -z "$_ait_out" ]; then
    _ait_clear_status
    _ait_warn "${_ait_out:-No answer. Try again.}"
    return
  fi
  _ait_clear_status
  _ait_c=${_ait_out%%$'\n'*}
  case $_ait_out in *$'\n'*) _ait_risk=${_ait_out#*$'\n'} ;; esac
  history -s "$_ait_c"                      # ↑ brings it back to edit or rerun
  case $_ait_c in
    '#'*) _ait_dim "Needs more detail. $_ait_c"; return ;;
  esac
  printf '  \033[2mSI · %s\033[0m  %s\n' "$(_ait_took "$_ait_t0")" "$_ait_c"
  if ! _ait_may_run "$_ait_risk"; then
    _ait_dim "Not run. Press ↑ to edit it."
    return
  fi
  eval "$_ait_c"
  _ait_last_status=$? _ait_last_cmd=$_ait_c
}

# Whether a command with this risk may run; asks when it matters.
_ait_may_run() {
  [ -n "$1" ] || [ "$AIT_CONFIRM" = all ] || return 0
  local key
  [ -n "$1" ] && printf '  \033[33m⚠︎ %s\033[0m ' "$1"
  printf 'Run it? y/n '
  read -r -n 1 key </dev/tty
  echo
  case $key in [yY]) return 0 ;; esac
  return 1
}

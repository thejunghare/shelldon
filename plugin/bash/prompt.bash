# After each command: remembers it for `why`, and runs "# requests".

_ait_history_seen=                    # number of the last history entry handled

# The number and text of the newest history entry in _ait_number and _ait_entry.
_ait_read_history() {
  read -r _ait_number _ait_entry <<<"$(HISTTIMEFORMAT= builtin history 1)"
  _ait_number=${_ait_number%%\*}      # history marks edited entries with *
}

_ait_prompt_command() {
  local _ait_exit=$? _ait_number _ait_entry
  _ait_read_history
  if [ -z "$_ait_history_seen" ]; then      # first prompt: only note where history is,
    _ait_history_seen=${_ait_number:-0}     # never act on a line from an old session
    return $_ait_exit
  fi
  if [ -n "$_ait_number" ] && [ "$_ait_number" != "$_ait_history_seen" ]; then
    case $_ait_entry in
      '#'*[![:space:]#]*) _ait_ask "$_ait_entry" ;;
      why|why\ *|ait|ait\ *|*\|*why*) ;;    # asking about a failure isn't one
      *) _ait_last_cmd=$_ait_entry _ait_last_status=$_ait_exit ;;
    esac
  fi
  if [ -s "$AIT_SOCK.fix" ]; then           # `why` left a fix: ↑ brings it back
    history -s "$(cat "$AIT_SOCK.fix")"
    rm -f "$AIT_SOCK.fix"
  fi
  _ait_read_history
  _ait_history_seen=$_ait_number
  return $_ait_exit                       # later prompt commands still see the status
}

case ";$PROMPT_COMMAND;" in
  *_ait_prompt_command*) ;;
  *) PROMPT_COMMAND="_ait_prompt_command${PROMPT_COMMAND:+; $PROMPT_COMMAND}" ;;   # first, to see $?
esac

# The next command, on an empty prompt. The daemon reads the folder you're in and guesses
# from that, the last command and what you usually run there and after it, which it learns
# as you go. It all stays on this Mac.

typeset -g _ait_ran= _ait_ran_status=0        # the last command
typeset -g _ait_before=                       # the last one that says something about the next
typeset -g _ait_in=$PWD                       # the folder of the last prompt
typeset -gA _ait_introduced=()                # folders whose hint was shown, this session

_ait_line_init() {
  _ait_seen=
  _ait_cancel_suggest
  _ait_hide_ghost
  _ait_ask_next
}

_ait_ask_next() {
  (( AIT_SUGGEST && AIT_AI_SUGGEST )) || return
  local entered=0 ran_in=$_ait_in history_file=
  if [[ $PWD != "$_ait_in" ]]; then
    _ait_in=$PWD entered=1
  fi
  (( AIT_LEARN )) && history_file=${HISTFILE:-$HOME/.zsh_history}
  [[ -n $history_file ]] || (( AIT_NEXT || (entered && AIT_PROJECT_HINT) )) || return

  local -a fields=("$_ait_ran_status" "$_ait_ran" "$VIRTUAL_ENV" $entered
                   "$history_file" "$ran_in" "$_ait_before")
  _ait_send next "${(pj:\x1f:)fields}" || return
  [[ $_ait_ran == (|clear|ls|ll|la|pwd|ls -*|why|ait|ait *) ]] || _ait_before=$_ait_ran
  _ait_next_fd=$REPLY
  zle -F -w $_ait_next_fd _ait_next_ready
}

# The reply is the command, then a line about the project.
_ait_next_ready() {
  _ait_receive $1
  _ait_next_fd=0
  [[ $REPLY == *$'\x1f'* ]] || return
  local next=${REPLY%%$'\x1f'*} about=${REPLY#*$'\x1f'}
  if [[ -n $about && -z ${_ait_introduced[$PWD]} ]] && (( AIT_PROJECT_HINT )); then
    _ait_introduced[$PWD]=1
    _ait_print_above $'  \e[2m'"$about"$'\e[0m'
  fi
  [[ -n $next && -z $BUFFER ]] && (( AIT_NEXT )) || return
  _ait_show_ghost "$next"
  zle -R
}

# Explaining the last failed command. Hooks remember the command and its exit status. The
# shell doesn't keep the output, so `why` reads the end of the terminal's screen
# (Terminal.app, iTerm2, tmux), or takes it from a pipe:  make 2>&1 | why

typeset -g _ait_cmd=                              # the command that is running
typeset -g _ait_last_cmd= _ait_last_status=0      # the last one worth asking about

_ait_preexec() { _ait_cmd=$1 }

_ait_precmd() {
  local st=$?                                     # must stay first
  _ait_ran=$_ait_cmd _ait_ran_status=$st
  [[ -n $_ait_cmd ]] || return 0
  local -a words=(${(z)_ait_cmd})                 # an array: a lone word would index by letter
  if [[ $words[1] != (why|ait) ]]; then
    _ait_last_cmd=$_ait_cmd _ait_last_status=$st
    (( st == 130 )) && st=0                       # Ctrl+C isn't a failure
    _ait_failed[$_ait_cmd]=${st:#0}               # suggestions prefer commands that worked
  fi
  _ait_cmd=
}

# The end of this terminal's scrollback in REPLY; fails where it can't be read.
_ait_screen() {
  (( AIT_WHY_SCREEN )) || return 1
  local app=
  case $TERM_PROGRAM in
    tmux)           REPLY=$(tmux capture-pane -p -J -S -300 2>/dev/null) ;;
    Apple_Terminal) app='tell application "Terminal" to get history of selected tab of front window' ;;
    iTerm.app)      app='tell application "iTerm2" to get contents of current session of current window' ;;
    *)              return 1 ;;
  esac
  [[ -n $app ]] && REPLY=$(osascript -e "$app" 2>/dev/null)
  [[ -n $REPLY ]] || return 1
  (( ${#REPLY} > 20000 )) && REPLY=${REPLY[-20000,-1]}
  return 0
}

_ait_why() {
  setopt localoptions extendedglob
  local command=$_ait_last_cmd st=$_ait_last_status source=none output=
  local reply started=$EPOCHREALTIME
  if [[ ! -t 0 && $_ait_cmd == *\|* ]]; then      # some-command 2>&1 | why
    command=${_ait_cmd%\|*} st='?' source=pipe
    output=$(tail -c 20000)
  elif _ait_screen; then
    source=screen output=$REPLY
  fi
  command=${${command##[[:space:]]#}%%[[:space:]]#}
  if [[ -z $command ]]; then
    print "Nothing to explain yet. Run a command first, then: why"
    return 1
  fi

  print -n $'  \e[2mLooking into it…\e[0m'
  local -a fields=("$st" "$command" $source "$output")
  if ! reply=$(_ait_request "why:${COLUMNS:-80}" "${(pj:\x1f:)fields}"); then
    print -r -- $'\r\e[K  \e[33m'"${reply#ERR: }"$'\e[0m'
    return 1
  fi
  print -n $'\r\e[K'
  _ait_elapsed $started
  _ait_show_diagnosis "$reply" $REPLY
}

# _ait_show_diagnosis <reply> <time>: prints the answer and puts its fix on the prompt.
_ait_show_diagnosis() {
  local text=${1%%$'\x1e'*} fix= note=$2
  if [[ $1 == *$'\x1e'* ]]; then
    fix=${1#*$'\x1e'}
    note="First fix is on your prompt. Return runs it.  $note"
    print -z -- "$fix"
  fi
  print -r -- $'\n'"$text"$'\n\n  \e[2m'"$note"$'\e[0m\n'
}

# `why` unless something else already has the name; `ait why` always works.
(( $+commands[why] || $+aliases[why] )) || why() { _ait_why }

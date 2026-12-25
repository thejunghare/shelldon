# `ait`: only what needs this shell is done here; the rest is the program in src/cli.

ait() {
  if (( ! $# )) && [[ -t 0 && -t 1 ]]; then        # a menu of what it can do
    local choice
    choice=$(_ait_program menu actions) || return 0
    set -- $choice
  fi
  case $1 in
    why)     _ait_why ;;
    suggest) _ait_set_suggest "$2" ;;
    *)       _ait_program "$@" ;;
  esac
}

_ait_set_suggest() {
  case $1 in
    on)      AIT_SUGGEST=1 AIT_AI_SUGGEST=1; print "suggestions on (history + SI)" ;;
    history) AIT_SUGGEST=1 AIT_AI_SUGGEST=0; print "suggestions from history only" ;;
    off)     AIT_SUGGEST=0; print "suggestions off" ;;
    *)       print "usage: ait suggest on|history|off" ;;
  esac
}

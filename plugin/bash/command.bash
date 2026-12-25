# `ait`: only what needs this shell is done here; the rest is the program in src/cli.

ait() {
  if [ $# -eq 0 ] && [ -t 0 ] && [ -t 1 ]; then      # a menu of what it can do
    local choice
    choice=$(_ait_program menu actions) || return 0
    set -- "$choice"
  fi
  case $1 in
    why)     _ait_why ;;
    suggest) echo "Ghost suggestions need zsh: bash's line editor can't draw them." ;;
    *)       _ait_program "$@" ;;
  esac
}

# Talking to the daemon, through the program.

# Runs the program with this shell's settings, exported or not.
_ait_program() {
  if [ ! -x "$AIT_BIN" ]; then
    echo "shelldon: run $AIT_ROOT/install.sh first" >&2
    return 1
  fi
  AIT_SOCK=$AIT_SOCK AIT_TIMEOUT=$AIT_TIMEOUT COLUMNS=$(_ait_columns) "$AIT_BIN" "$@"
}

# _ait_call <type>: payload on stdin; prints the reply; fails on "ERR: ".
_ait_call() { _ait_program request "$1" --start; }

_ait_columns() { echo "${COLUMNS:-$(tput cols 2>/dev/null || echo 80)}"; }

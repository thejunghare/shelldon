# Talking to the daemon. A request is "type\0folder\0payload\0"; the reply is plain text,
# starting with "ERR: " when something went wrong.

# Runs the program with this shell's settings, exported or not.
_ait_program() {
  if [[ ! -x $AIT_BIN ]]; then
    print -u2 "shelldon: run $AIT_ROOT/install.sh first"
    return 1
  fi
  AIT_SOCK=$AIT_SOCK AIT_TIMEOUT=$AIT_TIMEOUT COLUMNS=${COLUMNS:-80} $AIT_BIN "$@"
}

# _ait_send <type> <payload> [start]: sends a request; the socket is left in REPLY.
# With "start", launches the daemon if it isn't running, which takes a moment.
_ait_send() {
  if ! zsocket $AIT_SOCK 2>/dev/null; then
    [[ $3 == start ]] || return 1
    _ait_program start >/dev/null || return 1
    zsocket $AIT_SOCK 2>/dev/null || return 1
  fi
  print -rn -u $REPLY -- "$1"$'\0'"$PWD"$'\0'"$2"$'\0'
}

# _ait_receive <fd>: for `zle -F` handlers; the reply is left in REPLY.
_ait_receive() {
  local fd=$1
  zle -F $fd
  IFS= read -r -d '' -u $fd REPLY
  exec {fd}<&-
}

# _ait_request <type> <payload>: prints the reply; fails on an error.
_ait_request() {
  print -rn -- "$2" | _ait_program request "$1" --start
}

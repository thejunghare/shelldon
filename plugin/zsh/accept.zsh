# Accepting what's on the line: ghost suggestions, and the line itself.

# Whether there's a ghost and the cursor is right before it.
_ait_at_ghost() { [[ -n $_ait_ghost && $CURSOR -eq ${#BUFFER} ]] }

# →, Ctrl+F and End take the ghost when the cursor is at the end; otherwise they do what
# they always do ($1).
_ait_accept_or() {
  if ! _ait_at_ghost; then
    zle $1
    return
  fi
  BUFFER+=$_ait_ghost
  CURSOR=${#BUFFER}
  _ait_hide_ghost
  _ait_seen=$BUFFER
}
_ait_accept_forward_char() { _ait_accept_or .forward-char }
_ait_accept_end_of_line()  { _ait_accept_or .end-of-line }

# Option+→ takes the next word (or folder) of the ghost; the rest stays.
_ait_accept_word() {
  if _ait_at_ghost && [[ $_ait_ghost =~ '^[[:space:]]*[^[:space:]/]*/?' ]]; then
    BUFFER+=$MATCH
    CURSOR=${#BUFFER}
  else
    zle .forward-word
  fi
}

# Return: "# make a new folder here" becomes a command; anything else runs.
_ait_accept_line() {
  if [[ $BUFFER =~ '^[[:space:]]*#[[:space:]]*[^[:space:]]' ]]; then
    _ait_generate
  else
    _ait_run_line
  fi
}

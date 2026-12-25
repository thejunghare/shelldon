# Showing things around the prompt.

# Seconds since $1 (an $EPOCHREALTIME value), such as "1.8s", in REPLY.
_ait_elapsed() {
  local -F seconds=$(( EPOCHREALTIME - $1 ))
  REPLY=$(printf '%.1fs' $seconds)
}

# Prints text above the prompt, keeping the line being edited intact. Any status message
# must be gone from the screen first, and the prompt redrawn with -R, not reset-prompt:
# otherwise zsh moves up a row when it redraws and wipes the last line printed here.
_ait_print_above() {
  zle -R ""
  zle -R
  zle -I
  print -r -- "$1"
  zle -R
}

# Showing things below the prompt.

_ait_warn() { printf '  \033[33m%s\033[0m\n' "${1#ERR: }"; }
_ait_dim()  { printf '  \033[2m%s\033[0m\n' "$1"; }

# A message that _ait_clear_status wipes again.
_ait_status()       { printf '  \033[2m%s\033[0m' "$1"; }
_ait_clear_status() { printf '\r\033[K'; }

# "1.4s" since $1 (an $EPOCHREALTIME value); empty on bash < 5, which has no clock.
_ait_took() {
  [ -n "$1" ] && [ -n "$EPOCHREALTIME" ] || return 0
  awk -v a="$1" -v b="$EPOCHREALTIME" 'BEGIN { printf "%.1fs", b - a }'
}

# Suggestions from your own history.

typeset -gA _ait_failed=()    # command line -> exit status, this session

# Whether a history entry is worth offering here: not a mistyped command, not a cd to a
# folder that isn't there.
_ait_history_fits() {
  local -a words=(${(z)1})
  [[ ${_ait_failed[$1]} != 127 ]] || return 1
  [[ $words[1] != [[:alnum:]_.-]## ]] || whence -- $words[1] >/dev/null || return 1
  if [[ $words[1] == cd && $#words -eq 2 && $words[2] != [-+]* && $words[2] != *[\$\`\*]* ]]; then
    local dir=${(Q)words[2]}
    [[ $dir == '~'(|/*) ]] && dir=$HOME${dir#\~}
    [[ -d $dir ]] || return 1
  fi
}

# Newest fitting history entry that starts with $1 (and is longer); the remainder goes in
# REPLY. One that failed this session is only used when nothing else matches.
_ait_history_suffix() {
  setopt localoptions extendedglob
  local prefix=$1 key entry failed= tries=0
  for key in ${(On)${(k)history[(R)${(b)prefix}?*]}}; do
    entry=$history[$key]
    [[ $entry == *$'\n'* ]] && continue
    (( ++tries > 50 )) && break
    _ait_history_fits "$entry" || continue
    if [[ -n ${_ait_failed[$entry]} ]]; then
      failed=${failed:-$entry}
      continue
    fi
    REPLY=${entry#"$prefix"}
    return 0
  done
  [[ -n $failed ]] || return 1
  REPLY=${failed#"$prefix"}
}

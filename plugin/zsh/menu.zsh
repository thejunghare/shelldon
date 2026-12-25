# The menu of commands you might want: Tab on an empty prompt, or Ctrl+O to search it with
# what's typed.

_ait_menu() {
  _ait_cancel_suggest
  _ait_hide_ghost
  zle -R
  local -a moment=("$_ait_ran_status" "${_ait_ran:-$_ait_before}" "$VIRTUAL_ENV")
  local choice
  choice=$(_ait_program menu next "${(pj:\x1f:)moment}" "$BUFFER" 2>/dev/null </dev/tty)
  [[ -n $choice ]] && _ait_set_line "$choice"      # to check; Return runs it
  zle reset-prompt
}

# Tab: the menu on an empty prompt, the ghost with AIT_TAB_ACCEPT=1, otherwise whatever Tab
# did before.
_ait_tab() {
  if [[ -z $BUFFER && -x $AIT_BIN ]] && (( AIT_MENU )); then
    _ait_menu
  elif (( AIT_TAB_ACCEPT )) && _ait_at_ghost; then
    _ait_accept_or .forward-char
  else
    zle ${_ait_tab_was:-expand-or-complete}
  fi
}

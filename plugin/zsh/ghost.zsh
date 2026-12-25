# The grey text after the cursor.

typeset -g _ait_ghost=        # the text being shown
typeset -g _ait_seen=         # the line it belongs to

_ait_show_ghost() {
  _ait_ghost=$1
  POSTDISPLAY=$1
  region_highlight=(${region_highlight:#*memo=ait-ghost})
  region_highlight+=("${#BUFFER} $(( ${#BUFFER} + ${#POSTDISPLAY} )) $AIT_SUGGEST_STYLE memo=ait-ghost")
}

_ait_hide_ghost() {
  _ait_ghost=
  POSTDISPLAY=
  region_highlight=(${region_highlight:#*memo=ait-ghost})
}

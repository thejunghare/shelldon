# Hooks the functions into the line editor and binds the keys.

autoload -Uz add-zle-hook-widget add-zsh-hook

zle -N ait-explain _ait_explain
zle -N ait-generate _ait_generate_widget
zle -N accept-line _ait_accept_line
for _ait_name in _ait_on_redraw _ait_line_init _ait_menu _ait_tab \
                 _ait_accept_word _ait_accept_forward_char _ait_accept_end_of_line \
                 _ait_local_ready _ait_timer_fired _ait_suggest_ready _ait_next_ready \
                 _ait_explain_ready; do
  zle -N $_ait_name
done

add-zle-hook-widget line-pre-redraw _ait_on_redraw
add-zle-hook-widget line-init _ait_line_init
add-zsh-hook preexec _ait_preexec
precmd_functions=(_ait_precmd ${precmd_functions:#_ait_precmd})   # first, to see $?

# Whatever Tab did before (e.g. fzf's completion) keeps working on a line with text.
if [[ ${${(z)$(bindkey '^I')}[2]} != _ait_tab ]]; then
  typeset -g _ait_tab_was=${${${(z)$(bindkey '^I')}[2]}:#undefined-key}
fi

bindkey "$AIT_EXPLAIN_KEY" ait-explain
bindkey '^G' ait-generate
for _ait_name in emacs viins; do
  bindkey -M $_ait_name '^I'      _ait_tab
  bindkey -M $_ait_name '^O'      _ait_menu
  bindkey -M $_ait_name '^[[C'    _ait_accept_forward_char    # →
  bindkey -M $_ait_name '^[OC'    _ait_accept_forward_char    # → (application mode)
  bindkey -M $_ait_name '^F'      _ait_accept_forward_char
  bindkey -M $_ait_name '^[f'     _ait_accept_word            # Option+→ (Terminal.app)
  bindkey -M $_ait_name '^[[1;3C' _ait_accept_word            # Option+→ (iTerm2 and others)
  bindkey -M $_ait_name '^[[F'    _ait_accept_end_of_line     # End
  bindkey -M $_ait_name '^[OF'    _ait_accept_end_of_line
done
unset _ait_name

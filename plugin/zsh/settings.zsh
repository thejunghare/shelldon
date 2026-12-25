# Settings. Set them before sourcing the plugin to change them.

typeset -g AIT_SOCK=${AIT_SOCK:-$HOME/.ai-terminal.sock}  # daemon socket
typeset -g AIT_BIN=${AIT_BIN:-$AIT_ROOT/target/release/ait}  # the program install.sh builds
typeset -g AIT_TIMEOUT=${AIT_TIMEOUT:-60}                 # seconds to wait for an answer

typeset -g AIT_EXPLAIN_KEY=${AIT_EXPLAIN_KEY:-'^E'}       # key that explains a command
typeset -g AIT_CONFIRM=${AIT_CONFIRM:-risky}              # risky = ask y/n for risky commands
                                                          # only; all = always ask

typeset -g AIT_SUGGEST=${AIT_SUGGEST:-1}                  # 1 = ghost suggestions
typeset -g AIT_AI_SUGGEST=${AIT_AI_SUGGEST:-1}            # 1 = ask the SI if history has none
typeset -g AIT_SUGGEST_DELAY=${AIT_SUGGEST_DELAY:-0.8}    # pause in seconds before asking it
typeset -g AIT_SUGGEST_STYLE=${AIT_SUGGEST_STYLE:-fg=8}   # how ghost text looks
typeset -g AIT_TAB_ACCEPT=${AIT_TAB_ACCEPT:-0}            # 1 = Tab accepts a ghost suggestion

typeset -g AIT_NEXT=${AIT_NEXT:-1}                        # 1 = predict the next command
typeset -g AIT_PROJECT_HINT=${AIT_PROJECT_HINT:-1}        # 1 = a line about a project on cd
typeset -g AIT_LEARN=${AIT_LEARN:-1}                      # 1 = learn from what you run
typeset -g AIT_MENU=${AIT_MENU:-1}                        # 1 = Tab opens the menu when empty
typeset -g AIT_WHY_SCREEN=${AIT_WHY_SCREEN:-1}            # 1 = `why` reads the screen

export SHELLDON_PLUGIN=zsh                                # lets `ait doctor` see the plugin

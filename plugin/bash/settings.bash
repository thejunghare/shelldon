# Settings. Set them before sourcing the plugin to change them.

AIT_SOCK=${AIT_SOCK:-$HOME/.ai-terminal.sock}   # daemon socket
AIT_BIN=${AIT_BIN:-$AIT_ROOT/target/release/ait}  # the program install.sh builds
AIT_TIMEOUT=${AIT_TIMEOUT:-60}                  # seconds to wait for an answer
AIT_EXPLAIN_KEY=${AIT_EXPLAIN_KEY:-'\C-e'}      # key that explains a command (bash 4+)
AIT_CONFIRM=${AIT_CONFIRM:-risky}               # risky = ask y/n for risky commands only;
                                                # all = always ask
AIT_WHY_SCREEN=${AIT_WHY_SCREEN:-1}             # 1 = `why` reads the screen
export SHELLDON_PLUGIN=bash                     # lets `ait doctor` see the plugin loaded

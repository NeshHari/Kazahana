import Quickshell

// Runs effects/demo.qml: `qs -p seseragi/effects.qml`. It is here and not in effects/ because
// Quickshell can only load files beside and below the one it runs.
ShellRoot { LazyLoader { source: "effects/demo.qml"; loading: true } }

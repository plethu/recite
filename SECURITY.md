# Security

Report a vulnerability privately through
[GitHub's private vulnerability reporting](https://github.com/plethu/recite/security/advisories/new),
not in a public issue. Include the affected version or commit, what an attacker can do, and the
steps or file that shows it.

I'll acknowledge a report within a week and agree a disclosure date with you once a fix is ready.
Only the newest published release series receives fixes.

Recite compiles and runs dialogue that game authors write, and its language server and Writer read
project files. A malicious project file is in scope if it makes the compiler, runtime, language
server or Writer run code, read or write outside the project, or exhaust memory despite the
documented limits. Dialogue effects are requests that your game decides whether to perform, so what
a game does with them is the game's responsibility.

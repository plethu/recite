// Choices that are only offered once, with something to do when they run out.
VAR coins = 2
-> stall

=== stall ===
{ stall == 1:
  A stall.
- else:
  The stall again.
}
-> browse

= browse
* [Buy an apple]
  ~ coins -= 1
  You have {coins}.
  -> browse
* {coins < 2} [Ask for one back]
  ~ coins++
  Now {coins}.
  -> browse
* {coins} [Look around]
  Nothing much.
  -> browse
* {coins == 2} -> 
  You're rich.
  -> leave
* -> leave

=== leave ===
{not stall.browse: Impossible.}
{leave > 1: Leaving again.|Leaving.}
* [Go back] -> stall
* [Go home] -> END

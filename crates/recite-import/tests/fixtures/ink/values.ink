VAR gold = 2
VAR met = true
VAR a = false
VAR b = true
CONST RATE = 2.0
-> market

=== market ===
{gold == true: One coin.|Not one coin.}
{gold != true: Not one.|One.}
{gold == false: None.|Some.}
{met == 1: Met.|Not met.}
{0 != met: Met again.|Not met.}
{market == true: Once.|Not once.}
{not gold == true: Odd.|Even.}
{ a && b:
- true: Both.
- false: Not both.
}
{ a || b:
- false: Neither.
- true: Either.
}
{ gold:
- true: One.
- 2: Two.
}
{RATE} {1.50} {007}.
* {!a} [Leave]
* {!met} [Stay]
- Quoi !
-> END

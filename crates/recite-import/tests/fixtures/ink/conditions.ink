// Conditions, in every place Ink has them.
VAR torches = 1
VAR brave = false
VAR name = "Ada"
CONST ENOUGH = 3
VAR weight = 1.5
-> cave

=== cave
{torches: You have light.}
{not torches: It's dark.}
{brave: Forward!|You hesitate, {name}.}
You have {torches} torch{torches != 1:es}.
{torches == 1:One torch.|{torches} torches.}
{torches >= ENOUGH && brave: Ready.}
{ torches:
- 0: None.
- 1: One.
- else: Many.
}
{ name:
- "Bo": Hello Bo.
- "Ada": Hello Ada.
}
{
- brave: Bold.
- torches > 1 or name == "Ada":
  Bright.
  { weight > 1.0:
      Heavy.
  }
- else: Neither.
}
+ {brave}
  {torches > 1}
  [Go on] You walk. -> deeper
+ [Take a torch]
  ~ torches = torches + 1
  ~ weight += 1
+ {not brave} [Be brave]
  ~ brave = true
- -> cave

=== deeper
{ brave:
    + [Sing] La.
      -> deeper
    + {torches > 2} [Shout] Hey.
      ~ brave = false
      -> deeper
}
+ [Rest] -> END

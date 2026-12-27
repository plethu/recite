// Choices and jumps inside braces, and choices that depend on them.
VAR key = false
VAR tries = 0
-> door

=== door
{tries == 0: The door is shut.|The door is still shut.}
{ key:
  It might open.
  * [Unlock it] -> open
}
{ tries > 2:
  * [Give up] -> give_up
- else:
  + [Kick it]
    ~ tries++
    -> kicked
}
* [Look under the mat]
  { tries:
  - 0: You haven't even tried it.
    A key!
  - else: A key!
  }
  ~ key = true
- (after) {tries > 1: -> tired}
-> door

= kicked
Thud.
{ tries:
- 1:
  A bird flies off.
  + [Again] -> again
  + [Wait]
    Nothing.
    -> door
- 2: -> tired
}
{ CHOICE_COUNT() > 0: -> DONE }
Nobody comes.
-> door

= again
~ tries = tries + 1
-> kicked

= tired
{tired > 1: You sit down again.|You sit down.}
+ {tries < 3} [Kick once more]
  ~ tries += 1
+ -> 
  You stay.
- -> door

=== open
It opens.
-> END

=== give_up
You go home.
{ door.again:
    You kicked it twice.
}
-> END

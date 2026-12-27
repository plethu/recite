// Nested choices, gathers, labels and jumps to them.
-> deck

=== deck ===
The deck rolls.
* Ask about the storm.
  "It's close," says the mate.
  ** "How close?"
     "An hour."
     *** Curse.
     *** [Nod.]
     --- She looks away.
  ** "Good[."]," you lie.
  -- The rope creaks.
* (stern) Go to the stern[]. -> helm
* [Wait]
- (wind) The wind picks up.
+ {wind < 2} [Listen] -> wind
+ [Go back a step] -> deck.stern
+ Go below -> cabin
- -> END

=== helm
The helm is locked.
-> deck.wind

=== cabin
= door
The door sticks. -> bunk
= bunk
There's a bunk.
+ [Sleep] You sleep. -> END
+ [Knock] -> door

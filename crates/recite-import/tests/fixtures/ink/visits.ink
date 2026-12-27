// What the story remembers about where it has been.
-> hall

=== hall ===
{hall > 1: Back in the hall.|The hall.}
{hall.shelf: You know the shelf.}
{not kitchen: You smell soup.}
{hall && kitchen: You know both.}
+ [Shelf] -> shelf
+ [Kitchen] -> kitchen
+ (sat) [Sit] You sit. {sat} so far.
+ {kitchen >= 2} [Leave] -> END
- -> passage

= shelf
{shelf.dusty: Still dusty.}
- (dusty) A dusty shelf.
-> passage

=== passage
{hall.sat: Your legs feel better.}
{hall.sat > 1: Much better.}
-> hall

=== kitchen ===
{ kitchen:
- 1: Soup.
- 2: More soup.
- else: No soup.
}
-> passage

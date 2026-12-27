// Lines that Ink joins, and text with several conditions.
VAR calm = false
VAR crates = 1
VAR ropes = 1
-> quay
=== quay
The sea is <>
{calm:flat|rough}, <>
and grey.
She waves<>
, then turns.
{calm:A gull|{crates > 1:Two gulls|No gull}} on the {calm:rail|mast}.
{ropes > 1:Creaking|Still} {crates == 3:water|air}.
{crates == 1:One crate|{crates} crates} and {ropes == 1:a rope|{ropes} ropes}.
* [Wait] You wait. <>
* "Calm down," <>
  you say. <>
  ~ calm = true
+ -> END
- Then {calm:quiet|noise}.
~ load(crates, 2)
~ fray(ropes)
-> quay

=== function load(ref cargo, amount) ===
~ cargo = cargo + amount

=== function fray(ref rope)
// In two.
~ rope++
~ calm = true

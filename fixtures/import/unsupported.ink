LIST mood = calm, (angry)
VAR gold = 0
VAR met = false
VAR place = -> quay
-> quay

=== quay ===
# speaker: ada
{First time here?|Back again.} #id:again
-> weather ->
~ temp price = gold * 2
{gold > price:
    Rich! #id:rich
    * [Gloat] -> quay
- else:
    Poor.
}
You have {gold + 1}.
~ mood = calm
What'll it be? #id:what
* [A loaf #id:loaf]
  Rye, fresh today. #id:rye
* [Gossip {met: again}]
  So I heard.
  Well.
* [Nothing #id:nothing]
- Mind the step. #id:step
<- market
-> buy(3)

=== weather ===
{ shuffle:
- Terrible rain.
- Lovely sun.
}
->->

=== market ===
+ [Buy] -> place
+ [Leave] -> END

=== buy(count) ===
{count} loaves. #id:loaves
-> END

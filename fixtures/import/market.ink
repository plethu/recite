VAR gold = 5
VAR fee = 0.5
VAR met = false
VAR name = "Ada"
EXTERNAL give_item(item, count)
EXTERNAL has_item(item)
EXTERNAL tide()
-> market

=== market ===
{met:
  Back again, {name}? You have {gold} coins. #speaker:Nadia
- else:
  Hello, {name}. That's {fee} each. #speaker:Nadia
  ~ met = true
}
{ tide():
- "low": The tide is out. #speaker:Nadia
- "high": Mind the water. #speaker:Nadia
}
+ {gold >= 3} [Buy a loaf]
  ~ gold -= 3
  ~ give_item("loaf", 1)
  You have {gold} coins left.
  {gold > 1:
    Another? #speaker:Nadia
    -> market
  }
+ {fee < 1 and has_item("loaf")} [Ask about the price]
  ~ fee = 0.25
  ~ name = "friend"
  For you, {name}, {fee}. #speaker:Nadia
+ [Leave]
- -> END

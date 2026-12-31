# 2026-12-31: Recursive AI can be researched again (#3766)

Sam decided the rule on 2026-12-28 ([microchips direction](28-microchips-direction.md), points 8 and 9): "Each time adds 10% Production to the whole empire and uses one more Microchip, so every step competes with a weapon." An empire without chips keeps converting Science. Claude chose the details below, and Codex reviewed them before any code was written ([proposal](https://github.com/samcorcos/legatum/issues/3766#issuecomment-8240931855), [review](https://github.com/samcorcos/legatum/issues/3766#issuecomment-8240961832)).

## The rule

- The first Recursive AI is an ordinary technology at its ordinary price. It now adds 10% Production instead of 20%, and costs no Microchips. An empire without chips can finish the tree and then convert its Science, as point 9 asks.
- Once every technology is known, it can be researched again and again. Each time adds 10 percentage points (10%, 20%, 30%), not 10% of the last total.
- Each repeat costs 10 Microchips, the price of one advanced weapon since [stockpiles](30-stockpiles.md), paid when it starts.
- Each repeat costs 1,510 Science, the listed cost of the first. There is no discount for rivals who know it.
- Until it is done it takes all the empire's Science, so none becomes Gold, Food or Production. It can't be stopped. The earlier choice then applies again.
- Egypt has no Production. Its bonus applies to the progress surplus Food makes on builds: 40 becomes 44. The first one used to give Egypt only the map.
- The older rules (`--no-industry`) have no Microchips. They keep +20% and no repeat.

**Why paid at the start:** the stockpile shows the cost at once, and the same chips can't also be promised to a jet.

**Why it can't be stopped:** a refund would need a rule for the Science already spent, and chips could be parked in it.

## Silicon stays as it is

Sam also asked whether Silicon yields still need adjusting now that materials pile up. From the costs, nothing is clearly broken, so nothing changed. This is arithmetic on capacity, not a balance result; balance simulations are paused.

These numbers are for ordinary improved deposits, 3 a turn each. Germany's deposits pay double, Silicon and Oil alike.

- An improved deposit gives 3 Silicon a turn, and one Chip Fab uses 1 to make 2 Microchips. So one deposit supplies three Fabs, or 6 chips a turn: a weapon or a Recursive AI step about every second turn.
- Those three Fabs cost 400 Production each. They also need 3 Machines a turn, which take 3 Steel and 3 Oil, plus 3 more Oil before Nuclear Fission.
- A Standard map with 691 land tiles and five starting empires has 15 Silicon and 11 Oil deposits. With all of them improved that is 45 Silicon and 33 Oil a turn. The Oil is enough for 16.5 chip batches a turn on average before Nuclear Fission and 33 after, so Oil runs out before Silicon does, even with no Oil spent on anything else.
- Fewer starting empires mean fewer deposits: with four there are 12 Silicon and 11 Oil, with two 6 and 6. An empire can still have none nearby. That is intended: it is a reason to trade or fight.

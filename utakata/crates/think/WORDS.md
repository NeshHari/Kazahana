# What Utakata understands

On the left is what you type, on the right what Utakata shows. `tests/words.rs` runs every
example here. In the examples it is Tuesday 22 December 2026, 13:05, an hour later than in
London. One euro is 1.25 dollars, 0.8 pounds or 160 yen.

A line with nothing on the right gets no answer. `the foot` stands for what is shown below
the whole note.

## When a line is worked out

In a note whose first line is `math`, `sum` or `average`, every line that can be a sum is
worked out. In any other note, put `=` at the end of the line.

```utakata
Dinner on Friday
2 + 2
2 + 2 =                           → 4
3 nights at 95 EUR =              → 285.00 EUR
```

## Numbers and signs

```utakata
math
7 + 3 * 2                         → 13
(7 + 3) * 2                       → 20
2^10                              → 1024
-5 + 3                            → -2
10 / 4                            → 2.5
17 mod 5                          → 2
12 × 3 ÷ 4                        → 9
3 times 4 plus 1                  → 13
100 divided by 8                  → 12.5
2(3 + 4)                          → 14
0.1 + 0.2                         → 0.3
2^200                             → 1.60694 × 10⁶⁰
1 / 3                             → 0.333333
2 / 3                             → 0.666667
1000000 / 3                       → 333 333
1234567.5 + 1                     → 1 234 568.5
1 / 0                             → Nothing can be divided by 0
```

An answer that does not come out even is shown with six digits, and money with the
decimals it has: two for euros, none for yen.
When you copy an answer, it has twelve digits.

Numbers are read the way people write them, with a comma or a point. A comma before three
digits separates thousands; a single point before them does not, so write `1200` or `1.200,00`.

```utakata
math
1,200.50 + 1                      → 1201.5
1.200,50 + 1                      → 1201.5
1,200 + 1                         → 1201
1.200 + 1                         → 2.2
1 200 + 1                         → 1201
1 200,50 + 1                      → 1201.5
1'200 + 1                         → 1201
3k + 1                            → 3001
2.5 million * 2                   → 5 000 000
1e3 + 1                           → 1001
3/4 + 1/4                         → 1
½ * 3                             → 1.5
1 1/2 * 2                         → 3
0xff + 1                          → 256
0b101 + 0                         → 5
255 in hex                        → 0xFF
10 in binary                      → 0b1010
0.75 as fraction                  → 3/4
0.25 as %                         → 25%
```

## Percent

```utakata
math
20% of 80                         → 16
20% off 80                        → 64
80 + 19%                          → 95.2
20% tip on 45 EUR                 → 9.00 EUR
20% discount off 45 EUR           → 36.00 EUR
80 increased by 10%               → 88
80 - 25%                          → 60
15 as % of 60                     → 25%
15% of 240 EUR                    → 36.00 EUR
89.90 EUR 20% off                 → 71.92 EUR
80 EUR with 20% discount          → 64.00 EUR
tip 15% on 48 EUR                 → 7.20 EUR
save 10% on 80 EUR                → 8.00 EUR
80 to 92 in %                     → 15%
100 EUR to 80 EUR in %            → -20%
```

The tax that is in a price, and the price without it. "119 EUR including 19% VAT" gets no answer,
since it could ask for either.

```utakata
math
19% VAT in 119 EUR                → 19.00 EUR
VAT in 119 EUR at 19%             → 19.00 EUR
119 EUR without 19% VAT           → 100.00 EUR
119 EUR incl 19% VAT
```

## Functions

```utakata
math
sqrt 16                           → 4
√2                                → 1.41421
cbrt(27)                          → 3
abs(-4)                           → 4
round(3.14159, 2)                 → 3.14
floor(3.7)                        → 3
ceil(3.2)                         → 4
min(3, 1, 2)                      → 1
max(3, 1, 2)                      → 3
sum(1, 2, 3)                      → 6
average(1, 2, 6)                  → 3
median(1, 5, 9)                   → 5
gcd(12, 18)                       → 6
lcm(4, 6)                         → 12
half of 90                        → 45
a third of 90                     → 30
double 45                         → 90
square root of 16                 → 4
2 squared                         → 4
10 to the power of 3              → 1000
5!                                → 120
ln(e)                             → 1
log(1000)                         → 3
log2(8)                           → 3
exp(0)                            → 1
sin(90°)                          → 1
cos(0)                            → 1
tan(45°)                          → 1
pi * 2                            → 6.28319
```

## Words around a sum

Words that mean nothing to a sum are ignored, as long as the rest is a whole sum.

```utakata
math
2 nights at 95 EUR                → 190.00 EUR
lunch 12 EUR and taxi 20 EUR      → 32.00 EUR
95 EUR per night * 3              → 285.00 EUR
3 beers x 4.50                    → 13.5
250 ml milk in cups               → 1.0567 cups
bake at 180 C in F                → 356 °F
what is 15% of 60?                → 9
Just some words
```

A line that is understood only in part gets no answer, also with a `=` at its end. That holds for
words of other languages, for a sign of money that Utakata does not know, and for things that do
not add up. `1.200 EUR` could be 1200 and `3 x 4 m` an area, so write `1200 EUR` and `3 m x 4 m`.

```utakata
math
20% von 80
100 EUR nach USD =
50 ₽ * 2
5 Stunden + 30 Minuten
1.200 EUR * 12
3 x 4 m
```

Numbers in a sentence are not worked out either. If you do want the sum, put `=` after it.

```utakata
math
pages 12-15
room 12 - 14
open 24/7
step 2 of 5
call 555-0134
5 - 10 min
budget 500-120
budget 500-120 =                  → 380
```

## Shared bills and recipes

```utakata
math
dinner 132 EUR between 5 people   → 26.40 EUR
86.40 EUR + 18% tip split 4 ways  → 25.49 EUR
split 90 EUR between 3 people     → 30.00 EUR
90 EUR split by 3 with 10% tip    → 33.00 EUR
240 EUR split 60/40               → 144.00 and 96.00 EUR
100 split 1:2:2                   → 20, 40 and 40
250 g flour for 4, for 6          → 375 g
half of 3/4 cup                   → 0.375 cups
```

## So much a month

`a month`, `per month` and `/month` mean the same. A second one turns it into another time.

```utakata
math
1250 EUR a month for 18 months    → 22 500.00 EUR
1250 EUR a month per year         → 15 000.00 EUR/year
1250 EUR/month in a year          → 15 000.00 EUR
850 a month is how much a year    → 10 200/year
10000 EUR / 300 EUR per month     → 33.3333 months
5000 EUR in 12 months per month   → 416.67 EUR/month
200 requests/s per day            → 17 280 000/day
2 l a day for 30 days             → 60 litres
6 h a day for 5 days              → 30 hours
7.5 h at 42 EUR/h                 → 315.00 EUR
38.5 hours x 21.50 EUR            → 827.75 EUR
25 EUR/h in a year                → That depends on the hours worked
```

## Loans and saving

A loan is paid back with the same amount every month. A month's interest is a twelfth of the
year's. What you save is put away at the end of each month. `compounded` adds the interest once a
year, `compounded monthly` every month.

```utakata
math
loan 200000 EUR at 4% over 30 years → 954.83 EUR/month
mortgage 250000 EUR at 3.5% over 25 years → 1251.56 EUR/month
save 200 EUR a month for 10 years at 5% → 31 056.46 EUR
save 300 EUR a month until 10000 EUR → 34 months
5000 EUR at 4% compounded for 10 years → 7401.22 EUR
5000 EUR at 4% compounded monthly for 10 years → 7454.16 EUR
5000 EUR at 4% for 10 years
```

## Units

A unit stays with its number. `in`, `to` and `as` turn it into another.

```utakata
math
5 km in miles                     → 3.1069 miles
6 ft 2 in in cm                   → 187.96 cm
180 cm in feet and inches         → 5 ft 10.9 in
10 ft to m + 5 m                  → 8.048 m
3 m x 4 m                         → 12 m²
4 * 25 m² in ft²                  → 1076.39 square feet
2 hectares in m²                  → 20 000 m²
2 l in cups                       → 8.4535 cups
1 1/2 cups in ml                  → 354.88 ml
2 tbsp + 1 tsp in ml              → 34.502 ml
70 kg in lb                       → 154.32 pounds
350 F in C                        → 176.67 °C
20 C in F                         → 68 °F
100 km/h in mph                   → 62.137 mph
80 km / 50 min in km/h            → 96 km/h
14 m² / 6                         → 2.33333 m²
3.2 m in ft                       → 10.499 feet
5 min/km in km/h                  → 12 km/h
3 h 20 min + 1 h 15 min           → 4 h 35 min
1:30 h * 40 EUR/h                 → 60.00 EUR
200 min in h                      → 3.3333 hours
1.5 GB in MB                      → 1500 MB
100 GB / 50 Mbit/s                → 4 h 26 min 40 s
1 TiB in GB                       → 1099.51 GB
12 pt in mm                       → 4.2333 mm
2 em in px                        → 32 px
90° in rad                        → 1.5708 rad
2 bar in psi                      → 29.008 psi
500 kcal in kJ                    → 2092 kJ
60 W * 5 h in kWh                 → 0.3 kWh
50 Hz in rpm                      → 3000 rpm
520 km at 110 km/h                → 4 h 43 min 38 s
450 km at 6.5 l/100km at 1.75 EUR/l → 51.19 EUR
50 GB at 100 Mbit/s               → 1 h 6 min 40 s
300 km in 3 h                     → 100 km/h
120 W for 6 h at 0.32 EUR/kWh     → 0.23 EUR
4 sets of 8 at 60 kg              → 1920 kg
bmi 72 kg 178 cm                  → 22.7
```

A pace is written in minutes and seconds. `5 km in 24:30` is 24 minutes, but `100 km in 4:30` is
four hours, as nobody rides that fast.

```utakata
math
5 km in 24:30                     → 4:54 min/km
10k at 5:30/km                    → 55 minutes
marathon at 4:59/km               → 3 h 30 min 16 s
half marathon in 1:45:00          → 4:59 min/km
100 km in 4:30 in km/h            → 22.222 km/h
5:30/km in km/h                   → 10.909 km/h
```

## Screens, pictures and servers

```utakata
math
2560x1440 27 inch ppi             → 108.8 ppi
1920x1080 ratio                   → 16:9
1920x1200 ratio                   → 16:10
1366x768 ratio                    → 683:384, about 16:9
16:9 at 1920 wide                 → 1080
4000x3000 megapixels              → 12 MP
a4 at 300 dpi                     → 2480 × 3508 px
10 x 15 cm at 300 dpi             → 1181 × 1772 px
4000 x 3000 px at 300 dpi         → 33.87 × 25.4 cm
3000 px at 300 dpi in inches      → 10 inches
99.9% uptime                      → Down 43 min 50 s a month
99.9% uptime a year               → Down 8 h 45 min 57 s a year
10.0.0.0/22                       → 1022 hosts, up to 10.0.3.254
```

If two units do not go together, Utakata says so.

```utakata
math
5 km + 2 kg                       → A length and a weight do not add up
5 km in kg                        → A length cannot be turned into a weight
```

## Money

By letters, by sign or by name. Mixed currencies add up in the first one.

```utakata
math
100 EUR in USD                    → 125.00 USD
$20 + £5                          → 27.81 USD
30 usd + 20 eur                   → 55.00 USD
50 euros in yen                   → 8000 JPY
12 USD/kg * 3 kg                  → 36.00 USD
1000 EUR / 12                     → 83.33 EUR
5 EUR in THB                      → There is no rate for THB
```

## Settings

These are the settings of `utakata settings` and the page behind Ctrl+,. The examples above use
the defaults. With a currency of your own, mixed currencies add up in it, another one alone is
converted to it, and `$` is your own dollar. If a line asks for a currency, it gets that one.

```utakata, currency GBP, currency_sign, numbers 12,345.67
math
$20 + £5                          → £17.80
100 usd =                         → £64.00
100 usd                           → £64.00
flight: 100 usd                   → £64.00
£100                              →
1,234.5 + £1                      → A number and money do not add up
£1,234.5 * 2                      → £2,469.00
100 GBP in USD                    → $156.25
5 THB + 1 GBP                     → There is no rate for THB
100 THB =                         → There is no rate for THB
```

```utakata, currency CAD
math
$5 * 2                            → 10.00 CAD
5 dollars * 2                     → 10.00 CAD
5 USD * 2                         → 10.00 USD
```

```utakata, currency EUR, currency_sign, numbers 12.345,67
math
1.200 + 0,5                       → 1.200,5
12,50 € * 100                     → 1.250,00 €
max(1,5; 2)                       → 2
```

```utakata, numbers 12 345,67, decimals 2
math
2 / 3                             → 0,67
12345,678 + 0                     → 12 345,68
```

```utakata, units imperial, order month, clock 12
math
3 m * 3 m                         → 96.875 square feet
3 km + 0 m                        → 3 km
5 April 2026 + 1 day              → Monday, April 6
9:30 + 8 h                        → 5:30 pm
```

## Names

`name: value` or `name = value`. If a name is used twice, the nearest one above counts.
When a value changes, everything that uses it changes too. Outside a `math` note, the line
needs a number in it.

```utakata
math
rent: 900 EUR
monthly food = 300 EUR
rent + monthly food               → 1200.00 EUR
rent * 12                         → 10 800.00 EUR
rate: 80 EUR/h
rate * 3 h                        → 240.00 EUR
tax: 19%
rent + tax                        → 1071.00 EUR
wine * 2                          → wine is not known here
```

A name may stand below the line that uses it. If a name needs itself, Utakata says so.

```utakata
math
a: b + 1                          → 3
b: 2
c: d + 1                          → This goes round in a circle
d: c + 1                          → This goes round in a circle
```

## Lines above

```utakata
math
10 + 5                            → 15
* 2                               → 30
+ 5                               → 35
ans / 5                           → 7
line 2 + 1                        → 16
```

```utakata
math
10 EUR
20 EUR
subtotal                          → 30.00 EUR

5 EUR
subtotal                          → 5.00 EUR
total                             → 35.00 EUR
average                           → 11.67 EUR
count                             → 3
```

A `subtotal` begins after an empty line, a heading or another `subtotal`. A line that only
adds up others, like `total` or `flights + hotel`, is not counted again.

```utakata
math
flights: 368 EUR
hotel: 560 EUR
flights + hotel                   → 928.00 EUR
total                             → 928.00 EUR
```

## Other notes

`[[title]].name` is a value in another note, with `_` for a space in the name, and
`[[title]]` is the total of that note. A space does instead of the point. Here the note Trip says `hotel: 200 EUR` and
`train ride: 80 EUR`.

```utakata
math
[[Trip]].hotel * 2                → 400.00 EUR
[[Trip]].train_ride               → 80.00 EUR
[[Trip]]                          → 280.00 EUR
[[Trip]] total / 2                → 140.00 EUR
[[Trip]] train ride               → 80.00 EUR
[[Trip]].food                     → There is no food in Trip
[[Nowhere]]                       → There is no note called Nowhere
```

## Days

```utakata
math
today                             → Tuesday 22 December
next Friday                       → Friday 25 December
24/12/2026                        → Thursday 24 December
today + 3 weeks                   → Tuesday 12 January 2027
tomorrow - 1 week                 → Wednesday 16 December
in 3 days                         → Friday 25 December
3 weeks ago                       → Tuesday 1 December
Friday in 2 weeks                 → Friday 8 January 2027
2 weeks before 1 March            → Monday 15 February 2027
31 Jan 2027 + 1 month             → Sunday 28 February 2027
days until 24 Dec                 → 2 days
weeks since 1 Dec                 → 3 weeks
24 Dec - 1 Dec                    → 23 days
5 Jan - 10 Feb                    → 36 days
28 Dec - 3 Jan                    → 6 days
between 1 Dec and 24 Dec          → 23 days
2026-12-24 + 1 day                → Friday 25 December
24.12.2026 + 1 week               → Thursday 31 December
Dec 24, 2026 + 1 day              → Friday 25 December
end of the month + 14 days        → Thursday 14 January 2027
end of February 2028              → Tuesday 29 February 2028
last Friday of January            → Friday 29 January 2027
week 12 of 2027                   → Monday 22 March 2027
what day is 4 July 2027           → Sunday 4 July 2027
born 14 May 1988                  → 38 years
```

When day and month could be either, Utakata says how it read the date.

```utakata
math
03/04/2026 + 1 day                → Saturday 4 April (read day first)
```

Working days are Monday to Friday. Utakata does not know holidays.

```utakata
math
today + 5 working days            → Tuesday 29 December
working days until 4 Jan          → 9 working days
10 working days after 24 Dec      → Thursday 7 January 2027
```

## Times

```utakata
math
9:15 - 17:30                      → 8 h 15 min
9:00 - 17:30 less 45 min          → 7 h 45 min
8:30 - 12:00 + 13:00 - 17:15      → 7 h 45 min
9am to 12pm and 1pm to 5:30pm     → 7 h 30 min
7:45 in hours                     → 7.75 hours
17:30 + 45 min                    → 18:15
23:30 + 1 h                       → 00:30, the next day
8:00 - 17:00                      → 9 hours
22:00 to 6:00                     → 8 hours
0:00 to 24:00                     → 24 hours
22:00 - 6:00                      → 8 hours
22:00 - 24:00                     → 2 hours
24:00 - 1:00                      → 1 hour
17:30 - 9:15                      → 8 h 15 min
5:30 pm + 1 h                     → 18:30
now + 90 min                      → Tuesday 22 December, 14:35
time until 18:00                  → 4 h 55 min
hours until 18:00                 → 4.9167 hours
9:00 in Tokyo                     → 17:00
17時30分 + 1 h
3pm London                        → 16:00
3pm London in New York            → 10:00
3pm in London in New York         → 10:00
now in Tokyo                      → Tuesday 22 December, 21:05
what time is it in Tokyo?         → 21:05
Monday 10:00 London               → Monday 28 December, 11:00
Tokyo time                        → 21:05
16:30 Berlin time in San Francisco → 07:30
10am PT to London                 → 18:00
time difference Berlin Tokyo      → Tokyo is 8 h ahead
```

The letters of a zone hold for a part of the year only, and some mean several zones. Then Utakata
does not guess: a city is always right.

```utakata
math
15:00 CET in New York             → 09:00
15:00 CEST in New York            → It is CET there then, not CEST
15:00 IST in New York             → As a time, IST is not known here
```

## Kinds of notes

The first line says what a note is. A title can follow after a `:`.

`list` gives every line a box.

```utakata
list: groceries
- [x] milk
bread
  - [ ] eggs
the foot                          → 1 of 3
```

`hamon` works out every line, and so does `math`.

```utakata
hamon: four days away
flight: 640 EUR
room: 3 nights * 12800 yen        → 38 400 JPY
food: 180 GBP
trip: flight + room + food in USD → 1381.25 USD
trip + 8% between 2 people in EUR → 596.70 EUR
```

`sum`, `average` and `count` work out what the whole note comes to.

```utakata
sum
coffee 3.50 EUR
2 x cake 4 EUR                    → 8.00 EUR
taxi 12 EUR
the foot                          → 23.50 EUR
```

```utakata
average
20 C
10 C
the foot                          → 15 °C
```

```utakata
count
Anna
Ben

Carl
the foot                          → 3
```

`code rust` is a note of code, `timer` a note of timers, and `paste` collects what you copy.

## Tables

Put `|` or a tab between the fields. A column's name can say how it is worked out, and a row
with `total`, `average` or `count` adds up what is above it.

```utakata
| what  | price   | qty | cost = price * qty |
|-------|---------|-----|--------------------|
| tea   | 2.50 EUR | 4  | |       → 10.00 EUR
| cake  | 3 EUR    | 2  | |       → 6.00 EUR
| total |          |    | |       → 5.50 EUR, 6, 16.00 EUR
```

## Clocks

In any note, start the line with `timer`, `rounds`, `pomodoro` or `stopwatch`. In a `timer`
note you can leave out `timer`.

```clocks
timer 10 tea                      → tea: 10 min down
timer 1 h 30 min for bread        → bread: 1 h 30 min down
timer 90s                         → Timer: 1 min 30 s down
timer 2:30 eggs                   → eggs: 2 min 30 s down
timer until 17:30 call            → call: in 4 h 25 min
rounds 25/5 x4                    → Rounds: 4 times 25 min, with 5 min between
pomodoro                          → Rounds: 4 times 25 min, with 5 min between
stopwatch run                     → run: counts up
```

```clocks
timer
10 tea                            → tea: 10 min down
tea: 4 min                        → tea: 4 min down
until 17:30 call                  → call: in 4 h 25 min
```

## Marks

```marks
# Trip                            → heading: Trip
**bold** word                     → bold: bold
*italic* word                     → italic: italic
_italic_ word                     → italic: italic
__underlined__ word               → underlined: underlined
~~gone~~ word                     → struck: gone
`code` word                       → code: code
Call Anna // not on Monday        → aside: // not on Monday
[our house](https://example.org/a) → link: our house
https://example.org/a             → link: https://example.org/a
![our cat](cat.png)               → link: our cat
[[Trip]]                          → link: Trip
```

## Code

Write ` ``` ` and the language, or use a `code` note. A block that is not closed ends at the
next empty line.

```code
rust | fn main() { let x = 1; } // aside → word: fn, call: main, word: let, number: 1, aside: // aside
python | def f(x): return "a" # aside → word: def, call: f, word: return, text: "a", aside: # aside
js | const a = f(1) // aside      → word: const, call: f, number: 1, aside: // aside
ts | interface A { b: string }    → word: interface, kind: A, kind: string
sh | if [ "$a" ]; then echo 1; fi # aside → word: if, text: "$a", word: then, number: 1, word: fi, aside: # aside
fish | set -l a "b" # aside       → word: set, text: "b", aside: # aside
haskell | f x = case x of { Just y -> 1 } -- aside → word: case, word: of, kind: Just, number: 1, aside: -- aside
qml | property int a: 1 // aside  → word: property, kind: int, kind: a, number: 1, aside: // aside
html | <a href="b">c</a> <!-- aside --> → word: <a, kind: href, text: "b", word: >, word: </a, word: >, aside: <!--, aside: aside -->
css | a { color: "b" } /* aside */ → kind: color, text: "b", aside: /*, aside: aside */
json | { "a": 1, "b": true }      → kind: "a", number: 1, kind: "b", kind: true
toml | a = "b" # aside            → kind: a, text: "b", aside: # aside
yaml | a: "b" # aside             → kind: a, text: "b", aside: # aside
sql | select a from b where c = 'd' -- aside → word: select, word: from, word: where, text: 'd', aside: -- aside
go | func main() { return 1 } // aside → word: func, call: main, word: return, number: 1, aside: // aside
c | int main(void) { return 0; } // aside → kind: int, call: main, kind: void, word: return, number: 0, aside: // aside
diff | + new                      → text: + new
```

## What is offered

Utakata suggests names, units after a number, kinds in the first line, commands
after `::`, notes after `[[`.

```offers
math
monthly rent: 900 EUR
2 * mon                           → monthly rent
5 kilom                           → kilometres, kilometres/hour
5 km in mil                       → miles, millibars, miles/hour
day                               → days until
9:00 in Tok                       → tokyo
see [[Tr                          → Trip
::so                              → ::sort
```

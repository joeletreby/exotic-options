# exotic-options

When prices move smoothly, adjusting a hedge more often makes it better. When prices jump, going from 12 adjustments a year to 1,008 barely helps.

![Hedging error against how often the hedge is adjusted](results/hedging.png)

This prices options whose payoff depends on the path of a price, then tests what happens to the seller and the buyer when that price jumps. Everything here is simulated.

## Results

Every example starts at a price of 100 with a strike of 100, 20% volatility, a 3% rate and one year to go.

| Option | Exact formula | Simulation (4 million paths) |
| --- | --- | --- |
| Ordinary call | 9.413 | 9.415 ± 0.014 |
| Digital call, pays 10 | 5.046 | 5.045 ± 0.005 |
| Down-and-out call, dies at 90 | 7.740 | 7.741 ± 0.014 |
| Up-and-out call, dies at 120 | 1.155 | 1.155 ± 0.003 |
| Lookback, pays last price minus lowest | 16.299 | 16.296 ± 0.014 |

An Asian call on the average of 252 prices has no exact formula. The estimate is 5.300 ± 0.001.

- **Jumps break the hedge.** With smooth prices, going from 12 to 1,008 adjustments cuts the typical error on the up-and-out call from 2.25 to 0.45. With jumps, it goes from 3.52 to 3.40.
- **Barrier options are priced too cheaply.** The two markets have the same volatility. With jumps, the smooth-price formula leaves the seller of the up-and-out call losing 0.54 a year on average, on a price of 1.16. The seller of an ordinary call gains 0.24.
- **Cheap cover can vanish when it is needed.** An importer who must buy dollars in a year can cap the price with an ordinary call for about 10, or with one that dies at 120 for about 1. If the dollar suddenly rises 50%, the cheap cover dies and the importer pays 156 instead of 110. In a quiet year, the cheap cover wins, 100 against 109.

![What an importer pays](results/importer.png)

## How it works

- **Exact formulas** for the ordinary, digital, barrier and lookback options, each checked against simulation.
- **Barriers and lows between time steps** use the exact odds for a smooth path, so 50 steps a year are enough.
- **The Asian option** borrows from a close relative that does have a formula (the geometric average). For the same number of paths, this cuts the error about 23 times.
- **Early exercise** uses a binomial tree. A put rises from 6.46 with one exercise date to 6.74 with any date.
- **The hedging test** follows a seller through 20,000 simulated years. In the jumpy market, a jump arrives about once a year and accounts for 56% of the variance.

## Run it

Needs a C++20 compiler and Rust. Python is only for the charts.

```
make test
pip install -r requirements.txt
make results     # about a minute; rebuilds the tables and charts
```

`cpp/` and `rust/` hold the same program. `make test` checks each one, then checks that both print exactly the same numbers.

## Limits

- The jump size, the jump rate and the 50% shock are chosen, not measured from a market.
- The importer example keeps the 3% rate and 20% volatility. Real cover on the Egyptian pound would be priced very differently, and may not be on sale.
- The seller knows the true volatility and trades for free. Real hedging is harder.
- This is a study of the maths, not advice to buy or sell options.

## Sources

- Black and Scholes (1973), and Merton (1973, 1976), on pricing with smooth prices and with jumps
- Goldman, Sosin and Gatto (1979) on lookback options
- Kemna and Vorst (1990) on Asian options
- Rubinstein and Reiner (1991) on barrier options
- West (2005) on computing the normal distribution

Built with Claude as a coding assistant.

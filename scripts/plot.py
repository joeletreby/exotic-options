from pathlib import Path

import pandas as pd
from style import BLUE, GREY, ORANGE, plt

R = Path(__file__).parents[1] / "results"
d = pd.read_csv(R / "hedges.csv")
fig, axes = plt.subplots(1, 2, figsize=(8.4, 4), sharey=True)
for ax, option in zip(axes, ["Ordinary call", "Up-and-out call"]):
    for market, color, label in [("smooth", BLUE, "Smooth prices"), ("jumps", ORANGE, "Prices that jump")]:
        x = d[(d.option == option) & (d.market == market)]
        ax.plot(x.rebalances, x.sd, color=color, marker="o", ms=5, label=label)
    ax.set_xscale("log"); ax.minorticks_off(); ax.set_ylim(0, 5)
    ax.set_xticks([12, 52, 252, 1008], ["12", "52", "252", "1,008"])
    ax.set_title(option + (", dies at 120" if option != "Ordinary call" else "")); ax.set_xlabel("Times the hedge is adjusted in a year")
axes[0].set_ylabel("Typical hedging error"); axes[0].legend(loc="center left", bbox_to_anchor=(0, .6))
fig.tight_layout(); fig.savefig(R / "hedging.png")

d = pd.read_csv(R / "importer.csv")
fig, ax = plt.subplots(figsize=(8.4, 4))
covers = [("none", "No cover", GREY), ("knock-out call", "Knock-out cover (costs 1)", ORANGE), ("ordinary call", "Ordinary cover (costs 10)", BLUE)]
for i, (cover, label, color) in enumerate(covers):
    x = d[d.cover == cover].set_index("year").average_cost[["quiet", "normal", "devaluation"]]
    bars = ax.bar([j + (i - 1) * .27 for j in range(3)], x, .25, color=color, label=label)
    ax.bar_label(bars, fmt="%.0f", fontsize=9, padding=2)
ax.set_xticks(range(3), ["Quiet year", "Ordinary year", "Sudden 50% rise in the dollar"]); ax.grid(axis="x", visible=False)
ax.set_ylim(0, 205); ax.set_ylabel("Average cost, cover included"); ax.legend(ncols=3, loc="upper left", fontsize=9)
ax.set_title("What an importer pays for dollars that cost 100 today")
fig.tight_layout(); fig.savefig(R / "importer.png")

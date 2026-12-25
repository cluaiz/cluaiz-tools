# Chart kinds

First line `kind | title | unit`, then rows with commas. The unit is a sign or a short word (`₹`, `%`, `kg`) and may be left out. A name with a comma stands in quotes. An unknown value is left empty.

| Kind | Use it for | Rows |
|---|---|---|
| `bar` | Things compared; long names lie on their side by themselves | name, one or more numbers |
| `stack` | Parts inside each total | name, one number per part |
| `line` | Change over time, up to 4 lines | time, one number per line |
| `area` | Change over time of one amount | time, number |
| `pie`, `donut` | Shares of one whole; the smallest of more than 8 become "Other" | name, number |
| `scatter` | Whether two measures go together | number, number |
| `radar` | Two or three things rated on 4 to 8 points, on one scale | point, one number per thing |
| `funnel` | How many are left after each step, in order | step, number |
| `heatmap` | A pattern over two directions, such as days and hours | row name, one number per column |

- More than one number per row: the first row names the columns.
- Two measures of different size or unit are two charts, never one.
- Sort bars from large to small, unless the names have an order of their own (months, sizes).
- Over 30 rows: group them first (days into weeks), or give a table.

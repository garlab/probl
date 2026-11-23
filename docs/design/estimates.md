# Estimates: `estimate90` instead of `to`

> Implemented 23 November 2026, for 0.7.0. It replaces the `a to b` operator and
> `normal_range` with four built-ins that name the shape and show the level. The
> [reference semantics](../semantics.md#13-continuous-distributions) is
> authoritative for current behavior; the [transition](#transition) lists what
> the release after 0.7.0 removes.

## Recommendation

1. **Write an estimate as a function, not an operator.** `estimate90(5, 10)`
   replaces `5 to 10`. It's the same lognormal, 90% sure to be between 5 and 10.
2. **Show the level where it's written.** `estimate90` has it in its name;
   `estimate(lo, hi, level)` takes any other, and the level is required.
   `estimate(5, 10, 90%)` is exactly `estimate90(5, 10)`.
3. **Name the shape.** `estimate` and `estimate90` are lognormal for numbers.
   `normal_estimate(lo, hi, level)` and `normal_estimate90(lo, hi)` are normal,
   for quantities that can be zero or negative. `normal_estimate90` replaces
   `normal_range`, whose name suggested bounds as well.
4. **Keep dates as they are.** All four accept two dates or two datetimes and
   give the normal timing estimate `to` gives today.
5. **Make the change in one release, then remove the operator.** In 0.7.0,
   `a to b` and `normal_range` are compile errors that say what to write. The
   parser, the Tree-sitter grammar and the playground keep recognizing `to`
   during that release; the next one removes it.

| Before | After |
|---|---|
| `5 to 10` | `estimate90(5, 10)` |
| none | `estimate(5, 10, 80%)` |
| `normal_range(-8%, 0%)` | `normal_estimate90(-8%, 0%)` |
| none | `normal_estimate(-8%, 0%, 80%)` |
| `'2027-03-01' to '2027-03-20'` | `estimate90('2027-03-01', '2027-03-20')` |

## The problem

`1..5` and `1 to 5` look like two spellings of one thing, and they aren't:

| | `1..5` | `1 to 5` |
|---|---|---|
| What it is | The integers 1, 2, 3, 4 and 5 | A lognormal whose 5% and 95% points are 1 and 5 |
| Bounded | Yes | No: `x > 5` and `x < 1` each have a 5% chance |
| Values | Integers | Floats |
| Shape | Uniform, when queried | Lognormal for numbers, normal for dates |

Both are infix operators with the same precedence, and the language overview
listed `5 to 10` on the line after `1..6`. In English, "1 to 5" is a range, as
`1 to 5` is in Scala and `for i := 1 to 5` is in Pascal. The operator hides three
things: that the value is a distribution, its 90% level, and its shape.

The diagnostics didn't help. `for i in 1 to 5` said it couldn't loop over a
lognormal distribution, and suggested looping over `support(…)`, which a
continuous distribution doesn't have.

`to` comes from Squiggle, where a range is a function call, so the two can't be
confused. Probl has `..`, so they can.

## The four built-ins

| Built-in | Shape for numbers | Level |
|---|---|---|
| `estimate90(lo, hi)` | Lognormal; both ends positive | 90% |
| `estimate(lo, hi, level)` | Lognormal; both ends positive | `level` |
| `normal_estimate90(lo, hi)` | Normal | 90% |
| `normal_estimate(lo, hi, level)` | Normal | `level` |

**The level is a central interval.** `lo` is the `(1 − level) / 2` quantile and
`hi` the `(1 + level) / 2` quantile: at 90%, the 5% and 95% points. The level is
a probability strictly between 0 and 100%. A literal level is checked like any
probability argument; `0%`, `100%` and a value from a distribution outside that
interval are domain faults. The ends need `lo < hi`.

**The level is positional.** Every other distribution takes its parameters by
position, `normal(mean, sd)` and `triangular(lo, mode, hi)` among them, and
hover shows the parameter's name. A required named argument would be a new
kind of argument for one function.

**The shape is in the name, never chosen from the values.** Choosing a normal
when an end is zero or negative would change an estimate's shape when a
parameter crosses zero. `estimate` keeps the lognormal's errors: an end that
isn't positive is a domain fault, whose help names `normal_estimate90`.

**`estimate90` has a name of its own because 90% is the convention.** Squiggle,
Guesstimate and most calibration training use 90% intervals, so most estimates
are written at that level. The digit follows `log10` and `exp2`.

## Dates and datetimes

Calendar positions have no zero, so a lognormal would mean nothing: dates and
datetimes are normal in all four built-ins, as `to` is today. Two dates give a
normal on calendar-day positions rounded to whole days; two datetimes give a
continuous elapsed time rounded to nanoseconds.

The level applies to the continuous normal **before rounding**, as `to`'s 5%
and 95% points do today. Rounding to whole days moves the share near the ends:
for `estimate90('2027-01-01', '2027-01-10')`, a date before the first has a
3.38% chance, not 5%. Defining the level on the rounded dates instead would
need a different normal for each width, and the difference shrinks as the
estimate widens. The reference and hover say which definition applies.

## Transition

In 0.7.0:

- `a to b` is a compile error, *"`a to b` is now written `estimate90(a, b)`"*,
  with help that it's 90% sure to be between them and that `a..b` is the
  integers from a to b. The operator still parses, so the error is precise.
- `normal_range`, called or used as a value, is a compile error that names
  `normal_estimate90`. A program's own `normal_range` function still works.
- `estimate(lo, hi)` without a level says to give one or write `estimate90`.
- Looping over a continuous distribution no longer suggests `support(…)`.
- Hover and completion no longer describe `to` as a keyword.
- The Tree-sitter grammar, its fixtures and the playground's highlighter are
  unchanged: the compiler still parses `to`, and the grammar is released
  separately.

In the release after 0.7.0, the parser, the grammar (in a grammar release) and
the playground's highlighter drop `to`. `to` was never reserved, so programs
that use it as a name keep working.

## Alternatives considered

- **Keep `to` and improve the messages.** Cheaper, and keeps Squiggle's
  notation, but code still reads like a range.
- **`estimate(lo, hi)` with 90% by default.** The level would be hidden again,
  in a different place.
- **`lognormal_range` beside `normal_range`.** "Range" is the word that causes
  the confusion.
- **Choose the shape from the sign of the ends.** An estimate would change shape
  when an end crosses zero.
- **A named `level:` argument.** Discussed above.

## Validation

- `estimate90(a, b)` builds the same law as `a to b` did: the examples print the
  same output, including sampled ones with their seeds.
- `estimate(a, b, 90%)` equals `estimate90(a, b)` exactly, for numbers, dates
  and datetimes, and `normal_estimate(lo, hi, 90%)` equals `normal_estimate90(lo, hi)`.
- At 50% and 99%, `quantile` of each built-in returns its ends at the matching
  probabilities.
- Levels of 0%, 100%, outside the probabilities, and from a distribution that
  reaches them, are errors; so are ends in the wrong order, and an end that
  isn't positive for the lognormal ones.
- `a to b` and `normal_range` give their errors with help; a program's own
  `normal_range` function still runs.

# Probl reference semantics

> Reference contract, updated October 2026. This document is normative for the engine. Where it disagrees with the [language overview](language-overview.md), this document wins. It resolves findings D1–D3, I1 and I2 of the [project audit](design/project-audit.md). Continuous distributions (D6) and sampling (D4), with exact updates for conjugate priors, are in sections 13 and 14, and data read from files in section 15; loops and recursion that cycle are solved as in sections 6 and 10 (D5); what is still open, such as particles, is listed in section 16.

## 1. Values and types

| Type | Values | Notes |
|---|---|---|
| `bool` | `true`, `false` | **Facts.** Comparisons of settled values, `and`/`or`/`not`, `in`, pattern tests |
| `prob` | a number from 0 to 1 | **Probabilities.** Checked finite values in `[0, 1]`; a parameter, not an event |
| `int` | arbitrary-precision whole numbers | Exact arithmetic, bounded by host resource limits |
| `float` | IEEE 754 binary64 numbers | Arithmetic on probabilities gives floats |
| `complex` | `complex(re, im)` | Two finite floating-point components; never an implicit probability |
| `str`, `date`, `datetime`, `duration`, `squared_duration`, `list[T]`, `map[K, V]`, `bag[T]`, `set[T]`, records, enums, functions | | |
| `dist[T]` | a distribution over `T` | Dice, `one_of`, `bernoulli`, counts, `roll`, `simulate`, continuous distributions (section 13), and operations on distributions |

All values are immutable: assigning or passing a collection gives an independent copy.

**Percentages and conversion.** `33%` is numeric notation for `0.33`: both have type `float`. This applies to all percentages, including `0%`, `100%`, negative percentages and percentages above 100%. There is no type selection based on a number's value.

`prob(x)` explicitly constructs a probability from a finite number in `[0, 1]`, a boolean (`false` becomes 0, `true` becomes 1), or an existing probability. Invalid ranges, nonfinite values and other types are errors. It neither clamps nor draws nor lifts over distributions. `P(d)` queries a boolean distribution (`dist[bool]`) only. Scalar booleans, probabilities and numbers are errors: use `prob(fact)` for a 0/1 conversion and `report fact` to aggregate across worlds.

A numeric value is implicitly converted wherever `prob` is expected: `let p: prob = rate`, `fn f(p: prob) { ... }; f(rate)`, and `binomial(n, rate)` all accept a numeric `rate`. Conversion checks that the value is finite and within `[0, 1]`; it never clamps. Numeric literals can be checked during compilation; variables, named constants and calculations are checked when evaluated. The source value keeps its type: `let rate = 33%; let p: prob = rate` leaves `rate` a float and makes `p` a probability.

The same context applies to typed return values, record fields, collection element types, branching conditions, `chance` weights and `score`. Container annotations convert their contents recursively without modifying the source container. Expected types propagate through the result branches of `if`, `chance`, `match` and blocks; for example, `score if sick { 95% } else { 8% }` supplies probability context to both branches. Booleans still require explicit `prob(fact)` in a probability parameter. A distribution is not converted to a scalar probability; existing lifting rules for built-ins still apply to its individual outcomes. Data schemas validate and construct their declared types when loading input.

Probabilities widen to floats in numeric contexts. Ordinary arithmetic (`p + q`, `p * q`, `1 - p`, negation) returns numbers; it never chooses a probability type based on the result's range. Booleans never implicitly become probabilities or numbers. Neither probabilities nor numbers implicitly become booleans. Logical operators do not convert raw numbers: `0.33 and 0.5` is an error. Actual probabilities compose as independent Bernoulli recipes: `prob(0.33) and prob(0.5)` is `prob(0.165)`. This specifies independent trials, rather than inferring a joint probability for previously bound events.

`one_of` maps have two explicit modes: all-numeric weights are relative (including percentage notation), while all-`prob` weights are absolute and must sum to one. Relative weights are normalized after scaling by their largest weight, so a finite common scale does not erase the distribution when the unscaled sum overflows. At least one weight must be positive. Extremely small normalized weights can still underflow in floating-point arithmetic. Mixing the modes is an error. Thus `one_of([true: 33%, false: 33%])` is a fair choice; `one_of([true: prob(33%), false: prob(33%)])` fails.

**Ints and floats in declared types.** A declared type is the type the value has. An int becomes a float wherever a float is declared, if a float holds the same number: `let z: float = 1` makes the float `1.0`, and `typeof z` is `"float"`. No float holds `2^53 + 1`, so `let x: float = 2^53 + 1` is an error. A float never becomes an int where an int is declared, even a whole one: `let n: int = 4 / 2` is an error, whose help suggests `4 div 2`, `round`, `floor` or `int(…)`. `/` always gives a float, and whether it's whole can differ between worlds. This applies to declared bindings, assignments, parameters, returns, record fields and, recursively, the contents of typed containers: `let ys: list[float] = [1, 2]` is `[1.0, 2.0]`. An int computed from a continuous draw, like `floor(x)`, is a whole float's value, so it converts to a float wherever `floor(x)` can be computed. A named record fits an anonymous record type only if none of its fields converts: with `type Point = {x: int}`, `let q: {x: float} = Point {x: 1}` is an error, since `q` couldn't be a `Point`.

A declared `dist[T]` converts a distribution's outcomes, and every outcome it can have must convert, decided at the declaration from the distribution itself: `let d: dist[float] = d6` has the outcomes 1.0 to 6.0. A distribution whose outcomes are all listed converts each one, however small its weight, so `one_of([1, 2^60 + 1])` can't be a `dist[float]`. A count law is decided from its parameters, whether it's listed or too broad to list. Its far tail, the last 1e-18 that a listing cuts off, isn't an outcome, so it converts to a `dist[float]` if its outcomes past 2^53, where floats start skipping ints, have a chance below 1e-18 together: exactly for `geometric`, and by a Chernoff bound for `poisson` and `binomial`, which is only ever too strict. `poisson(3)`, `geometric(0.5)` and `geometric(1e-12)` convert; `geometric(1e-16)`, which passes 2^53 four times in ten, is an error whose help suggests `dist[int]`. Converting to `dist[prob]` allows no tail: every outcome must be from 0 to 1, as for `binomial(1, p)`. A converted law keeps its law, so its queries answer as the source's do, with floats for `quantile`, `median` and `support`, and `pmf` 0 at an int no float holds; when sampling, a draw no float holds is drawn again. A distribution with unresolved weight and no law to say what it is, as a `simulate` can leave, can't convert its outcomes: what's unresolved can't be checked.

`int(x)` and `float(x)` convert explicitly. `int(x)` takes an int, or a float that's exactly a whole number, and never rounds: `int(2.0)` is 2, and `int(2.5)` is an error. `float(x)` takes an int, a float or a probability, and rounds an int to the nearest float: `float(2^53 + 1)` is `2^53`. Both lift over a finite distribution's outcomes. Neither parses text: `int("42")` is an error.

**Integer built-in arguments.** A built-in's integer arguments take an int, as a declared `int` does, and never a float, even a whole one: sequence positions, range bounds, repeat/roll/bag counts, date components and offsets, and the arguments of `factorial`, `choose` and the other integer functions. Thus `xs.get(1.0)` and `factorial(5.0)` are errors, whose help suggests `int(…)` or rounding; `factorial(int(5.0))` works. Booleans, strings, probabilities and complex values are never ints.

Conversion is requested by the receiving context, not inferred from a value's magnitude. `let n = 1; let x: float = n` leaves `n` an int and makes `x` a float. Ordinary mixed numeric arithmetic retains its existing float behavior. Literals in declared contexts are checked during compilation: `let n: int = 2.0`, `let n: int = 2.5` and `let x: float = 9007199254740993` are errors before the program runs. Computed values and built-in arguments are checked at runtime. A failed conversion stops execution with an error, including when it occurs in one probabilistic world or a lifted distribution outcome, and in either failure mode (section 11): a declared type is a contract, not a fault of the values. It does not condition the model by discarding that outcome. Integer size, memory, work and operation-specific bounds still apply. Exactness refers to the stored binary64 value, which may already have rounded during parsing or earlier arithmetic. Input-file schemas retain their format-specific parsing rules (section 15).

**Numbers compare by value.** `==` compares numbers by value, whatever their kind, at any depth: `1 == 1.0`, `[1] == [1.0]`, `{x: 1} == {x: 1.0}`, `[50%] == [prob(0.5)]` and `[1] == [complex(1, 0)]`. The comparison is exact: an int equals a float only if the float holds that int, so `[2^60 + 1] != [2.0^60]`. Map keys, set elements and bag elements follow `==` for membership, indexing, lookup, insertion and removal: `1` and `1.0` are one key, so `[1.0: "a"].contains(1)` is true and `get([1: "a"], 1.0, "absent")` returns "a", at any depth: `[[1, 2]: "a"][[1.0, 2.0]]` is "a". Adding a key the same as one already there keeps that key and replaces its value, as a repeated key in a literal does: `[1: "a", 1.0: "b"]` is `[1: "b"]`, and `bag(1, 1.0)` prints as `bag [1: 2]`. Worlds keep their types: world merging, memoization and a distribution's outcomes tell `1` from `1.0`, so `typeof` can report `int 50.00% · float 50.00%`.

**Collection literals take their kind from the declared type.** Where the compiler knows the declared type, `[…]` is a list, or a set or bag of its items where that kind is declared, and `[k: v, …]` is a map, or a bag where a bag is declared, each value giving its key's count, which must be an int that isn't negative: `let b: bag[int] = [1, 1, 2]` and `let deck: bag[str] = ["A": 4, "K": 4]` are bags. The kind is chosen before any element is looked at, and the kind's type gives the elements theirs. The declared type reaches a literal through bindings, assignments, returns, parameters of a function called by name, record fields, the keys and values of other literals, and the results of `if`, `match`, `chance` and blocks. Through a function value, or in a `with` on a record whose type the compiler doesn't know, a literal is a list. An existing collection never changes kind: `let xs = [1, 2]; let b: bag[int] = xs` is an error, whose help suggests `bag(...xs)`.

**Constructors and spreading.** `list(1, 2)`, `set(1, 1, 2)` and `bag(1, 1, 2)` build from their arguments as values, without lifting or drawing distribution recipes. With no arguments they are empty. Sets discard equal elements, with numeric equality at any depth, keep the first representative and iterate in value order; `len`, `contains`, `in` and `keys` are supported. Counts in a bag-typed mapping literal must always be nonnegative ints.

**Bare collection annotations.** `set`, `list`, `map` and `bag` choose and check the collection kind, while their element types come from their contents: `let x: set = [1, 2, 1]` gives `set(1, 2)` with `typeof x == "set[int]"`, and `let m: map = [1: "a"]` gives `"map[int, str]"`. They work in bindings, parameters, returns, record fields and nested types such as `list[set]`, with the same literal context rules as parameterized types. They do not convert elements or fix their types for later assignments: `var x: set = [1]; x = ["a"]` is allowed, and then reports `"set[str]"`. An existing collection still cannot change kind implicitly. Empty collections report `unknown` for unobserved element types. Write `set[int]`, `list[int]`, `bag[int]` or `map[int, str]` to constrain and convert the contents. As with `list[int]`, a bare `list` also accepts integer ranges without materializing them. Input data schemas still require explicit element types.

`...xs` spreads an iterable in an item literal or a call to `list`, `set`, `bag`, `min` or `max`, including through a built-in function value. It uses `for` order: lists and ranges in sequence, strings by character, maps as `[key, value]` pairs, sets once per element and bags repeated by count. Sources are evaluated and expanded once, left to right; expansion obeys collection and work limits. A distribution cannot be spread, and user functions do not accept spreads. `max(...[d6, 3])` retains ordinary lifting; constructors keep recipes. In a typed literal, spread sources are ordinary values and the declaration checks their expanded elements.

For the transition release, a constructor given one collection as its only written argument is an error. Use `bag(...xs)` for its items, a bag-typed mapping literal for counts, or `set(...[xs])` to hold one collection. Spread-produced arguments are exempt, so `list(...[[1]])` is `[[1]]`. There is no named count argument and an existing map of counts does not convert automatically.

Sets print as `set(1, 2)`, with a spread for a singleton collection during the transition. Bags print compact counts as `bag [1: 2, 2: 1]`, or `bag []`. Bag display is not source code; write `let b: bag = [1: 2, 2: 1]` to build that value. Counts are never expanded just to print.

Typed map conversion rejects keys that become identical instead of silently overwriting an entry. Typed bag conversion combines counts for identical converted elements; distribution conversion combines their weights. Original containers keep their original types and values.

**Union annotations.** `A or B` is allowed in bindings, parameters, returns, record fields and container arguments, for example `list[int or str]`. Parentheses can group types. Nested unions are flattened and identical members removed, including identical container types whose inner unions have a different written order. The compiler rejects two distinct types of the same container kind (`list`, `set`, `bag`, `map` or `dist`) in one union. It also rejects record alternatives with the same field names unless both are named types. These checks apply recursively to elements, map keys and values, outcomes and record fields, following recursive named types without looping. `list[int] or list[str]` is therefore invalid; `list[int or str]` also allows mixed lists. Declarations are never silently widened to make an invalid union valid.

A scalar already fitting a union member is kept. Otherwise an int or prob converts to `float` if that member is present, then an int or float may convert to `prob`; exactness and probability-range checks still apply. A float never becomes an int implicitly. Containers select the union's single member of their kind and apply these rules to each part. Named records keep their identity, and cannot fit an anonymous type if any field would convert. Lazy distributions retain the outcome-conversion checks above; a union does not make checking retained outcomes sufficient. Conversion failure is a language error in both execution modes and failure modes.

A bracket literal chooses its kind before checking elements. If the union contains its default kind (list for `[…]`, map for `[key: value]`), that kind wins. Otherwise exactly one compatible kind must remain: item literals can also be sets or bags, and mapping literals can also be bags. `set[int] or bag[int]` with an item literal, even `[]`, is an error asking for an explicit constructor. If the chosen kind's elements fail, no other kind is tried. Existing collections keep their kind. Context through function values remains as described above; when union receiver types disagree about a nested field or indexed element's type, an explicit constructor chooses its collection kind. Input data schemas continue to require a concrete, non-union type at every position.

**Runtime type inspection.** `typeof e` evaluates `e` once and returns a `str` describing the resulting value's runtime type. It is a reserved prefix operator, not a function; `typeof(e)` works by grouping its operand. Calls, indexing and field access bind more tightly; every binary operator binds less tightly. Thus `typeof x == "int"` compares the type string, and `typeof (x + 1)` inspects the sum. An operand's errors and effects still occur: `typeof (1 / 0)` fails, and `typeof f()` calls `f`.

The operator inspects distribution objects themselves, without drawing, normalizing or lifting over their outcomes. `typeof d6` is `"dist[int]"`, `typeof (d6 > 3)` is `"dist[bool]"`, and `typeof normal(0, 1)` is `"dist[float]"` even in enumeration mode. A direct inspection of a delayed conjugate variable, `typeof p`, returns `"float"` without forcing its draw or preventing later exact updates. Computing an operand such as `typeof (p + 0)` still needs `p`'s value; a function call that reads `p` has its ordinary effects too.

| Value | Type description |
|---|---|
| Primitive values | `bool`, `int`, `float`, `prob`, `complex`, `str`, `date`, `datetime`, `duration`, `squared_duration` |
| An integer range, a function, the unit value | `range`, `fn`, `()` |
| Lists, maps, sets and bags | `list[T]`, `map[K, V]`, `set[T]`, `bag[T]`, recursively describing their current contents |
| Finite distributions | `dist[T]`, describing retained outcomes; unresolved mass provides no additional type information |
| Scalar continuous distributions | `dist[float]`; a scalar continuous component of a finite mixture contributes `float` to the mixture's outcome type |
| Multivariate normal | `dist[list[float]]`; a component of a finite mixture contributes `list[float]` |
| Named records and enum variants | Their declared type name, such as `Fighter` or `Market` |
| Anonymous records | Field descriptions in name order, such as `{a: int, b: dist[int]}` |

An empty collection has `unknown` in each unobserved type position: `typeof []` is `"list[unknown]"`. Different observed types form a union, without numeric promotion: `typeof [1, 2.0]` is `"list[int or float]"`. Types of the same container kind merge recursively: `[[], [1]]` is a `list[list[int]]`, and `[[1], ["a"]]` a `list[list[int or str]]`. Anonymous records with the same field names merge their field types, and named records with those fields merge into an anonymous description if one is present; distinct named records otherwise stay distinct. Union descriptions use a fixed order, independent of element order. `unknown` is a descriptive marker, not an annotation type. `list[dist[int]]` and `dist[list[int]]` remain distinct. Inspection uses runtime contents, not annotations or a static type inference pass, so type strings may differ between worlds or after a collection changes. Traversal and structural merging respect work and string budgets, and are limited to 64 levels of value nesting.

**Dates and the execution snapshot.** A `date` is an immutable day in the proleptic Gregorian calendar, from **0001-01-01 through 9999-12-31**, stored as an integer day offset from 1970-01-01. It contains no time, timezone or locale. A single-quoted literal such as `'2027-01-31'` is checked during compilation. `date(year, month, day)` builds from three ints; `parse_date(s)` explicitly parses exactly ten ASCII characters in `YYYY-MM-DD` form at runtime. `date(datetime)` explicitly drops the normalized clock fields; `date(date)` is identity. Text requires `parse_date`. Invalid dates are rejected rather than normalized. Single quotes never contain strings, escapes or interpolation, and must close on the same line. Date literals work in `match` patterns. Nested dates print with single quotes; scalar display and `str` keep unquoted ISO text. File readers use the same date validation, after their usual trimming of non-string fields. Dates compare chronologically and have exact identity as map keys and distribution outcomes.

`day_of_year` returns the 1-based ordinal day; `quarter` returns 1–4. `iso_week` returns 1–53 and `iso_week_year` returns the associated year. ISO weeks start Monday; the first contains January 4 (equivalently the first Thursday), so the week year may differ from the calendar year. All four accept dates and datetimes, inspecting normalized calendar fields. See the [ISO calendar convention](https://docs.python.org/3/library/datetime.html#datetime.date.isocalendar).

`uniform(lo, hi)` accepts two dates with `lo <= hi` and returns a discrete uniform distribution over every calendar day, endpoints included. `estimate90(lo, hi)` accepts two dates with `lo < hi`: a normal law on calendar-day positions whose underlying 5% and 95% points are the endpoints, rounded to whole days. `estimate(lo, hi, level)` puts the endpoints at the `(1 − level) / 2` and `(1 + level) / 2` points instead, and `normal_estimate90` and `normal_estimate` give the same laws as `estimate90` and `estimate`. The level applies before rounding, so the rounded share outside the endpoints can differ from it: `estimate90('2027-01-01', '2027-01-10')` is before its first date with probability 3.38%. Outcomes use the probability of each day's centered unit-width bin; this avoids dependence on an arbitrary epoch. The finite law retains days through at least nine standard deviations, renormalizing after omitting less than 1e-18 total tail probability. If the probability outside years 1–9999 exceeds 1e-18, construction raises `DomainError`; smaller tails are omitted. Enumeration and sampling use the same retained law. Construction respects outcome and work limits, and mixed date/numeric endpoints are rejected. Numeric `uniform` and the lognormal `estimate90` retain their numeric meanings.

**Datetimes.** `datetime` is an immutable Gregorian date and clock time, stored as an integer day and integer nanosecond within that day, without timezone metadata. Its literal is `'YYYY-MM-DDTHH:MM:SS'`, with an optional decimal fraction of one to nine digits and an optional uppercase `Z` or `±HH:MM`. Explicit offsets are subtracted to normalize to UTC, then discarded; no suffix keeps the written fields. Offset hours are 00–23 and minutes 00–59. `Z`, `+00:00` and `-00:00` normalize identically. Both input and normalized dates must be within years 1–9999. Hours are 00–23 and minutes/seconds 00–59; leap seconds, named zones, lowercase separators and omitted seconds are rejected. No host timezone or daylight-saving rule is consulted.

`datetime(y, m, d, hour, minute, second, nanosecond?)` builds from ints; nanoseconds default to zero. `parse_datetime(text)` uses the literal grammar at runtime and raises `ConversionError` for invalid input. Input schemas use the same parser. Comparisons and collection identity retain all nanoseconds after normalization. No implicit conversion relates a date, datetime, number or string. Printing uses canonical fields without an offset, trimming trailing fractional zeroes; nested displays add single quotes. `datetime(date)` explicitly converts a date to midnight; `datetime(datetime)` is identity. Both constructors lift over finite distributions. `now` is a datetime snapshot supplied by the host, and `today` is its date.

`add_days`, `add_months`, `add_years`, `add_workdays`, `start_of_month` and `end_of_month` accept either kind and preserve any clock fields; holidays are still dates. `year`, `month`, `day`, `weekday` and `is_workday` also accept datetimes. `hour`, `minute`, `second` and `nanosecond` extract clock components. `add_hours`, `add_minutes`, `add_seconds` and `add_nanoseconds` shift datetimes by exact integer counts, with checked bounds. Each day has 24 hours. Subtracting two datetimes returns an exact duration. Adding or subtracting a duration rounds the resulting datetime to the nearest nanosecond, with ties toward the earlier datetime; calendar bounds are checked. The duration itself retains its fractional precision. Datetime operators do not assign a unit to a bare number. Constructors, parsers and transformations lift over finite distributions.

`uniform(a, b)` with datetime endpoints samples a continuous elapsed interval `[a, b]`, then rounds to the nearest nanosecond, ties earlier. This is a quantized continuous uniform law: endpoint nanoseconds have half-width bins, unlike the discrete uniform over whole dates. Equal endpoints give that datetime. `estimate90(a, b)` uses a normal elapsed-time law whose underlying 5% and 95% points are `a` and `b`, then applies the same rounding; it requires `a < b`. `estimate(a, b, level)` and the normal estimates work as they do for dates. Both preserve the exact calendar origin and work in enumeration, sampling, and typed statistical queries. Mixed date/datetime endpoints require an explicit conversion. Probability outside years 1–9999 at the CDF's precision is rejected, as for analytic datetime arithmetic.

`date(arrival)` and `datetime(day)` also project analytic calendar values. `hour`, `minute`, `second` and `nanosecond` can project analytic datetimes while retaining their latent identity, so observations of a field condition the original forecast. Clock fields split coarse unit boundaries at CDF precision, respecting the analytic piece and work limits; a broad forecast queried at very fine clock resolution can require sampling. Calendar origins and rounding thresholds stay in integer-sized nanosecond coordinates until the CDF inversion, preserving boundaries even for one-nanosecond forecasts near midnight.

**Durations and time dimensions.** A `duration` represents signed elapsed time. A `squared_duration` represents time squared, as returned by variance. Single-quoted literals use `w`, `d`, `h`, `m`, `s`, `ms`, `us` or `ns`, with `^2` on each component for squared time: `'1h 30m'`, `'-0.5ns'`, `'0.25s^2'`. A leading minus applies to the entire literal. Components are nonnegative decimal numbers separated by single spaces; all components must have the same dimension. Months and years are calendar operations, not fixed durations. Days contain exactly 24 hours and weeks seven days.

`weeks(n)`, `days(n)`, `hours(n)`, `minutes(n)`, `seconds(n)`, `milliseconds(n)`, `microseconds(n)` and `nanoseconds(n)` construct durations. Counts can be ints or floats; they are not rounded to whole units. `parse_duration(text)` parses runtime text and returns either duration type according to its units. Input schemas support both types. Whole base-unit magnitudes (nanoseconds or nanoseconds squared) are exact integers under the integer resource limits; fractional magnitudes use finite binary64. Nonzero literals too small for that representation are rejected rather than silently becoming zero. Thus `sd([t, t + '1ns'])` can be `'0.5ns'`. Normalization gives equivalent units the same identity in sets, maps, comparisons and distributions. No implicit conversion to an untyped number exists.

Continuous delays work in both execution modes: `let x ~ normal(30, 5); let finish = start + x * '1m'` produces datetimes. Enumeration retains the delay's time dimension, the exact calendar origin, and a lazy nanosecond-rounding transform. It evaluates deadline comparisons and equality through the rounded bins' CDF boundaries, preserving the draw's identity through observations and `simulate`; it does not enumerate the nanoseconds. Reports and queries on `simulate` forecasts retain typed means, quantiles, SDs and variances. Narrow rounded supports use bin sums at the CDF’s precision for moments, including rare rounding jumps in unbounded laws; wider supports use bounded numerical quadrature at relative tolerance `1e-10` (moments are unavailable if it does not converge). Quantiles and event probabilities use CDFs directly. As with other analytic transforms, arithmetic whose functions cannot be combined analytically requires sampling; this includes subtracting independently rounded datetimes or composing another fractional delay after rounding. Sum the numeric delays before applying them when a single final rounding is intended. Analytic datetime arithmetic rejects ranges with representable probability outside years 1..9999; it neither clamps nor renormalizes them. Numerically underflowed tails follow the underlying continuous CDF's precision.


Addition, subtraction, ordering, `sum` and `abs` preserve matching dimensions. Multiplication or division by a scalar preserves the dimension; multiplication of two durations and squaring a duration produce squared duration. Dividing squared duration by duration produces duration. Dividing matching dimensions produces a numeric ratio: `d / '1s'` is explicitly seconds and `v / '1s^2'` is explicitly seconds squared. `sqrt` of a nonnegative squared duration returns duration. Other dimensional powers and mixtures are rejected. A duration added to a date must be a whole number of 24-hour days. Subtracting two dates returns an exact signed duration, with each calendar day represented as 24 hours; `(a - b) / '1d'` explicitly gives a numeric day count. Bare integer offsets still shift dates by calendar days.

`div` and `mod` require two matching time dimensions. `a div b` returns an `int` quotient rounded toward negative infinity; `a mod b` returns a remainder with the same time dimension and the divisor's sign (or zero). Thus `'90m' div '1h'` is `1`, `'90m' mod '1h'` is `'30m'`, and `'-90m' div '1h'` is `-2` with remainder `'30m'`. Two squared durations follow the same rules. Whole base-unit operands use exact integer arithmetic; fractional magnitudes follow the numeric floating-point rules. Division or remainder by zero raises `DivisionByZero`; integer size and work limits apply. Neither operator accepts a bare numeric operand or implicitly assigns an origin to a date or datetime. Use `(value - origin) mod step` for an offset and `value - ((value - origin) mod step)` to round down to a boundary relative to an explicit origin, using a positive step.

`now` and `today` are shadowable constants supplied by the host once per execution, of type `datetime` and `date` respectively. All worlds, sampling batches, threads, calls and nested `simulate` evaluations see the same snapshot. The engine and compiler never read the clock. The CLI and JavaScript wrapper capture a UTC datetime and derive its date. `--now DATETIME` (or the request's `now`) accepts the datetime literal grammar, including offset normalization; `--today YYYY-MM-DD` (or `today`) alone supplies midnight. If both are supplied their normalized calendar dates must agree. The REPL keeps one snapshot across the session, including input reloads. The library offers `Options::now(DateTime)` and `Options::today(Date)`; the engine has corresponding `now` and `today` fields and derives either omitted component. Hosts supplying neither get a language error when a constant is evaluated. `Outcome::now()`, `Outcome::today()`, WASM responses and structured report `run` metadata record both canonical values, or null without a snapshot. CLI `--stats` prints them. Reproducibility includes the snapshot, source, data, environment, seed and engine version. Calling or assigning these constants is a compile error unless a program binding shadows the name.

**The environment.** `env` is a shadowable constant of type `map[str, str]`: the environment variables, by name, supplied by the host once per execution, like `today`. Every world, sampling batch, thread, function call and nested `simulate` sees the same map, and a program can't change it: assigning to an unshadowed `env`, to one of its entries, or calling a method that changes it in place, such as `env.insert(…)`, is a compile error, and no built-in sets an environment variable. `var copy = env` makes a copy that can change, as any map does. Values are text: `env.get("REGION", "eu")` gives a default for a variable that isn't set, `"REGION" in env` says whether it is, and `env["REGION"]` is a `MissingKey` fault when it isn't. There is no conversion from text to numbers yet; `parse_date(env.get("START", "2026-01-01"))` reads a date. The engine and compiler never read the process's environment, and `Options.env` is empty unless the host gives variables. The CLI captures its whole environment when it starts, leaving out variables whose name or value isn't valid UTF-8, and `probl run --env NAME=VALUE` sets a variable in place of the process's. The REPL keeps one snapshot for its session. A JavaScript host gives variables with the request's `env` object; the playground gives none, so `env` is empty there. `env()` is a compile error.

Date transformations return values without changing their arguments and lift over finite distributions. Results outside the supported date range are errors.

| Operation | Contract |
|---|---|
| `d + n`, `d - n` | Shift by `n` calendar days, where `n` is an int. `n + d` also works. |
| `a - b` for two dates | An exact signed duration in whole 24-hour days. Divide by `'1d'` for a numeric day count. |
| `days(n)`, `weeks(n)` | Construct fixed durations of `n` 24-hour days or `n` seven-day weeks, without rounding. |
| `add_months(d, n)`, `add_years(d, n)` | Shift by an integer number of calendar months or years, clamping the day to the target month's last valid day. Negative and zero counts are allowed. |
| `start_of_month(d)`, `end_of_month(d)` | First or last date of the same calendar month. |
| `year(d)`, `month(d)`, `day(d)` | Integer components; month and day are one-based. |
| `weekday(d)` | An English name from `"Monday"` through `"Sunday"`. |
| `is_workday(d, holidays?)` | Whether `d` is Monday–Friday and absent from the optional holiday list. |
| `add_workdays(d, n, holidays?)` | Move by `n` open weekdays, excluding the starting date. Negative counts go backwards; zero returns the starting date even if closed. |

The holiday argument must be a list of dates. Order and duplicate dates do not matter, weekend entries do not remove extra weekdays, and no national or regional holidays are implicit. Workday counts use checked integer conversion. Weekday-only shifts take constant time; explicit holiday calendars require work proportional to sorting and scanning their entries, charged to the work and collection budgets.

Clamping makes month/year arithmetic non-invertible and non-associative: January 31 plus one month plus one month can give March 28, whereas January 31 plus two months gives March 31. Recurrences should derive each occurrence from the original anchor. There is no generic fixed-length `months(n)` or `years(n)` duration. This follows the default constrained arithmetic of [Temporal.PlainDate](https://tc39.es/proposal-temporal/docs/plaindate.html#add); the supported year range matches [Python's date](https://docs.python.org/3/library/datetime.html#date-objects).

**Text and sequences.** Strings are immutable, valid Unicode text stored as UTF-8. Source files and text data use UTF-8; malformed input is an error. There is no separate character type. String length, indexing, iteration, slicing, `chars`, `split(s, "")` and `reverse` all use **Unicode scalar values**, with each element represented by a one-scalar string. This is neither byte indexing nor grapheme-cluster indexing: `len("🙂")` is 1, `len("🇫🇷")` is 2, and `len("é")` is 2 (an `e` followed by a combining acute accent). Slicing and reversal can separate combining marks or emoji components while always preserving valid UTF-8. Grapheme segmentation is not currently exposed; see [Unicode text segmentation](https://www.unicode.org/reports/tr29/) for the distinction.

Equality, hashing, substring search and prefix/suffix tests compare exact text, without normalization or case folding. Precomposed `"é"` and decomposed `"é"` are distinct map keys and distribution outcomes. Ordering is lexicographic Unicode scalar order, not locale collation. `upper` and `lower` use the Rust standard library's Unicode mappings, independent of locale, and can change length: `upper("ß")` is `"SS"`, and `lower("İ")` is an `i` followed by a combining dot. Native and WASM builds use the same Rust Unicode tables; updating the toolchain can update those tables. No transformation mutates its input.

Strings, lists and ranges are ordered sequences. `slice(xs, start, end)` selects positions from `start` inclusive to `end` exclusive; `slice(xs, start)` defaults `end` to `len(xs)`. Bounds use checked integer conversion and must satisfy `0 <= start <= end <= len(xs)`. Invalid types or bounds are errors: there are no negative offsets, clamping or step arguments. Equal bounds produce an empty result, including at the sequence's length. A string slice is a string, a list slice is a list, and a range slice stays a compact range without materializing its elements. Empty range slices are represented as `0..-1`. Maps and bags do not support slicing. String indexing and slicing scan UTF-8 in linear time with constant auxiliary space; they do not allocate a character array. Sequence `[]` access and assignment, sequence `get`, list `insert`/`remove`, and sequence `slice` share the same check: a position is an int, so `[10, 20][1]` and `[10, 20].get(1, -1)` both return 20, and `[10, 20][1.0]` is an error. A sequence `get` fallback handles an out-of-range integer position, including a negative position; a fractional or nonnumeric index is always an error, even for an empty list. Access without a fallback rejects out-of-range positions. Map keys and bag elements retain their own key semantics.

**Sequence capabilities.** `get(xs, index, default?)` works for lists, ranges and strings. Strings return a one-scalar string, matching `[]`; ranges retain exact integer indexing without materialization. Map lookups use typed keys. Bag lookup is a count: every key has a defined count, zero when absent, so a supplied default is never used.

| Operation | List | Range | String | Map / bag |
|---|---|---|---|---|
| `len`, `contains` | Yes | Yes | Yes | Yes; membership compares numbers by value |
| `get` | Indexed item | Indexed integer | Indexed Unicode scalar | Value / count |
| `slice` | List | Compact range | String | Unsupported |
| `sort`, `sort_desc` | List result | List result | List of scalar strings | Unsupported |
| `minimum`, `maximum` | Ordered element | Endpoint | Scalar string | Unsupported |
| Population statistics | Nonempty, admissible elements | Nonempty integer range | Unsupported | Unsupported |

**Extrema.** `min(a, b, …)` and `max(a, b, …)` require at least two candidates. They retain ordinary finite-distribution lifting: `max(d6, 3)` is a distribution of outcomes. Recipes combine independently, including repeated uses of the same recipe; previously drawn values retain their correlations. Missing mass is preserved, and candidates are combined incrementally. They never unpack a list argument.

`minimum(xs, compare?, default?)` and `maximum(xs, compare?, default?)` select an original element of a nonempty list, range or string. They use the same ordering and optional numeric comparator as `sort`; ties retain the first element. Without a comparator, even singleton elements must support language ordering. Nested lists remain lexicographic values. Collection elements are never implicitly drawn or lifted: `maximum([d6,d8])` is an error, while `maximum([d6,d8], (a,b)->mean(a)-mean(b))` selects the `d8` recipe. To combine recipes explicitly, use `[d6,d8].reduce(max)`.

An optional default handles an empty list, range or string: `maximum(xs, default: value)` uses natural ordering, and `maximum(xs, compare, default: value)` uses a comparator. The third positional form `maximum(xs, compare, value)` is equivalent. A default never competes with elements: `maximum([-8,-3], default: 0)` is -3. It is returned unchanged only for an empty collection; invalid elements, malformed comparators and unresolved or unbounded distributions still error. Supplied comparators are checked for type and arity even for empty collections. Distribution support queries never use the default. Without a default, empty collections remain errors.

Arguments, including defaults, are evaluated eagerly from left to right. `maximum([1], default: 1/0)` therefore errors even though the fallback would not be selected. Named arguments follow positional arguments, cannot repeat, and currently only `default` on `minimum`/`maximum` is supported. This also works through function values: `let greatest=maximum; greatest([], default: 0)`. User functions and other builtins do not accept named arguments.

**Reduction.** `reduce(xs, f, initial?)`, also `xs.reduce(f, initial?)`, folds left to right with `f(accumulator, element)`. With an initial value, all elements participate and an empty collection returns that value. Without one, the first element becomes the accumulator, a singleton returns its element unchanged, and an empty collection errors. The callback must accept two arguments even when it need not run. Lists, integer ranges and strings are supported; strings iterate Unicode scalars. Callback effect restrictions and finite-distribution lifting of the collection remain unchanged.

The seed participates in every reduction, unlike an extrema default: `[-8,-3].reduce(max,0)` is 0, while `[-8,-3].reduce(max)` is -3. The signature changed from `reduce(xs, initial, f)`; migrate existing seeded calls by putting the callback before the seed. There is no automatic detection of the former order.

`minimum(d)` and `maximum(d)` instead inspect a distribution's whole support. `maximum(3d8)` is 24; `maximum(one_of([[1,9],[2,0]]))` is `[2,0]`, not a distribution of collection maxima. Comparators are accepted only for collections. Distribution queries reject any positive unresolved mass rather than selecting from a truncated support. They retain exact finite outcome values, including bigints. Continuous distributions use the endpoints of their **closed support**, so `minimum(exponential(1))` is 0 and `maximum(uniform(0,1))` is 1. A requested unbounded or unrepresentable endpoint is an error; Probl does not expose infinity values. These queries do not summarize an individual drawn scalar across worlds.

`highest(xs, n, compare?)` and `lowest(xs, n, compare?)` always return a list, sorted largest/smallest first, with up to `n` elements. The nonnegative count is mandatory; zero yields an empty list and counts beyond the collection's size return all its elements. Ties remain in input order. Comparators follow `sort`, including callback restrictions. As with sorting, a finite distribution of collections lifts, but recipes inside a collection need an explicit comparator.

There are currently no separate `inf`/`sup` functions. For finite ordered collections they would duplicate minimum/maximum; distribution queries already return closed-support bounds. A future API for open intervals or general sets could distinguish an attained extremum from an infimum/supremum without changing this distribution contract.

**Function values.** Named functions, builtin functions and lambdas can be stored, returned, passed to callbacks and called through a variable. `[-2,3].map(abs)` and `[1,2,3].reduce(max)` work without wrappers. A named function reads the variables it uses when it's called, whether by name or through a value: after `let f = fee`, `f(x)` and `fee(x)` see the same values, and `f == fee`, however those variables have changed since. A lambda captures the values of the variables it reads when it's made, including those of the named functions it calls. Aliased calls preserve declared parameter/result checks, builtin arities and probability parameter validation. Callback effect restrictions and print-aware caching/draw scheduling also apply through function values. Mutation syntax such as `deck.take()` still requires a mutable receiver; a function reference does not capture a mutable location.

**Sorting.** `sort(xs, compare?)` and `sort_desc(xs, compare?)` return a new list from a list, range or string. Both are stable: ties retain their input order, including in descending order. Without a comparator, elements must support the language's ordering, including in singleton and nested lists. Complex values, records and distribution recipes need a custom comparator. Empty inputs return an empty list. Strings are sorted as Unicode scalar strings, without locale collation.

The optional two-argument comparator returns an `int` or finite `float`: negative puts its first argument before the second, zero means a tie, and positive puts it after. `sort_desc` reverses this order, preserving ties. Booleans, probabilities, complex values and distribution results are errors. For example, `xs.sort((a, b) -> abs(a) - abs(b))` orders complex values by magnitude, and `rows.sort((a, b) -> a.priority - b.priority)` orders records by a field. The function and its arity are checked even for empty or singleton inputs; its body runs only when a comparison is needed. A comparator must provide a consistent, transitive ordering; results from an inconsistent comparator are unspecified, but it cannot make the sorting algorithm panic or loop without bound. Comparison order and call counts are not part of the API.

Sorting callbacks follow the same effect rules as `map` and `filter`: they cannot draw, observe, score or branch on uncertainty outside a local `simulate`. Callback errors stop sorting immediately. Existing finite-distribution lifting applies to the collection argument without drawing it. Sorting and callback work obey execution limits.

| Text function | Contract |
|---|---|
| `chars(s)` | A list containing one string per Unicode scalar; `chars("")` is `[]`. |
| `trim(s, chars?)` | Remove matching scalars repeatedly from both ends. Without `chars`, match Unicode `White_Space`, including newlines. With `chars`, match any scalar in that string, with no implicit whitespace. |
| `trim_start(s, chars?)`, `trim_end(s, chars?)` | The same trimming at only the start or end. These names refer to sequence order, independent of display direction. |
| `starts_with(s, prefix)`, `ends_with(s, suffix)` | Exact literal matching; the empty prefix or suffix always matches. |
| `split(s, sep)` | Split on a literal separator, preserving empty fields. An empty separator gives `chars(s)`. Thus `split("", ",")` is `[""]`, while `split("", "")` is `[]`. |
| `join(xs, sep)` | Format each list item as text and insert the separator between items. An empty list gives `""`. |

Trim's optional argument is a **set of scalars**, not a substring: `"abbacacb".trim("ab")` is `"cac"`. Repeats and order in the set do not matter, and an empty set leaves the string unchanged. The interior is preserved. All text arguments must be strings, with no implicit conversion. [Rust's trim](https://doc.rust-lang.org/std/primitive.str.html#method.trim) uses the same default whitespace property.

`map`, `filter`, `reduce`, `count(xs, test)`, `sort`, `sort_desc`, `enumerate` and `zip` accept strings as sequences of one-scalar strings, as well as lists and ranges. `map` and `filter` always return lists; use `join(result, "")` to rebuild text. Sorting also returns a list. `reverse` returns a string for a string and a list for a list or range. `zip` stops at the shorter sequence. These operations materialize their input elements and respect collection limits. Their existing callback restrictions remain in force. `slice` and text functions lift over finite distributions, as do these sequence operations; callbacks in `map` and `filter` receive individual scalar strings.

**Integers.** There is one `int` type, with decimal, binary (`0b111`) and hexadecimal (`0xfab101`) literals and automatic promotion beyond machine integers; no suffix or separate `bigint` type. Integer `+`, `-`, `*`, `div`, `mod`, and powers with nonnegative integer exponents are exact. `div` rounds toward negative infinity; a nonzero remainder has the divisor's sign. Zero to zero is 1; zero to a negative power is an error. `/` and negative powers return approximate floats. Integer division with `/` converts the ratio jointly, so `(10^400) / (10^400)` is 1.0. Mixed float or complex arithmetic and real math functions convert integers to finite binary64 values, with rounding; an integer too large for a finite conversion is an error. Floats, complex components and probability weights do not gain arbitrary precision.

Binary and hexadecimal prefixes accept either case (`0b`/`0B`, `0x`/`0X`), and hex digits accept `a`–`f` or `A`–`F`. At least one digit is required. Single underscores may separate digits, as in `0b1010_0110` or `0xFA_B101`; they cannot immediately follow the prefix or end the literal. Invalid digits and suffixes are errors. A leading minus is the ordinary unary operator: `-0xff` is −255. Leading zeros carry no width or sign information. The literal's base affects neither its type nor its default decimal display. Prefixes apply only to integer source literals: floats, percentage and dice literals retain their decimal syntax, and file readers still require decimal integers. For example, `0x2d6` is the integer 726, while `2d6` is a dice distribution.

Integer comparisons are exact, including against the exact value represented by a float: `9007199254740993 > 9007199254740992.0` is true. Promoting or shrinking an integer does not change its identity in maps, bags, distributions, caches or merged worlds. Integer reports, strings and interpolation retain every digit; automatic numeric summaries fall back to categorical output if converting integer outcomes to floats would lose information or produce nonfinite statistics.

The parser and runtime impose a hard ceiling of **65,536 magnitude bits** per integer (at most 19,729 decimal digits); hosts may lower it through `Limits.max_integer_bits` and `InputLimits.max_integer_bits`. Arithmetic work is charged in proportion to operand size, with a conservative quadratic charge for multiplication and division. A separate cumulative allowance for large integer results is 256 MiB by default and 64 MiB in the playground, configurable through `max_integer_bytes`. It conservatively counts payloads and metadata, can count shared results again, and is not a measurement of live memory. Input loading has its own allowance. Oversized operations fail with a resource-limit diagnostic rather than converting to floats. Collection lengths, dice counts, bag counts and distribution parameters retain their checked implementation bounds; a huge `int` does not authorize a huge allocation. Ranges may have large endpoints and can be indexed or measured without materializing them. Factoring, in `euler_phi`, `prime_factors` and `is_squarefree`, can still exhaust the work budget on a number with two large prime factors.

**Math.** `pi`, `e` and `euler_gamma` are ordinary `float` constants (π, Euler's number, and the Euler–Mascheroni constant γ). They are names, not reserved words: a program's variables, parameters, variants and functions can hide them. Assigning to an unshadowed constant is an error.

`exp(1)` returns exactly the same float as the built-in `e`, the nearest representable value to Euler's number. This exact-input convention is shared by real and complex exponentials and the engine's probability calculations. Other floating-point identities still require tolerances; results are not automatically snapped to nearby constants or zero. Scalar float reports round their displayed significant digits, so identical printed values do not generally imply identical stored floats.

For real inputs, `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2(y, x)`, `hypot(x, y)`, `sinh`, `cosh`, `tanh`, `asinh`, `acosh`, `atanh`, `log2`, `log1p` and `expm1` return floats. Complex extensions are described below. They act on each outcome of a finite distribution, like the existing math functions (section 2); draw from a continuous distribution first. Angles are in radians, including inverse-function results. `asin` and `acos` accept −1 through 1; `asinh` accepts any finite number, `acosh` requires at least 1, and `atanh` requires −1 < x < 1 (both endpoints are errors). `log2` requires a positive argument, and `log1p` requires an argument above −1. Arguments and results must be finite; invalid domains and overflow are errors. `atan2` takes the vertical coordinate first and returns an angle from −π to π; signed zeros are treated alike, and at `(0, 0)` it returns 0 by convention. These are floating-point approximations: `sin(pi)` need not be exactly zero, and `tan(pi / 2)` evaluates at the rounded argument rather than an exact pole. `log1p(x)` and `expm1(x)` preserve accuracy near zero; `hypot` avoids overflow or underflow in intermediate squares.

**Rounding.** `round(x)` returns the nearest `int`, with halves away from zero, as before. `round(x, digits)` requires an `int` for `digits`: positive values select decimal places, zero selects whole numbers, and negative values select tens, hundreds, and so on. With explicit `digits`, an `int` input returns an exact `int` (subject to integer resource limits); a `float` or `prob` input returns a `float`, including when `digits` is zero. For example, `round(1.125, 2)` is 1.13, `round(-1250, -2)` is −1300, and `round(1.5, 0)` is the float 2.0. Float rounding scales by powers of ten and rounds halves away from zero; binary representation and scaling can affect results near halfway cases. Arguments and float results must be finite. Arbitrarily large positive `digits` leave a finite value unchanged, and sufficiently negative `digits` give zero, without unbounded work. Both arguments lift over finite distributions. Rounding changes the value, not the number of digits printed; it is not a fixed-decimal type or a formatting function.

`trunc(x)` drops the fractional part toward zero and returns an `int`: `trunc(-1.9)` is −1. Like `floor`, `ceil` and one-argument `round`, it preserves integer inputs exactly, accepts finite numeric inputs, and returns the exact whole number represented by the rounded float, subject to integer resource limits. It lifts over finite distributions.

For real inputs, `cbrt(x)` returns the real cube root as a float, including for negative inputs; `cbrt(-8)` is −2. `exp2(x)` returns 2ˣ as a float and is the inverse of `log2`. Both accept finite numbers and lift over finite distributions. Overflow is an error; very small floating-point results may underflow to zero.

**Integer and special functions.** The following functions also act on each outcome of a finite distribution. The integer functions use checked integer conversion for their arguments and return exact `int` results. Results grow beyond machine integers; exceeding the integer size or work limit is an error, never a rounded float.

| Function | Domain and result |
|---|---|
| `bit_length(n)` | Integer, signs ignored. The number of binary digits in its magnitude, excluding leading zeros and any sign bit; `bit_length(0) = 0`, `bit_length(-7) = 3`. This is not a machine word size or a two's-complement width. |
| `bit_and(a, b)` | Two integers. Bitwise AND: `bit_and(0b1010, 0b1100) = 8`. |
| `bit_or(a, b)` | Two integers. Bitwise OR: `bit_or(0b1010, 0b1100) = 14`. |
| `bit_xor(a, b)` | Two integers. Bitwise exclusive OR: `bit_xor(0b1010, 0b1100) = 6`. |
| `bit_not(n)` | Integer. Bitwise complement, equal to `-n - 1`: `bit_not(0) = -1`. |
| `bit_count(n)` | Integer, signs ignored. The number of set bits in its magnitude: `bit_count(0) = 0`, `bit_count(-0b1011) = 3`. |
| `ilog2(n)` | Positive integer. The exact floor of its base-2 logarithm; `ilog2(1) = 0`, `ilog2(31) = 4`, `ilog2(32) = 5`. Zero and negatives are errors. |
| `isqrt(n)` | Nonnegative integer. The exact floor of its square root; `isqrt(99) = 9`, `isqrt(10^400) = 10^200`. Negatives are errors. |
| `choose(n, k)` | Nonnegative integers. The binomial coefficient, counting selections without order or replacement. `k > n` gives 0; `choose(n, 0)` is 1. |
| `factorial(n)` | Nonnegative integer. The product 1 × … × n, with `factorial(0) = 1`. `factorial(30)` is exactly 265252859812191058636308480000000; size and work limits apply. |
| `gcd(a, b)` | Two integers, signs ignored. The nonnegative greatest common divisor; `gcd(0, 0) = 0`. |
| `lcm(a, b)` | Two integers, signs ignored. The nonnegative least common multiple; either argument being zero gives 0. |
| `euler_phi(n)` | Positive integer. The number of integers from 1 through n coprime to n, with `euler_phi(1) = 1`. Factorization consumes the host's work budget and may reach its limit for large inputs. |
| `prime_factors(n)` | Positive integer. The list of primes whose product is n, in increasing order, each repeated as many times as it divides n: `prime_factors(360) = [2, 2, 2, 3, 3, 5]`, `prime_factors(1) = []`. |
| `is_prime(n)` | Integer. Whether n is prime; integers below 2 aren't. |
| `is_squarefree(n)` | Integer, sign ignored. Whether no prime divides n more than once; 1 is squarefree, and 0, which every square divides, isn't. |
| `divisors(n)` | Positive integer. The list of positive integers that divide n, in increasing order: `divisors(12) = [1, 2, 3, 4, 6, 12]`. |
| `primes(hi)`, `primes(lo, hi)` | Integers. The list of primes from 2, or from lo, through hi, both included, in increasing order; empty when there are none. |
| `next_prime(n)` | Integer. The smallest prime above n; 2 for any n below 2. |
| `prev_prime(n)` | Integer above 2. The largest prime below n. |
| `mod_pow(b, e, m)` | Integers, m nonzero. `b^e mod m`, computed without forming bᵉ, on the modulus's side of 0 as `mod` places remainders. A negative e takes powers of b's inverse modulo m, so b must then be coprime to m. |
| `mod_inverse(a, m)` | Integers, m nonzero and coprime to a. The x from 0 toward m with `a * x mod m == 1 mod m`. |
| `ln_gamma(x)` | Positive finite number. Returns a float approximating ln Γ(x), with `ln_gamma(n + 1) = ln(n!)` for nonnegative integers n. Nonpositive arguments and non-finite results are errors. This does not change the `gamma(shape, scale)` distribution constructor. |
| `erf(x)` | Finite number. Returns the error function as a float: (2 / √π) ∫₀ˣ exp(−t²) dt, from −1 to 1. |
| `erfc(x)` | Finite number. Returns the complementary error function as a float, from 0 to 2. Computes 1 − erf(x) directly to preserve small tails; extremely small results may underflow to zero. For the standard normal, the probability above x is `erfc(x / sqrt(2)) / 2`. |

`is_prime` is exact below 3.3 × 10²⁴: it divides by the primes below 1000, then applies Miller–Rabin with the first prime bases, as many as are proven to recognize every composite below that bound. Above it, a strong Lucas test is added, which with Miller–Rabin to base 2 makes the Baillie–PSW test, the one SymPy and Mathematica also rely on: no composite is known to pass it, but none is proven not to. `prime_factors` and `is_squarefree` split what trial division leaves with Pollard's rho method, after testing for primes and, above 2⁶⁴, perfect powers. That is quick when every prime factor but the largest is below about 10¹²; each factor of 100 above that takes about 10 times as long, until the work limit. The results, and the work charged, depend only on n.

`divisors` and `primes` build lists that the collection limit bounds: `primes(10^9)` has more elements than the default 10,000,000. `primes` sieves a range at least as wide as √hi, 65,536 numbers at a time, up to hi of about 2.8 × 10¹⁴; it tests each odd number of a narrower range, or one beyond that. `next_prime` and `prev_prime` test numbers in turn. `isqrt`, `mod_pow` and `mod_inverse` work directly on bigints. `mod_pow` charges work for each bit of the exponent rather than forming the power, so `mod_pow(3, 10^1000, 7)` is quick where `3^(10^1000)` exceeds the integer size limit.

`bit_length` and `ilog2` inspect the stored integer magnitude in constant time, including for bigints, and each charges one unit of work for that inspection. For positive integers, `ilog2(n) = bit_length(n) - 1`. Both take ints and lift over finite distributions. Integer inputs never convert through a float: `ilog2(2^100 - 1)` is 99 even though `floor(log2(2^100 - 1))` rounds to 100. The approximate `log2` function retains its float and complex behavior.

`bit_and`, `bit_or`, `bit_xor` and `bit_not` operate as if signed integers had infinitely many two's-complement sign bits. There is no implicit word size: `bit_and(-1, 0xff)` is 255, while `bit_not(0x000f)` is −16. For a fixed-width complement, mask the result: `bit_and(bit_not(0b1010), 0xff)` is 245. `bit_count` instead counts the ones in the absolute value, consistent with `bit_length`; it does not count sign-extension bits. All five functions work directly on bigints and charge work proportional to operand bit length. Integer size and memory limits also apply: a signed bit operation can increase the magnitude by one bit, and exceeding the limit is an error. The `^` operator remains exponentiation.

The selection, factorial, sign and zero conventions follow the corresponding [Python integer math functions](https://docs.python.org/3/library/math.html#number-theoretic-functions), with Probl's integer resource limits and two-argument `gcd`/`lcm`. Mathematical definitions: [NIST's gamma function](https://dlmf.nist.gov/5.2) and [Euler's totient](https://dlmf.nist.gov/27.2).

**Complex values.** `complex(re, im)` takes finite real numeric components; the imaginary component defaults to zero. `complex(z)` also accepts a complex value. Both components use `f64`, so converting very large integers can round them. A `complex` annotation requires a complex value; use the constructor to convert explicitly. No imaginary literal syntax or built-in `i` name is introduced.

Complex values support `+`, `-`, unary `-`, `*`, `/`, and integer powers `z ^ n`. Mixed real/complex arithmetic promotes the real operand; results stay complex, even if their imaginary component is zero. Negative integer powers take the reciprocal; zero to zero is one. Division by zero, non-finite components and overflowing results are errors; underflow is possible. The `^` operator still requires an integer exponent for complex operands; for a nonzero complex `z`, a principal general power can be written `exp(w * ln(z))`. `div` and `mod` are not defined for complex operands.

`real(z)` and `imag(z)` return float components, `conj(z)` returns the complex conjugate, `abs(z)` returns the magnitude, and `abs2(z)` returns its square as a float. These functions accept real inputs too. `arg(z)` returns the phase in radians from −pi to pi; zero has phase zero by convention. `cis(theta)` takes a finite real angle and returns `complex(cos(theta), sin(theta))`. Signed zeros are canonicalized, so a negative real complex value has phase +pi.

**Complex elementary functions.** `sqrt`, `cbrt`, `exp`, `exp2`, `expm1`, `ln`, `log2`, `log10`, `log1p`, `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `sinh`, `cosh`, `tanh`, `asinh`, `acosh` and `atanh` accept complex inputs and return complex values. Real inputs retain their existing real domains and float results: `sqrt(-1)` is an error, while `sqrt(complex(-1))` is `complex(0, 1)`. There is no automatic promotion after a domain error.

Multivalued mathematical functions return **one principal value**, never a distribution. `ln(z)` is `complex(ln(abs(z)), arg(z))` mathematically (the implementation avoids overflowing the intermediate magnitude). Its other branches are `ln(z) + complex(0, 2*pi*k)` for integer `k`. They are mathematical choices, without inherent probability weights. `exp(ln(z))` recovers nonzero `z` up to rounding; `ln(exp(z))` wraps the imaginary part into the principal phase range and need not recover `z`. Paths that wind around zero need caller-managed phase unwrapping; a scalar logarithm does not remember a path.

| Functions | Principal complex convention and cuts |
| --- | --- |
| `ln`, `log2`, `log10` | Cut on the negative real axis; zero is an error. Base-2/10 results are `ln(z)/ln(base)`. |
| `log1p` | Principal `ln(1+z)`, preserving tiny inputs; cut below −1 on the real axis, error at −1. |
| `sqrt` | Nonnegative real part, with positive imaginary part on the negative real axis. Zero maps to zero. |
| `cbrt` | Phase `arg(z)/3`, with the same cut as `ln`; zero maps to zero. Thus `cbrt(complex(-8))` is approximately `complex(1, sqrt(3))`, while real `cbrt(-8)` is −2. |
| `asin`, `acos` | Real-axis cuts outside [−1, 1]; real parts in [−pi/2, pi/2] and [0, pi], respectively. |
| `atan` | Imaginary-axis cuts beyond ±i; ±i are errors. |
| `asinh` | Imaginary-axis cuts beyond ±i. |
| `acosh` | Real-axis cut below 1; nonnegative real part. |
| `atanh` | Real-axis cuts outside [−1, 1]; ±1 are errors. |

On a cut, canonical positive-zero input components select the upper side of a real-axis cut or the right side of an imaginary-axis cut, matching [Python `cmath`](https://docs.python.org/3/library/cmath.html) for positive-zero inputs. Unlike `cmath`, Probl does not use negative zero to select the other side: equality, world merging and memoization treat signed zeros as identical. Nonzero components can approach either side. For example, `ln(complex(-1))` has imaginary part +pi, while `ln(complex(-1, -1e-20))` has imaginary part approximately −pi. Identities involving conjugation may differ exactly on a cut because conjugation canonicalizes zero too.

All these functions require finite inputs and finite results; overflow and singularities are errors. Small results may underflow. `atan2`, `hypot`, rounding, integer functions, `ln_gamma`, `erf` and `erfc` remain real-only.

`==` and `!=` compare complex components numerically, including equality with a real number when the imaginary component is zero. Integer comparisons do not round the integer operand into a float. Structural equality for world merging, keys and memoization remains exact and typed, as for existing numeric types; approximate comparisons are explicit, such as `abs(a - b) < 1e-12`. Complex values have no ordering: comparisons, ordering-dependent queries and sorting cannot order them. The deterministic internal ordering used to store outcomes is not a mathematical order.

Complex arithmetic and helper functions lift over finite distributions. Such distributions remain classical mixtures: outcomes with opposite phases do not cancel. `sum` supports complex elements; `mean` returns a complex weighted arithmetic mean when any outcome is complex. `variance`, `sd`, real-only math functions and distribution parameters do not accept complex arguments. Reports present complex values as categorical outcomes instead of applying real summary statistics. Complex values cannot be conditions or probability weights, even with zero imaginary component. `abs2` is an ordinary float, potentially above 1; it is not automatically normalized or interpreted as a probability.

The data-file schema does not add a complex encoding; read real and imaginary fields and construct values explicitly. The [complex and quantum design note](design/quantum-and-complex.md) distinguishes these implemented scalar rules from a possible future quantum engine.

## 2. Events and identity

A **distribution is a recipe**. Each occurrence of a distribution in an expression is an independent draw: `d6 + d6` is two dice, and `let die = d6` followed by `die + die` is also two dice.

A **drawn value is a fact**. `let x ~ d6` gives `x` one value in each world, and every use of `x` refers to that value.

Operators and built-in functions applied to distributions act on every outcome and return a distribution. Comparing a distribution gives a `dist[bool]`: `d6 > 4` is the distribution of the fact "this roll is above 4", which is true a third of the time. A distribution stays a distribution even when only one outcome is possible (so `d1` is `dist[int]`, not `int`).

A distribution never has distributions as outcomes: where one would, they are mixed in. `one_of([d2, 10])` is 1 or 2 a quarter of the time each and 10 half the time, so a value drawn from it is settled. The same holds for the results of operators and of `simulate` (section 8).

**Logical operators compose facts and independent recipes.** `and`, `or` and `not` accept `bool`, `prob` and `dist[bool]`. Each use of a recipe means an independent trial, conditional on the current world, consistently with numeric distribution arithmetic. Thus `let d = d6 > 4; report d and d` gives 1/9. Drawing `let a = ~d` and reporting `a and a` gives 1/3: both uses name the same bound outcome.

For booleans, the result is boolean. When both operands are evaluated, combinations of probabilities and booleans with at least one probability return `prob`: conjunction multiplies rates, disjunction is `p + (1-p)*q`, and negation is `1-p`. When a distribution is involved, the result is `dist[bool]`, retaining unresolved mass. Only an actual left-hand boolean short-circuits (`false and ...`, `true or ...`), returning that boolean; probability endpoints and singleton distributions remain recipes and do not suppress evaluation of the right operand.

```probl
let p: prob = 30%
let rain = ~p
let late = ~prob(20%)
report rain and late          # 6%
report rain and rain          # 30%: the same event
report p and p                # 9%: independent trials
```

**Prefix drawing.** `~D` draws once each time it is evaluated and returns a settled outcome in each world. It binds more tightly than every binary operator, but after calls, indexing and field access: `~d6 != 6` means `(~d6) != 6`, `~d6 ^ 2` means `(~d6) ^ 2`, and `~f()[0]` draws from the indexed result. Use `~(d6 > 3)` to draw the comparison's boolean result. Operands still run left to right, once each, and boolean short-circuiting skips a draw on an unevaluated right side.

`let x ~ D` and `let x = ~D` have the same meaning; assignment has the same equivalence. A `prob` draws a Bernoulli boolean directly. A distribution over probabilities still draws a probability value, without automatically performing a second trial. Drawing any other plain value keeps the existing point-value behavior, so `x ~ if c { d6 } else { 0 }` works. In particular, `%` is still numeric notation: `~30%` produces the float 0.3; use `~prob(30%)` or a `prob` binding to request a trial.

**Bag extraction is an operation.** `deck.take()` selects an item, removes exactly one copy from the mutable bag in that world, and returns the item unchanged. Enumeration branches by item counts; sampling chooses one item. An empty bag is an error. The operation works anywhere an expression is accepted, runs once per evaluation, and respects left-to-right evaluation and short-circuiting. It also consumes an item when its result is unused. The receiver must be a mutable local variable, field or element, under the same mutation restrictions as other collection methods.

A probability or distribution stored in the bag remains a recipe after extraction. `let p = rates.take()` returns a probability from a bag of probabilities; `let event = ~rates.take()` takes a probability and then draws a boolean from it. The binding form `let event ~ rates.take()` does the same two operations. There is no special draw syntax for bags. Use `one_of(deck)` to construct a distribution without removal.

`deck.take(n)` removes `n` items without replacement and returns a list in draw order. It has the same conditional probabilities as successive single-item extractions; it does not sort or deduplicate the result. The count is evaluated once, after the receiver's indices, and must be a settled nonnegative int. Zero returns `[]`, even from an empty bag. A negative count raises `DomainError`; a count above the bag's size raises `EmptyCollection` before any items are removed. Effects of evaluating the receiver and count still occur. The resulting list preserves probability and distribution recipes. Both forms require a mutable receiver and are forbidden in collection callbacks, as other draws are. Named count arguments are not accepted. Collection, work and world limits apply; enumeration can require many ordered sequences, so large hands need sampling.

**Combinations.** `combinations(xs, n)`, also `xs.combinations(n)`, returns all `n`-element groups from a list, integer range or string. Results are lists of lists, in lexicographic order of strictly increasing input indices; elements within each group retain input order. Equal values at different indices remain distinct: `[1,1,2].combinations(2)` is `[[1,1],[1,2],[1,2]]`. Strings contribute Unicode scalar characters. The input is unchanged, values are not compared, and recipes and analytic draw identities are preserved. The count uses checked integer conversion; a negative count raises `DomainError`, zero gives `[[]]`, and a count above the input length gives `[]`. These last two cases do not materialize a range. Other results are checked against collection and work limits before allocation; this is an eager operation, not an iterator. As with other collection transforms, finite distribution arguments lift outcome by outcome, but elements inside a list are not implicitly drawn. `choose(n, k)` remains the numeric binomial coefficient.

**`match` needs a settled subject.** Matching a distribution is an error; draw it first. Patterns are tests on a single value, and `|` between patterns is an ordinary `or` on facts. A name matches the enum variant it names, if any, and otherwise binds a new variable; `Enum.Variant` always names a variant, so a variable called `Enum` doesn't hide it in a pattern.

## 3. Conditions and branching

`if c`, `while c` and match guards accept **bool**, **prob** or **dist[bool]**. A boolean follows an existing fact. A probability or boolean distribution requests a fresh trial each time the condition is evaluated: enumeration splits world weights, and sampling chooses a branch. Unresolved distribution mass remains unresolved. This is a branching operation, not a general conversion to boolean.

Numeric conditions are checked as probabilities. `if 30% { "rain" } else { "sun" }`, `if 0.3 { "rain" } else { "sun" }`, and `let p = 30%; if p { "rain" } else { "sun" }` agree. Calculations and named constants follow the same rule, without changing their source types. This is not numeric truthiness: nonfinite values and values outside `[0, 1]`, including `2` and `-1`, are errors. General type and range checks happen when reached; invalid literals can be diagnosed during compilation.

`if d6 > 5` branches on the boolean recipe directly. To give an event a reusable identity, draw it: `let hit = ~(d20 + 5 >= 15); if hit { ... }`. A loop can write `while ~d6 != 6 { ... }`, drawing a face on every test, or `while d6 != 6 { ... }`, branching directly on the boolean recipe. Neither syntax reuses a trial from an earlier iteration.

`chance { p₁ => A₁ … pₙ => Aₙ else => B }` is explicit weighted branching. It evaluates every weight first; each must be a probability or a number checked in `[0, 1]`. Use `prob(fact)` for booleans and `P(d)` for a queried probability. The weights must not add up to more than 1 (a tolerance of 10⁻⁹ allows for rounding). The remainder goes to `else`. Without `else`, the remainder continues after the statement; when `chance` is used as a value, a remainder above 10⁻⁹ is an error.

## 4. Evaluation order

Evaluation is **left to right**, and every operand is evaluated exactly once:

- operands of binary operators, arguments of calls, elements of lists, maps and records, and the parts of string interpolation are evaluated in the order they're written;
- `place = value` evaluates `value`, then the indices in `place`, then assigns;
- `place += value` (and `-=`, `*=`, `/=`) reads the current value of `place` first, then evaluates `value`;
- `and` doesn't evaluate its right side when the left side is the boolean `false`, and `or` when it is the boolean `true`.

An assignment made while evaluating an operand (for example inside a block expression) is visible to the operands evaluated after it, and not to those evaluated before it:

```probl
var x = 1
report x + { x = 2; 0 }       # 1
report [x, { x = 3; x }]      # [2, 3]
```

## 5. Worlds, merging and liveness

A running program is a finite set of worlds, each a program state σ with a weight w. A statement maps each world to a set of worlds:

| Statement | From (σ, w) |
|---|---|
| `x = e` | (σ[x ↦ e], w) |
| `x ~ D` | (σ[x ↦ v], w · P(D = v)) for every outcome v of D |
| `if c { A } else { B }` | A on (σ, w · t), B on (σ, w · f), where t and f are c's true and false weights; missing mass stays unresolved |
| `observe c` | (σ, w) if c is true; discarded otherwise |
| `score p` | (σ, w · p) |
| `observe v from D` | (σ, w · P(D = v)) |

Where branches rejoin, worlds with equal states are merged by adding their weights. Before comparing, variables that can't be read again are cleared (liveness analysis), so worlds that differ only in such variables merge. Merging changes nothing but rounding: a set of worlds denotes the sum of its weighted states, and equal states add.

Weights are unnormalized: they include every observation so far. Nothing is normalized except where section 8 and section 9 say so.

## 6. Functions and effects

**Declarations and lambdas.** A `fn` declaration is an item at the top level of a file. Its name is in scope in the whole file, above the declaration as well as below it and inside every function's body, so functions can call themselves and each other. Its parameters and result can declare types, which are checked on each call and each result. A lambda is an expression, made when it's evaluated, wherever an expression can be, including inside a function's body. It has no name of its own: a binding names it from the next statement on, never in its own initializer, so a lambda can't call itself. Its parameters take no types. The rest of this section applies to both.

A function may read any variable in scope. A named function gets the values as they are at the call, whether it's called by name or as a value; a lambda has the values from when it was made (section 1). It may assign only its own variables. A call runs the function's body as a set of worlds of its own and returns the distribution of results, **unnormalized**: splits and observations inside the function become part of the caller's weights. An ordinary call is not an inference boundary.

Because a function's result depends only on its arguments and the values it reads, the engine may compute it once and reuse it (memoization) when enumerating. It does so only when the function has no debug output: a function that calls `print`, directly or through other functions, runs every time it's called. When sampling, every call runs (section 14).

**Collection callbacks.** Callbacks passed to `map`, `filter`, `count`, `any` and `reduce` cannot execute draws (including bag draws), observations, scores or `chance`. The same runtime effect boundary applies in enumeration and sampling, including through helper calls and nested callbacks. Ordinary deterministic conditions are allowed. An explicit `simulate` creates a local inference scope, so a callback may compute or return its distribution. Returning a distribution value does not draw it. A loop is the way to traverse a collection with random effects in the caller's worlds. Cached function results are not reused across this validation boundary: a single returned outcome does not prove that no effect occurred.

`any(xs, test)`, also `xs.any(test)`, checks elements of a list, integer range or string in input order and returns `true` at the first match, or `false` if none match. An empty input returns `false`. The callback must accept one argument, even for an empty input, and each visited call must return a fact (`bool`), not a number, probability or distribution. Later elements do not call the predicate, so their prints, errors and forbidden effects do not occur. Arguments and the input sequence are still evaluated and materialized eagerly, with the usual collection and work limits; only predicate traversal short-circuits. Finite distribution inputs lift outcome by outcome as usual, without drawing elements inside a list.

**Recursion.** When enumerating, a call can come back to itself while it's running: the same function, with the same arguments, directly or through other calls. An example is `fn f() { chance { 50% => 1, else => f() } }`. Its result is then the least solution of what the calls say about each other, found by iteration:
- **Rounds.** In the first round, a call that comes back gets nothing: all of its weight waits. In each later round, it gets the results of the round before.
- **Stopping.** The outermost call that another call came back to runs again, round after round, with everything it calls. It stops once the weight still waiting is below ε (section 10), and that weight is unresolved, as for an unrolled loop.
- **Calls that never return.** If a round leaves as much weight waiting as the round before, part of the call never returns, and that's an error.
- **Print.** A function that prints can't come back to itself. It would print once per round.

When sampling, each run follows its own path, however deep (section 14).

`print` is debug output, not part of the model. It prints once for each world that executes it; worlds that have merged count once, so the number of lines depends on how the engine merges.

## 7. Evidence

`observe c` retains worlds where the boolean `c` is true and discards the others. `observe v from D` weighs each world by P(D = v), or, when sampling, by the density of a continuous `D` at `v` (section 13). `score p` applies a probability likelihood by multiplying each world's weight by `p`. Its operand must be `prob` or a numeric value checked in `[0, 1]`, including variables, calculations and branch results (`score if sick { 95% } else { 8% }`). A zero score rules out the world, a unit score leaves its weight unchanged, and invalid types or ranges are errors. `score` never draws, clamps or changes the probability value. It is equivalent to `observe true from bernoulli(p)`, preserving exact conjugate updates for `score rate` after a beta draw.

`observe ~p` explicitly observes an anonymous boolean draw. The engine integrates out that unnamed trial and applies its likelihood, retaining unresolved mass instead of treating it as false. This also works for boolean distribution recipes. It rejects non-boolean laws; it does not turn `observe ~normal(mu, sd)` into a continuous equality observation. A bag draw is actually consumed before the observation. To retain the event's identity, bind it first: `let event = ~p; observe event; report event` reports 100%.

`let x = 3d8; observe x > 10; report x` is an error: the comparison is a distribution, not a fact. With `let x ~ 3d8`, the observation removes worlds where the bound total is at most 10, leaving support 11–24 and evidence 392/512. Similarly, `let p = prob(5%); observe p` fails. Draw `let e ~ bernoulli(p); observe e; report e` to report the observed event as 100%. An explicit likelihood observation of a recipe, `observe true from (x > 10)`, remains valid and does not mutate the recipe.

The **evidence** of a program is the total final weight of its worlds: the probability of all its observations, including those made inside ordinary function calls. Observations inside `simulate` are not program evidence (section 8).

If the evidence is zero and no weight is unresolved, the evidence is **impossible**: the run fails with an error pointing at an `observe`. This is different from a report that is never reached, which is ordinary control flow.

**No `observe` or `score` may follow a `report`.** The compiler rejects a program in which an `observe` or `score`, or a call to a function that applies evidence, can run after a `report` on the same path, including through a loop. So every report sees all the evidence its worlds will ever get, and describes the posterior. (Reports that update as evidence arrives, as in filtering, are future work.)

## 8. `simulate`

`simulate { B }` runs `B` as a separate model, starting from a copy of the current world with weight 1. It returns the distribution of `B`'s value, **normalized**: conditioned on the observations made inside `B`. Where `B`'s value is itself a distribution, its outcomes are mixed in (section 2). It is an inference boundary:

- the current world doesn't split;
- the result is always a `dist[T]`, even when only one outcome is possible, and a distribution over probabilities stays a distribution over probabilities (it is never averaged into a single probability);
- observations inside `B` condition the result and don't count as program evidence;
- if all of `B`'s weight is ruled out by its observations, it's an error;
- weight that `B` leaves unresolved (section 10) becomes the result's **missing mass**.

**Continuous draws inside.** `simulate` always enumerates, so a draw from a continuous distribution inside `B` is an analytic outcome (section 13), in both modes. When `B`'s value holds no outcome of such a draw, or only conditions on them, the result is an ordinary distribution: `simulate { let x ~ normal(0, 1); x > 0 }` is true and false, 50% each, and a list of conditions has each combination of truth values with its probability. Otherwise each outcome of the result owns its draws: drawing from it (`let r ~ d`) gives them fresh identities in the world, so two draws are independent, and the parts of one outcome, like the fields of a record, stay correlated. For `d = simulate { let x ~ normal(0, 1); {x: x, twice: 2 * x} }`, `r.twice - 2 * r.x` is exactly 0. When sampling, a draw from it chooses an outcome, then a value for each of its draws. Reports and the statistical queries (`mean`, `sd`, `variance`, `median`, `quantile`, `cdf`, `pdf`) use its marginal; a comparison with a number gives the distribution of its truth values (`d > 1`), and arithmetic with numbers applies to each outcome (`d * 2`). `support` and `pmf` can't list its outcomes, `P` needs facts, and combining it with another such distribution, or with an outcome of a draw outside it, isn't supported: draw from it first.

`B` can observe values from continuous distributions directly, but not in the functions it calls, when every world returning from it includes as many densities and no weight is left unresolved. Its result is normalized, so the densities' units cancel: `simulate { let mu ~ normal(0, 1); observe 1.2 from normal(mu, 0.5); mu }` is the posterior of `mu`, normal(0.96, 0.45), to draw from. Capturing an analytic outcome of the program into `simulate` remains unsupported: the block would be a model conditional on it, and conditional models aren't specified yet.

**Statistical queries.** `mean`, `variance`, `sd`, `median`, `median_low`, `median_high`, `quantile`, `cdf`, `pmf` and `support` accept explicit distributions, nonempty lists or nonempty integer ranges. Scalars are rejected in both execution modes, including bound analytic outcomes; there is no implicit singleton promotion. `pdf` requires a continuous distribution, and `P` requires `dist[bool]`. To query a singleton, construct `[x]` or `one_of([x])`. Queries evaluate in the current world: they neither aggregate worlds nor replay the model that produced a bound value, even inside `simulate { x }`.

`P`, `cdf`, `pmf` and `pdf` require a fully resolved distribution: any positive missing mass is an error, including tiny tails retained as unresolved by a pruned count distribution. `pmf` and `cdf` of `binomial`, `poisson` and `geometric` themselves are exact, though their listed outcomes leave out a tail below 10⁻¹⁸ (section 10): the law says that tail can't change them at a float's precision. What is computed from those outcomes, like `P(poisson(3) > 2)`, keeps the tail as missing mass. They never silently condition on resolution or return an unlabelled lower bound. Use `report d <= x` (or another distribution comparison) to retain probability bounds. Means, medians and other descriptive summaries retain their convention of describing resolved outcomes. Computed probabilities use compensated summation and total-mass normalization; a shared boundary permits correction of at most eight floating-point epsilons outside `[0,1]`. Larger excursions and nonfinite results fail. Explicit probability conversions never apply that correction.

`pmf` adds up the outcomes equal to its argument, as `==` finds them: `pmf(one_of([1, 1.0]), 1)` is 100%, as `P(one_of([1, 1.0]) == 1)` is, and `pmf(poisson(3), 2.0)` is `pmf(poisson(3), 2)`. Finite `support` lists each number once, so `pmf` over it adds up to 1: where outcomes of different kinds hold one number, it lists the first in the order int, prob, float, complex, so `support(one_of([1.0, 1]))` is `[1]`. This also applies to nested containers. PMF in a mixed distribution counts point atoms; continuous components contribute zero point mass. An absent outcome has probability zero. CDF uses the language's ordering and numeric comparisons.

Integer ranges give every integer from lo through hi equal weight. Mean, population variance/SD, medians, quantiles, CDF and PMF use direct formulas; `support` alone materializes the integers and obeys collection limits. Medians and ranks preserve bigint precision. Counts up to 2^53 use the same rounded cumulative weights as a finite uniform population; above that, percentile ranks are computed from the exact stored probability and integer count, without converting the count to float. Empty ranges fail. Approximate means/SDs must fit in a finite float, while selected integer endpoints remain exact.

Lists give each element weight 1/n, including repetitions, and do not implicitly draw or flatten distribution elements. `mean` accepts real or complex numbers, or calendar dates; `variance` and `sd` accept only real numbers and use population variance (division by n). Numeric means and variances use finite floating-point arithmetic. Empty lists and incompatible element types are errors.

`median_low` and `median_high` return the endpoints of the median interval of the resolved population. For an even-length list, these are its two middle elements. For a weighted finite distribution, they differ only if the cumulative resolved weight reaches exactly half between distinct outcomes; otherwise both select the same outcome. Repeated list elements retain their weight. Finite-weight comparisons allow four floating-point epsilons relative to the total to absorb summation roundoff, using compensated sums. For continuous mixtures, a half-mass gap in the support gives the endpoints; otherwise both return the usual 50% quantile.

For a homogeneous datetime population, `mean` returns a datetime rounded to the nearest nanosecond, with exact half ties choosing the earlier one. Lists use exact equal integer weights, including duplicates. Distributions and report summaries use their retained binary64 weights exactly as stored; original probability arithmetic may already have rounded those weights. Weighted integer sums and central moments are accumulated exactly before final rounding, so the epoch and calendar span do not erase nanoseconds. `sd` returns `duration` and `variance` returns `squared_duration`, both using the unrounded mean. Spread estimates have binary64 precision; SD is computed without first rounding or underflowing variance. Duration means and SD preserve their input dimension, and variance of durations produces squared duration. Variance of squared durations is unsupported because it requires a fourth-power dimension. Mixed time types are errors. These are population spreads, not Monte Carlo standard errors. Moment queries on a partially resolved finite distribution describe its retained population, as existing numeric queries do.

`median` accepts only real numeric, date, datetime or duration populations and returns the midpoint of these endpoints. A unique median preserves its type. Two ints with an integral midpoint produce an exact int; otherwise the midpoint is a float, with an error if its magnitude is outside the finite float range. Strings, bools and enums require the explicit low/high functions, even for odd lengths or singleton populations. These ordered medians preserve the selected element's type and exact integer precision. All three medians reject complex elements. Booleans are ordered false before true for low/high medians, quantiles and CDFs.

Date means average day offsets; date midpoint medians average the two endpoints. Results round to the nearest calendar day, with exact half-day ties choosing the earlier day. List date means use exact integer sums; distribution date means use compensated weighted offsets from the earliest date, avoiding dependence on distance from the epoch. Dates never gain a hidden time component. Low/high date medians preserve actual endpoints without rounding. Datetime midpoint medians use exact integer nanoseconds, rounding half-nanosecond ties toward the earlier value; ordered queries and report quantiles retain that precision. Datetime means preserve nanosecond positions; datetime SD and variance return duration and squared_duration.

Finite medians and quantiles sort a separate population using language comparisons, including lexicographic list comparisons with numeric equality across int/float/prob. The typed order used for storage, keys, hashing and world merging is unchanged. Lists and distributions have the same ordering validation, including singleton populations.

`quantile` retains its lower-quantile convention: it selects the smallest finite outcome whose cumulative fraction reaches q, without interpolation. Thus `quantile([1,4], 50%)` is 1 while `median([1,4])` and `median(one_of([1,4]))` are 2.5. At 0% and 100%, finite quantiles select the minimum and maximum retained outcomes with positive weight. Other boundaries use compensated sums of resolved weights without a fixed probability tolerance, so a small positive tail is not treated as zero. Queries and numeric report percentiles share this rule. Weights remain floating-point approximations. `cdf(xs, x)` and `pmf(xs, x)` give the fractions at most x and exactly typed-identical to x, respectively; `support(xs)` gives distinct elements in storage order.

## 9. Reports

`report` is only allowed at the top level of the program. When a world reaches a report, the report records the world's value (and key, with `by`) and its weight.

- The **denominator** of a report is the weight that reached it: the result is conditional on reaching it.
- The **reach** of a report is that weight divided by the program's total weight. When it is below 100%, the output says so ("reached in 1.00% of worlds").
- A `bool` or `dist[bool]` value is reported as the probability that it's true. Numbers are summarized (mean, standard deviation, quantiles); other values are listed with their probabilities. A `dist[T]` value contributes each of its outcomes.

**Records and lists of continuous outcomes.** When enumerating, a report of records, lists or maps that hold outcomes of continuous draws summarizes each field on its own, by its path (`.x`, `[0]`, `["key"]`): the report is labelled "marginal of each field", since fields can depend on each other in ways their marginals don't show. Every value reported for one key must have the same fields, and no other kind of value can be reported with them. When sampling, such values are concrete, and listed with their probabilities like any record.

**Median summaries.** Numeric and date summaries and numeric table columns labelled `median` use the same midpoint rule as `median(d)`. Other percentiles retain the lower-quantile convention. A fractional integer midpoint beyond the finite float range is labelled "out of range" rather than replaced with an endpoint.

**Repeated reports.** A report outside any loop runs at most once per world, so it describes a distribution over worlds. A report inside a loop must have `by`. The compiler proves at-most-once-per-world/key only for a single enclosing `for` over a directly written integer range, keyed by that loop's own binding. Nested loops, shadowed bindings, arbitrary collections and range aliases are conservatively labelled "per visit". Every visit counts; the engine never silently deduplicates repeated keys. A collection can repeat values even when its loop variable supplies the key.

**Small values.** Numeric summaries, quantile table cells and percentages switch to scientific notation when a nonzero value would otherwise round to zero. A probability below one retains enough decimal places to distinguish it from 100%. A mixed-sign mean at floating-point summation resolution is displayed as `≈0`: the threshold is `γ(n+2) * Σ pᵢ |xᵢ| / Σ pᵢ`, with `γ(k) = k ε / (1 − k ε)` and machine epsilon ε. This distinguishes cancellation noise from genuinely small values; it is a display rule, not a statistical confidence bound, and does not change computed values.

## 10. Termination and approximation

**Unbounded loops.** `while` and `loop` repeat until no world is left inside. `for` and `repeat` loops are never cut short.

- **Solved, when they cycle.** When enumerating, a `while` or `loop` whose worlds come back to a state they were in at the start of an earlier round is solved as an absorbing Markov chain from that round on. A state is the values of the variables read later. The engine finds every state reachable from the worlds inside, runs the body once from each, and solves for the expected number of visits to each state. That gives how much weight leaves by each way out: `break`, `return`, and observations that rule worlds out. The answer is exact up to floating-point rounding, and nothing is left unresolved. If some worlds can never leave, because no way out can be reached from their state, it's an error.
- **Counters are rewards.** A variable that the loop only adds to (`n += 1`, `cost = cost + price`), and that nothing else in the loop reads, doesn't decide what the loop does, so it doesn't make a state new: the loop can come back to a state when its other variables do. Such a loop is solved as a chain over its other variables, whose steps carry how much each reward grows. The law of each state and reward is followed step by step on the chain, as unrolling would follow its worlds but without running the body again, and like unrolling, it stops once the weight still inside is less than ε times the weight that entered (below), leaving that weight unresolved. The results are those of unrolling, up to rounding. A reward read by the loop's condition, or by any other statement in it, is an ordinary variable.
- **Unrolled, otherwise.** Some loops are unrolled instead:
  - one that never comes back to a state;
  - one whose body reports or prints, which happen once per visit;
  - one whose chain would have more states than the host allows (50,000 by default).

  An unrolled loop stops early once the weight still inside is less than ε times the weight that entered it (ε is 10⁻¹² by default, set with `@epsilon`). The weight left inside is **unresolved**.

**Infinite supports.** Distributions with infinitely many outcomes (`poisson`, `geometric`) drop outcomes whose probability is below 10⁻¹⁸. The dropped probability is the distribution's missing mass; drawing from it adds (weight × missing mass) to the unresolved weight, because the missing outcomes could go either way. Combining distributions combines their missing mass (for independent draws, 1 − Π(1 − mᵢ)).

**Laws too broad to list.** A `binomial`, `poisson` or `geometric` with more outcomes above that threshold than the outcome limit, like `geometric(1e-12)`, is kept as its law. Sampling draws from it directly, whether it's named or not, and `mean`, `variance` and `sd` of it are exact, as are `pmf`, `cdf`, quantiles and medians of a geometric. Anything that needs its outcomes, like enumerating a draw from it, arithmetic or a report of it, lists them, and so fails on the outcome limit.

**Bounds.** Every observation factor is at most 1, so unresolved weight U can only shrink with further observations. For an event with weight a among the weight Z that reached a report, the true probability therefore lies in

  [ a / (Z + U), (a + U) / (Z + U) ]

where U is all the weight left unresolved by the program. Reports print this range when it is visible at two decimals, and a single number otherwise. Means and quantiles are computed on the resolved part; when unresolved or missing weight is visible, the output says so, but no bound is claimed for them: a rare, very large value can move a mean arbitrarily.

**Numbers.** Weights are binary floating-point numbers with an extended exponent, so repeated observations can't underflow to zero. Sums are subject to rounding (about 10⁻¹⁵ relative). `--fractions` shows the simplest fraction within 10⁻¹³ of a probability, marked "≈": it's a hint for recognizing an answer, not a proof that the answer is exact. The engine's mode is called **enumeration**, not "exact", for these reasons.

## 11. Resource limits

Text limits count UTF-8 bytes, independently of the scalar positions used by the language. `Limits.max_string_bytes` bounds one string (16 MiB by default, 4 MiB in the playground); `max_string_alloc_bytes` bounds cumulative string payloads produced during a run (256 MiB by default, 64 MiB in the playground), shared across sampled workers. The latter is an allocation allowance, not live memory: results are not refunded when dropped, temporary capacity and metadata are excluded, and shared values are not charged again merely for being referenced. Input loading has separate byte/value limits; loaded string sizes are also checked against the runtime's per-string limit before execution.

String scans charge work in proportion to UTF-8 length. Comparing collections, with `==`, `!=`, an ordering or a list's `contains`, charges a unit for each pair of elements compared, and copying a collection to change it, because something else holds it, a unit for each element copied. Literal construction, concatenation, interpolation, formatting with `str`/`join`, case conversion, trimming, slicing, reversal and character extraction check result sizes and charge payloads before allocation or incremental buffer growth. `chars`, `split` and string iteration also check collection sizes. Large integer ranges can be sliced without allocating their elements. Limit failures produce resource-limit diagnostics.

The host running a program sets upper limits on: worlds per statement (when enumerating; sampled runs don't multiply), outcomes per distribution, total work, loop iterations, call depth, cached results, length of materialized collections, and output. A program's `@max_worlds` and `@max_iterations` can lower these limits, never raise them. Exceeding a limit, or cancelling a run, stops it with an error; so do language errors, except a fault in partial mode (below). The engine never crashes on a program: a crash is a bug in Probl, and it is reported as an internal error.

### Failure modes

A **fault** is a language error that depends on the values a world computes with, not on the program being wrong:

- `DivisionByZero`: division or remainder by zero;
- `DomainError`: a value outside what an operation is defined for: `sqrt(-1)`, `logit(0%)`, a negative count, chances that add up to more than 100%, a distribution's parameter (`normal(0, 0)`, `bernoulli(1.5)`);
- `IndexOutOfBounds`: an index past the end, or a slice that doesn't fit;
- `MissingKey`: a key that isn't in a map, or an item that isn't in a bag;
- `EmptyCollection`: a collection or a bag with nothing in it, where an element is needed;
- `ConversionError`: an explicit conversion that can't represent its value: `prob(1.5)`, an invalid `date`;
- `NumericOverflow`: a result too large to represent: a float that isn't finite, a date out of range.

Other errors are not faults, and always stop the run: wrong types or arities, a declared type that a value fails, effects a callback isn't allowed, impossible evidence, unsupported features, limits, cancellation and internal errors.

A world stops at its first fault that no `catch` takes (below). The **failure mode** decides what happens to the others:

- **total**: the fault stops the run, with its diagnostic, as any other error does.
- **partial**: the world that failed ends there, and the other worlds finish; when sampling, so do the other runs. Nothing takes the failed world's place: no placeholder value, and no run drawn again to replace it.

The default follows the mode the run uses, whatever the program's `@mode` says: total when enumerating, partial when sampling. `@on_error total` or `@on_error partial` chooses for a program, and a host's choice (`--on-error`, `Options::on_error`) wins over the program's.

**What fails together.** A fault fails the world that ran the operation. A call fails in the caller's worlds that took its failing paths: a function that branches can fail in some of them only. An operation on a recipe that can't be built, like `1 / (d6 - 1)`, fails its whole world, and so do a `simulate` block one of whose local paths fails and a collection callback that fails on any element: their results are built whole or not at all.

**Reports.** A report describes the worlds that reached it, as it does without failures. A world that fails after a report keeps its contribution there, and it doesn't reach later reports, like a world that took another branch. Since no evidence can follow a report (section 7), a failure never changes a report already made.

**How much failed.** A failed world's weight is the weight it had when it failed. When no evidence can be applied after its fault (later on its path, in a later round of a loop around the fault, or after the call it failed in), that weight is final and adds to the finished worlds': the result gives the share that failed, reach counts the failed worlds in its denominator, and the evidence includes them. Otherwise, the failed worlds never met evidence that the finished ones did, and the two can't be added up: the failed share and reach are unavailable, and the summary gives only the finished worlds' contribution to the evidence, saying so. The same goes when enumerating if the failed worlds' weight includes another number of densities than the finished worlds' (section 13). When sampling, the result also counts the runs that failed, and names the first in batch order.

**Partial results.** A run where some worlds failed is a partial result. Its summary line says `partial result`, with the share that failed (when enumerating) or the number of runs that failed (when sampling). After the reports, a `failed` section lists each place and kind of fault, with how much failed there:

```text
enumerated · partial result · 16.67% failed

y    mean 0.46 · sd 0.29 · 5% 0.20 · median 0.33 · 95% 1.00 (reached in 83.33% of worlds)

failed
  line 2: division by zero    16.67%
```

`probl run` prints it, then a diagnostic for each place, and exits with status 3 (status 1 when no world finished). The library returns it in the run's error, as `Error::partial`, so a caller that only handles success doesn't mistake it for a complete answer. A partial result is reproducible as any other: the same program, data, date, seed and engine version give the same output and the same failures on any number of threads.

**When a fault stops the run.** In total mode, the diagnostic of the fault that stopped the run has a note saying for which values the operation failed, and, when it can be established, how often:

```text
Error: division by zero
   ╭─[ model.probl:2:7 ]
   │
 2 │ print(1 / x)
   │       ──┬──
   │         ╰──── here
   │
   │ Note: fails for 16.67% of the weight reaching this operation, for example when x = 0
───╯
```

- **The example** is the failing world's own values of the operation's inputs: a variable by its name, another expression by its source, a literal not at all, and a long value cut short.
- **The share**, when enumerating, is of the weight of the statement's worlds that reach the operation, including the evidence so far. It isn't the probability that the program fails. The worlds already through the statement passed the operation; the others are checked by evaluating what the statement evaluates in them, which prints nothing and changes nothing. The share is given only for an assignment, a report or a call of a built-in in the main program, outside `try`, a function call, `simulate`, a callback and a loop being solved; when every world reaches the operation (it isn't on the right of an `and` or `or`), nothing else fails first in the worlds checked, no callback or `simulate` would have to run, and the weights have the same number of densities. Inside a loop running pass by pass, it's labelled `on this pass through the loop`. Otherwise only the example is given: `for example, it fails when n = 0`.
- **When sampling**, the note names the run instead: `fails in run 19 of 1,000 (seed 0), when x = 0`. Runs are numbered from 1; a share of the runs isn't estimated, since the run stopped at the first failure.

The library gives the same as `Error::fault`: the inputs, the share and whether it's per loop pass, and the run, each absent when unavailable, which doesn't mean zero.

A partial result's diagnostics give the same example, from the first world or run that failed at each place: `it failed in 16.67% of the worlds, for example when x = 0`, or `it failed in 176 of 1,000 runs, first in run 19, when x = 0`. The library gives it as each `Failure`'s `fault()`.

### Catching faults

`try { body } catch F { … } catch { … }` is an expression. In each world it runs the body, and its value is the body's. A world where the body faults goes on in the first `catch`, in source order, that names the fault, or that names none: a `catch` without a name takes every fault. The `try`'s value is then the catch's.

```probl
let x ~ d6 - 1
let y = try { 1 / x } catch DivisionByZero { 0 }
report y        # mean 137/360: the worlds where x is 0 give 0
```

- **What the caught world keeps.** It goes on from its fault: the statements before it stay done, draws made before it aren't made again, and its weight includes the evidence applied before it. The statement that faulted has no effect: an assignment whose value faulted doesn't happen. Variables declared in the body aren't visible in the catch; the variables around the `try` are, with the values the body gave them.
- **Where faults come from.** Anywhere in the body, including the functions it calls, at any depth. A call's paths that fault reach the caller's `try`, which catches them in the caller's world as it was at the call, with those paths' weight; its other paths go on as usual. `simulate` blocks and collection callbacks fault whole, as in partial mode, and a `try` inside them catches locally.
- **What isn't caught.** Only faults: a `catch` without a name takes every fault, not other errors. A fault that none of a `try`'s catches takes goes on to the `try` around it, then up the calls, then to the failure mode. A fault in a catch is for the `try`s around this one, not for its other catches.
- **Caught faults aren't failures.** A caught world finishes as any other world: it counts in no failed share, and doesn't make a result partial, in either failure mode.
- **Evidence.** A catch can observe as any code can: `catch DivisionByZero { observe false; 0 }` leaves out, as evidence, the worlds where the body divided by zero. A catch can run after anything in its body, so the rule that no evidence follows a report (section 7) treats it as coming after the body.
- **Names.** Naming a fault that doesn't exist is a compile error, and a catch that an earlier one already covers is a warning. A catch can't read the fault's message, and there's no `finally`.

## 12. How this document is checked

The crate `probl-oracle` is a second implementation of sections 1–9, for the discrete part of the language whose loops end. It shares only the parser with the engine and is deliberately naive: it follows every path on its own (no merging, no liveness analysis, no memoization), evaluates operands left to right one world at a time, and computes weights as exact fractions.

Its tests generate thousands of programs from that part of the language, run each one through both implementations, and require the same evidence, the same unnormalized weight for every value at every report, or an error from both. The engine runs with merging and memoization on and off. A hand-written corpus covers each rule above, and a fuzzing test feeds mutated programs to the parser, the compiler and the engine under small limits, which must never crash (section 11).

Sampling (section 14) is checked against enumeration on the same generated programs: every estimate must be within six standard errors of the exact value, and the standard errors must be calibrated (across thousands of estimates, the mean squared error in standard errors is close to 1). The samplers of section 13 are checked against their CDFs with Kolmogorov–Smirnov and chi-square tests.

## 13. Continuous distributions

`normal(mean, sd)`, `lognormal(mu, sigma)`, `uniform(lo, hi)`, `beta(a, b)`, `gamma(shape, scale)`, `exponential(rate)`, `triangular(lo, mode, hi)` and `pert(lo, mode, hi)` are continuous distributions. Four more describe an estimate by a central interval, at 90% or at a level given as a probability strictly between 0 and 100%:

- `estimate90(lo, hi)` is the lognormal whose 5% and 95% quantiles are `lo` and `hi`. Both must be positive.
- `estimate(lo, hi, level)` is the lognormal whose `(1 − level) / 2` and `(1 + level) / 2` quantiles are `lo` and `hi`: `estimate(5, 10, 80%)` has its 10% and 90% points at 5 and 10. `estimate(lo, hi, 90%)` is `estimate90(lo, hi)`, exactly.
- `normal_estimate90(lo, hi)` and `normal_estimate(lo, hi, level)` are the normals with those quantiles, for quantities that can be zero or negative.

The shape is in the name, never chosen from the ends. A level of 0% or 100% is a `DomainError`. Values fall outside the ends with the remaining probability: an estimate isn't a range, which `lo..hi` writes. `a to b` and `normal_range` are compile errors that name their replacements; see the [estimates design](design/estimates.md).

A scalar continuous distribution is a `dist[float]`, and a recipe like any other distribution (section 2). What can be done with one:

- **Draw from it** with `~`. Sampling produces a concrete float (section 14). Enumeration retains an analytic float with a unique draw identity, subject to the operations below.
- **Compare it with a number.** `normal(0, 1) > 1.96` is a `dist[bool]`, true with probability 1 − F(1.96), where F is the distribution's CDF; this works in both modes. `==` is never true.
- **Ask about it.** `mean`, `sd`, `variance`, `median`, `quantile`, `cdf` and `pdf` use the formulas. Reporting the recipe directly in enumeration displays its numeric summary.
- **Choose among them.** A choice with continuous options, such as `one_of([normal(0, 1), 5])` or `chance { 35% => estimate90(1, 3), else => 0 }` used as a value, is a mixture: drawing from it chooses an option with its probability, then draws from that option.
- **Use it as evidence.** `observe v from D` with a continuous `D`, or a mixture of continuous distributions, multiplies the weight by D's density at `v`, which can be more than 1. Enumeration computes it as a logarithm, so that a density far into a tail doesn't round to 0, and the summary gives the evidence as a logarithm too: `log evidence -1.1380`. A density is per unit of what it observes, so when enumerating, weights are only compared and added up when they include as many densities, and some programs are rejected as unsupported: one where worlds observe different numbers of continuous values (in a branch, or a loop that runs a varying number of times), one that observes a continuous value inside a function, and one with unresolved weight, which could have any density at the value. In partial mode, the failed weight counts in the evidence and in reach only when it includes as many densities as the finished worlds' (section 11). A loop whose body observes a continuous value is unrolled, not solved as a Markov chain, whose transitions are probabilities.

Continuous statistical queries return only finite results. A mathematically unbounded 0%/100% quantile, a singular density, numerical failure or overflow produces an error; there is no extended-real infinity value from these queries. Densities may exceed one. Means and spreads use centered/scaled formulas, and SD is computed directly rather than by overflowing a variance first. Underflow and finite rounding remain possible. Numeric report summaries label unrepresentable fields "out of range".

Arithmetic on an undrawn continuous recipe (`normal(0, 1) * 2`) and comparisons between continuous recipes remain unsupported. Bind an outcome first.

### Joint normal vectors

`multivariate_normal(means, covariance)` constructs a `dist[list[float]]` without
consuming random numbers, in either mode and in pure callbacks. Both arguments
must be settled lists: `means` contains finite real numbers, and `covariance`
contains equally sized numeric rows. Integers and probabilities use checked
numeric-to-float conversion. Booleans, complex values, ranges, unresolved analytic
outcomes and distribution-valued entries are rejected; uncertain parameters are
never implicitly lifted. Shape/domain errors use `DomainError`, numeric conversion
or draw overflow uses `NumericOverflow`, and resource exhaustion uses `Limit`.

Require matching nonempty dimensions, at most 64 (a host may lower this ceiling),
and finite entries in both triangles. Diagonal entries are **variances**, not
standard deviations, and must be nonnegative. A zero diagonal requires an exactly
zero row and column. For positive standard deviations `s_i = sqrt(cov[i,i])`,
normalize off-diagonal entries by dividing first by the larger standard deviation,
then the smaller. Normalized magnitude must be at most `1 + tau`, and opposite
entries must differ by at most `tau = 64*d*f64::EPSILON`; use their midpoint.

Factor the normalized matrix with complete diagonal-pivoted Cholesky, breaking
ties by lowest original coordinate. Stop at a residual pivot of at most `tau`,
then require **every** entry of the normalized residual to be finite and have
magnitude at most `tau`. This floating-point acceptance rule supports singular
matrices; it can collapse small positive modes or accept small negative modes.
It is not an exact PSD proof or a nearest-PSD repair. No jitter is added. See the
[numerical record](multivariate-normal-prototype.md) for fixtures and limitations.

In sample mode, `let x ~ d` consumes exactly `rank` standard normals in pivot-column
order and returns one list, in original coordinate order. Each coordinate is its
mean plus its standard deviation times the fixed-order factor dot product. Reading
`x` again reuses that draw; another `~ d` draws independently. Zero-rank recipes
consume no RNG. Finite choices of recipes first select a component, then draw its
whole vector. `report d` samples one vector at that visit; reporting a finite
mixture samples each continuous component with its original weight, as for scalar
continuous reports. Drawn components support ordinary scalar reports, charts and
collection policies; a whole list is not a numeric summary-collector input.

Enumeration of a vector draw or report is `Unsupported`, including zero-rank
recipes and draws inside `simulate` in either outer mode. Density/likelihood and
statistical queries (`observe ... from`, `pdf`, `cdf`, `pmf`, `P`, `mean`, `sd`,
`variance`, medians, quantiles and support/extrema) are unsupported, including
finite mixtures containing a vector recipe. Arithmetic, equality/ordering
comparisons, indexing and mapping on an undrawn recipe are unsupported. Draw in
sample mode and work on the returned list. Construction is pure; drawing in a
collection callback remains forbidden.
Scalar mixture/truncation/binning and analytic/conjugate transforms are not added
for this family.

Recipes can be stored, passed, printed and annotated `dist[list[float]]`.
Structural identity for keys/merging uses the converted finite means and covariance
entries, with signed zeros equal, independently of factor roundoff or cache state.
This does not define probabilistic comparison operators on undrawn recipes.
Factors are shared, and a bounded per-interpreter cache keeps the latest covariance
at each constructor site; means are revalidated/copied on hits. The cache clears
at sampling batch boundaries and never caches draws. Work/cancellation checks
and a shared live-byte limit cover conversion buffers, recipes, factors, cache
storage and scratch, retaining charges until the last owner drops. Returned
lists and pre-existing model values are outside that byte allowance. Successful
seeded results are independent of cache capacity and worker count; tight shared
memory limits can depend on scheduling. See the [resource contract](multivariate-normal-kernel.md).

### Analytic outcomes in enumeration

```probl
let x ~ uniform(0, 2)
let y = x + 1
observe x > 1
report y                 # uniform(2, 3): mean 2.5, sd ≈0.289
report x + x             # uniform(2, 4), using the same x twice
report x - x             # 0.0
report y > 2.5           # 50%
```

The observation has 50% evidence. `typeof x` remains `"float"`, and `typeof (x > 1)` is `"bool"`. The internal analytic representation does not turn a bound outcome back into a distribution recipe. Assigning or drawing an already bound scalar (`let alias ~ x`) retains its identity. Separate `~` operations on recipes create independent identities, including draws inside separate function calls.

Supported arithmetic is affine in a single continuous draw: addition/subtraction of settled numbers, multiplication/division by settled numbers, negation, and addition/subtraction of expressions derived from the same draw. Sums of different normal draws are below. Multiplication by zero and cancellation produce ordinary floats. Division by zero is an error. Finite drawn values can supply the coefficients, so enumeration can produce mixtures of affine marginals.

`abs`, `min`, `max`, `clamp` with settled bounds, and `minimum`/`maximum` of a list stay exact too: their result is affine on each piece of the draw's range, as `if x < 0 { -x } else { x }` is, without splitting the world. A piece can be constant. `max(x, 0)` is 0 with the probability that `x` is negative, so `max(x, 0) == 0` is an event with that probability, and a report's CDF and quantiles include the jump. The result is a float, even where a bound is an int. Arithmetic combines the pieces of one draw, as in `abs(x) - x`; a product or quotient needs a factor or divisor that is constant on each piece. An outcome has at most 100,000 pieces: folding one again and again, as `y = abs(2 * y - 1)` in a loop does, reaches that limit.

Comparisons against numbers, or between affine expressions of the same draw, produce boolean events. `observe` restricts the underlying draw, and `if`/`while` split and restrict it in each branch. Conditions on one draw can use `and`, `or`, `not`, and boolean equality; disjoint accepted intervals are retained. A stored event refers to that same draw, so observing it twice applies its evidence once. Equality to a single number has probability zero where a continuous outcome isn't constant; identity comparisons such as `x == x` are true. A point likelihood `observe v from D` with a continuous `D` weighs finite worlds by densities (section 13); `v` and D's parameters can't be analytic outcomes, except as the exact updates below.

**Exact updates.** A conjugate observation of a draw updates the draw's distribution in its world, as the sampler's delayed draws do (section 14): `observe k from binomial(n, p)`, `observe b from bernoulli(p)` and `score p` for a `p` drawn from a beta, `observe k from poisson(r)` for an `r` drawn from a gamma, and `observe y from normal(mu, sd)` for a `mu` drawn from a normal, where the parameter is the variable itself and the rest are settled. A uniform probability within [0, 1] counts as a beta(1, 1) on its range, and an exponential rate as a gamma with shape 1. The draw keeps its identity: aliases, stored events and closures see its posterior. A draw already restricted, by `observe p > 0.5` say, stays restricted, and the evidence includes the ratio of the posterior's and the distribution's probability there before the update, so a restriction and an update give the same result in either order. `if p`, `~bernoulli(p)` and `~binomial(n, p)` for a `p` drawn from a beta split the world by outcome, each with its own posterior: `if p` takes its first branch with weight E[p] and `p` updated as by a success, so two branches on the same `p` stay correlated.

**Nonlinear functions.** Squares, square roots, exponentials, logarithms and reciprocals of a draw keep its identity too: `x * x`, `x ^ 2`, any product or sum that is a polynomial of degree 2 or less in the draw, `sqrt`, `exp`, `ln` and their kin (`exp2`, `expm1`, `log10`, `log2`, `log1p`), `c / x` and `c ^ x`. Each is monotone on each piece of the draw's range, a square splitting at its vertex and a reciprocal at its pole, so CDFs, quantiles, comparisons, observations, rounding and `min`/`max` come from inverse images, exactly. `observe exp(z) > 2` restricts `z` to above ln 2. A mean and sd come from formulas where the draw's family has one for the function: uniform for all of them; normal for squares and exponentials; lognormal for squares, roots, reciprocals and logarithms; gamma and exponential for squares, roots, reciprocals and exponentials (of rates below the scale's inverse); beta for squares and roots. Otherwise, or where the moment diverges, as 1/x's does across 0, a report shows the mean and sd as unavailable, with the quantiles. Where a function isn't defined for the outcome, as `sqrt` of a negative number, with positive probability: everywhere is the fault a number would make; on part of the range isn't supported yet. Other compositions (`exp(x * x)`), higher powers, and trigonometry need sampling.

**Rounding.** `floor`, `ceil`, `trunc` and `round` (without decimal places) retain a draw's identity and produce ints. Small bounded supports split into finitely many values: for `x ~ uniform(0, 3)`, `floor(x)` is 0, 1 and 2, a third each. Constant pieces follow the ordinary rounding rule, including `round`'s ties away from zero. Assigning a small finite result splits the world, making its value a plain int that can index a list. Broad or unbounded affine draws instead retain a lazy rounding transform: `let n: int = round(x)` works for a normal draw without listing infinitely many outcomes. Comparisons and observations use the inverse images of its bins, and arithmetic preserves its integer type. Lazy integers cannot serve as indices or iteration bounds without finite world expansion; use sampling for those operations. Rounding to decimal places and unsupported compositions still require sampling. These rules also allow `start + days(round(x))` for a date; an unrounded fractional-day duration remains an error in both modes.

**Events of several draws.** Conditions on different draws combine when the draws are independent: for two draws, `x > 0 and y > 0` is an event with probability P(x > 0) P(y > 0), and `and`, `or`, `not` and boolean equality combine any number of them. Observing one, or branching on one, splits the world into parts in each of which every draw has an interval set of its own, each part with its probability: `observe x > 0 or y > 0` leaves the part where `x > 0`, and the part where `x ≤ 0` and `y > 0`. The evidence and each draw's posterior are exact, and `report v by` such an event groups the parts by side. Events of draws that depend on each other, as `x` and `x + y` do, don't combine yet.

**Sums of normal draws.** Sums and differences of normal draws with settled coefficients are normal: `x + y`, `x - 2 * y + 3`. A draw from a normal distribution whose mean is such an outcome, `let y ~ normal(mu, 1)`, is the mean plus a fresh normal draw: `y` has variance 2 and covariance 1 with `mu`, so `y - mu` has variance 1. Observing a value from a normal distribution whose mean is such an outcome, with a settled standard deviation, updates its draws together by the joint normal update: after `observe 1.5 from normal(y, 0.5)`, `mu` and `y` are normal with their covariance, and the evidence is the density of 1.5 under `y + 0.5 z`'s distribution, for a standard normal `z`. A mean that's affine in one draw, like `normal(2 * mu, 1)`, gives that draw's conjugate update, restricted or not. The functions above apply to a sum as to one draw (`abs(x - y)`, `exp(x + y)`, comparisons), and reports show its normal marginal. A sum stays normal only while its draws are unrestricted: after `observe x > 0`, `x + y` is a truncated normal plus a normal, which isn't supported. Conditions on a sum, like `observe x + y > 0`, would make its draws a truncated joint distribution, and aren't supported either: a comparison of a sum can be reported, or combined into an event that's reported. Products of different draws, and sums with draws of other families, need sampling.

Restrictions follow aliases in lists, records, map values, and closures, and flow back from ordinary function calls even when the function returns a plain value. Collection callbacks can perform affine calculations but retain their existing effect restrictions. Built-ins that move values without looking at them keep outcomes as they are: `get` with a settled index or key, `slice`, `reverse`, `push`, `pop`, `insert`, `remove`, `zip`, `enumerate`, `keys`, `values` and `len`. `sum` and `mean` of a list of outcomes of one draw are affine in it: `mean([x, x + 1])` is `x + 0.5`. Reports combine conditional continuous marginals and numeric point masses using their weights, and display mean, standard deviation, and quantiles; a distribution of outcomes, such as `max(x, d6)`, reports as their mixture. Grouping by a settled discrete key works, and so does grouping by an event of a draw: `report x by x > 1` has two groups, each with its part of `x`. The CDF of a bound outcome can be reported as an event: `report y <= threshold`. These results use floating-point formulas and numerical CDF inversion, with no Monte Carlo error; they are not symbolic exact real arithmetic.

This implementation deliberately rejects unsupported uses with a sampling diagnostic: other nonlinear arithmetic, expressions combining different continuous draws other than sums of normal ones, continuous distribution parameters or probability conditions derived from a draw (other than the exact updates and normal means above, so `1 - p` as a probability or `p` as a weight in `chance` still needs sampling), analytic collection keys/indices, built-ins that compare or order outcomes (`sort`, `contains`, `highest`, …), grouping by a continuous outcome (`report true by x` would have infinitely many groups), and reports that mix records or lists of outcomes with other values, or with records of other fields (section 9). Reports cannot mix continuous marginals with nonnumeric outcomes. Built-ins that need concrete scalar outcomes, including conversions and text formatting, require sampling. `mean(x)` and `P(x > 1)` instead produce ordinary type errors in both modes: `x` is a scalar and `x > 1` is a fact in each world, not an explicit population. Use reports to summarize across worlds; distribution queries such as `mean(uniform(0, 2))` retain their existing meaning.

Continuous draws inside `simulate` make a distribution whose outcomes own their draws, so that each draw from it is fresh and its parts stay correlated (section 8); capturing analytic outcomes into `simulate` remains unsupported. Ordinary functions can already return analytic outcomes. Cyclic loops involving analytic state use bounded unrolling and the usual iteration/work limits rather than the finite-state Markov solver.

A comparison's tail can be too small for binary64 CDF coordinates: about 8.3
standard deviations above a normal's mean, or 38 below. An ordinary program
rounds it, so `normal(0, 1) < 9` is `true`, as a report would print it. A model
test (section 17) mustn't certify a check from a rounded constant: there a
comparison keeps a tail its probability can't hold, and one its CDF can't is a
capability error. Internal numeric CDF queries still use binary64 precision.

### Numerical integration

`@integrate`, or `@integrate 1e-6` with a relative tolerance (1e-9 by default, at most 0.001), lets enumeration compute by numerical integration what has no formula. The host can turn it on too (`--integrate`, `Options::integrate`). It's opt-in because its results are approximations beyond rounding: the summary line says `integrated to 1e-9`, and the library's `Outcome::integration()` gives the tolerance. Then every probability, summary and the evidence of the run can be approximate to about that tolerance. Results that didn't need it aren't marked.

What it computes:

- **Observations of one draw that aren't conjugate.** `observe v from D(…)` with `D` one of `normal`, `lognormal`, `uniform`, `beta`, `gamma`, `exponential`, `binomial`, `bernoulli`, `poisson` and `geometric`, whose parameters are outcomes of one draw (`bernoulli(1 - p)`, `poisson(rate)` for a lognormal `rate`, `normal(mu * mu, 0.5)`), weighs the draw by the likelihood: its posterior is its distribution times the product of such likelihoods, normalized. Conjugate observations of a draw without a likelihood stay exact updates. The draw keeps its identity: conditions, events, `if`, `report … by`, rounding and the functions of section 13 apply to it, and later observations of it add to its likelihood. The evidence is the likelihood's mean, a density when `D` is continuous (section 13).
- **Means and spreads without a formula**, like `exp(p)` for a `p` drawn from a beta.

How: the draw's posterior is a weight on its CDF coordinates, which are bounded, so a draw with infinite tails is integrated over [0, 1]. A table of the weight's integral, made once per likelihood by an adaptive 21-point Gauss–Kronrod rule, answers probabilities, CDFs and quantiles. Its breakpoints are where parameters change function, and around the highest points of the weight on a grid, graded outward. Means integrate the outcome times the weight, to the tolerance relative to the integral of its absolute value.

Each integral must reach the tolerance by its own error estimate. An observation whose integral doesn't is an `Unsupported` error; a mean or sd that doesn't, as one that doesn't exist (the mean of `1/x` where the posterior doesn't vanish at 0), shows as unavailable. An error estimate isn't a bound: in particular, a peak of the likelihood much narrower than the grid, in the draw's coordinates, can go unseen. A parameter outside its range (a probability outside [0, 1], a rate or spread of 0 or less) is the fault a number would make where it's outside everywhere, and isn't supported where it's outside on part of the draw's range with positive probability, as section 13's contract says.

Integration is one-dimensional: an observation whose parameters are outcomes of several draws, or of a sum of normal draws, isn't supported, nor is a draw from a distribution whose probability is weighted (`~bernoulli(p)` after a non-conjugate observation of `p`). When sampling, observations weigh runs as usual, and only `simulate`, which enumerates, can integrate: a draw from such a recipe inverts its likelihood's table.

## 14. Sampling

`@mode sample(runs: n, seed: s)` estimates the same model as sections 1–13 by following `n` random paths through the program, called **runs**, instead of every path.

- **A run is a single world.** Where enumeration would split a world (probabilistic conditions, `chance`, `~`, taking a card, calling a function), a run takes one branch, chosen with that branch's probability, and its weight doesn't change. Boolean conditions follow the already-drawn outcome.
- **Weights come from evidence.** `observe` multiplies a run's weight as in section 7 (likelihood weighting). A run that is ruled out has weight zero.
- **Runs are independent.** They don't merge, and calls aren't memoized, so every call makes its own choices. A function may call itself with the same arguments: each call chooses its own path. Unbounded loops aren't cut short; the iteration limit still applies.
- **`simulate` is enumerated.** Inside each run, a `simulate` block is computed exactly, by enumeration, as in section 8, so its result has no sampling error. A block outside the supported local inference subset (including a continuous draw or a captured analytic outcome) is an error, even when sampling: estimates inside estimates aren't supported yet.
- **Reproducible.** The same program, input data, execution-date snapshot, seed and version of Probl give the same output on any machine, with any number of threads. Runs go in batches of 1,000, each with a random stream of its own, derived from the seed and the batch's number. Batches may run at the same time, but they're combined in order: the estimates, what `print` shows and the first error are those of running them one after another. Only whether a run reaches a host's limit on work, which the threads share, can depend on timing.
- The missing mass of infinite discrete distributions (below 10⁻¹⁸, section 10) is ignored.

**Estimates.** Let the runs end with weights w₁…wₙ. A run's weight when it reaches a report is its final weight, since no observation may follow a report (section 7). A report's estimates are averages over the runs, weighted and normalized:

- A **probability** is estimated as p̂ = Σ wᵢ aᵢ / Σ wᵢ bᵢ, where bᵢ is the number of times run i reached the report (0 or 1, except for per-visit reports), and aᵢ adds up, over those times, the probability that the reported fact was true: 1 or 0 for a fact, its true-outcome weight for a `dist[bool]`. A reported finite distribution isn't drawn: each of its outcomes counts with its probability. (A continuous one can't list its outcomes, so it's drawn once.) The probabilities of other values are estimated the same way.
- Its **standard error** is √(Σ wᵢ² (aᵢ − p̂ bᵢ)²) / Σ wᵢ bᵢ (the delta method; with equal weights, this is √(p̂(1 − p̂)/n)). Probabilities are printed with it, rounded to its precision: `46.1% ± 0.3%`.
- A **mean** is estimated the same way, with aᵢ adding up the reported values, and printed with its standard error when that shows at the printed precision. Standard deviations and quantiles are those of the weighted runs, with no error estimate.
- Datetime and duration mean errors retain their time dimension: duration for a datetime or duration mean, squared duration for a squared-duration mean. Relative coordinates preserve small spreads around large calendar values. Repeated visits within one run remain one independent contribution to the error estimate.
- A report's **reach** is the weight of the runs that reached it, divided by the weight of all runs.
- The **effective sample size** (Σ wᵢ)² / Σ wᵢ² is printed when observations made the weights unequal. It says how many equally weighted runs the estimates are worth; when it's small, the estimates and their standard errors are unreliable.

**Reliability of individual reports.** Each report/key records how many independent runs contributed; repeated visits from one run count once. Its effective sample size uses that estimator's denominator contributions: `(Σ wᵢ bᵢ)² / Σ (wᵢ bᵢ)²`. A report/key below 30 effective contributions displays a low-support note with both counts, including in numeric and categorical tables. Thirty is a display heuristic, not a guarantee that an estimate above it is accurate.

For an ordinary Bernoulli report with at most one contribution per world/key, no possible outer observations, equal weights and no integrated distributions, the output uses a labelled **two-sided 95% Wilson score interval** when fewer than 30 runs contributed or all outcomes agree. It replaces the usual standard-error display in those cases; it is not a ± one-standard-error interval. See the [NIST formula](https://www.itl.nist.gov/div898/handbook/prc/section2/prc241.htm). With two successes in two trials the interval is approximately 34.24%–100%, rather than `100% ± 0%`.

Wilson intervals are not applied to weighted, per-visit or integrated reports. When the computed empirical error is zero for an ordinary sampled probability, the display says the MC error is not estimable. A finite distribution reported directly integrates its outcomes rather than drawing them; a zero error is labelled `zero empirical MC error; integrated outcomes`, without a binomial interval. These statements describe the estimator on the observed runs, not proof that unvisited outcomes are impossible. The raw delta-method standard-error accessors retain their value, including zero when the empirical variance vanishes or is below numerical resolution.

**Evidence.** When the program observes, the evidence (section 7) is estimated by the average final weight of the runs, Ẑ = Σ wᵢ / n, counting the runs ruled out as 0. Ẑ is unbiased. Its standard error, relative to Ẑ, is √((n / ESS − 1) / (n − 1)), where ESS is the effective sample size.

- **Probabilities only.** When every observation is of a probability (facts, and values of discrete distributions), Ẑ estimates the probability of the evidence. It's printed like enumeration's, with its standard error: `evidence 3.24% ± 0.05%`. Below 0.01%, it's printed in scientific notation with its relative error: `evidence 1.23e-14 (± 0.6%)`.
- **Densities.** An observation of a continuous value multiplies by a density (section 13), so then Ẑ estimates a density, whose scale depends on the units. It's printed as its natural logarithm, whose standard error is Ẑ's relative one: `log evidence -42.31 ± 0.01`. The difference between two models' log evidence on the same data is the logarithm of their Bayes factor.

When few runs carry the weight (a small effective sample size), this estimate is unreliable too, and more often too low than too high. If every run is ruled out, it's an error: the evidence is impossible, or too unlikely for this number of runs.

**Exact updates for conjugate priors.** Unless whoever runs the program turns them off (`probl run --no-conjugate`), some variables are updated exactly instead of being drawn and weighted by the evidence. This changes which random numbers a seed gives, and the variance of the estimates, not what they estimate.

- **Delayed draws.** A draw `x ~ D` into a whole variable, outside `simulate`, is *delayed* when the function it's in also observes `x` in one of the forms below, and `D`'s value is a single beta, gamma or normal distribution. `D` is evaluated and checked at the draw, as usual. `x` then holds `D` internally: no expression can read it in that state.
- **Exact updates.** Each of these observations of a delayed `x` multiplies the run's weight by the probability of what's observed (a density for `normal`) given `x`'s current distribution. It then replaces that distribution with `x`'s distribution given the observation:

  | `x`'s distribution | Observation | Afterwards | The weight multiplies by |
  |---|---|---|---|
  | `beta(α, β)` | `observe k from binomial(n, x)` | `beta(α + k, β + n − k)` | C(n, k) B(α + k, β + n − k) / B(α, β) |
  | `beta(α, β)` | `observe v from bernoulli(x)` | `beta(α + 1, β)` if v, `beta(α, β + 1)` if not | α / (α + β), or β / (α + β) |
  | `gamma(s, θ)` | `observe k from poisson(x)` | `gamma(s + k, θ / (1 + θ))` | Γ(s + k) / (Γ(s) k!) · (θ / (1 + θ))ᵏ (1 + θ)⁻ˢ |
  | `normal(μ, σ)` | `observe y from normal(x, τ)` | `normal(μ + g(y − μ), στ / √(σ² + τ²))`, where g = σ² / (σ² + τ²) | the normal density of `y` with mean μ and standard deviation √(σ² + τ²) |

  `x` must be the parameter, written as itself or with an explicit `prob(x)` for beta likelihoods, and appear nowhere else in the observation. The observation's other parts must be plain values; they're evaluated and checked as when `x` is drawn, with the same errors. A value the distribution can't produce, such as a count above `n`, makes the run impossible.
- **Drawing.** Any other statement that reads a delayed `x` draws it first, from its current distribution, and `x` is an ordinary number from then on. That includes every expression, a call or closure that captures `x`, and an observation in another form, or of a family that doesn't pair. A type check draws `x` only if some of its distribution's values could fail it, so `let p: float ~ beta(2, 3)` stays delayed. A beta draw is a float and converts at a probability-consuming boundary. A `prob` annotation currently materializes and converts the draw at that annotation; leave the draw unannotated to retain exact updates before its first ordinary use. A delayed variable that's assigned, or never read again, is never drawn.
- **The same model.** Drawing `x` from its updated distribution, with the weight multiplied by the probability of each observation given the distribution before it, gives the same expected weight to every outcome as drawing `x` at `~` and weighting by each observation given `x`. So every report and the evidence estimate the same quantities, and runs are still independent: the estimators and standard errors above apply unchanged. When every observation is an exact update and nothing else random affects the weights, every run ends with the same weight. The effective sample size is then n, and Ẑ is the evidence itself, with a standard error of 0. The reports still have sampling error.
- **Observations after the draw.** An observation made after `x` is drawn weights the runs as usual, and `x` was drawn from its distribution given the earlier observations only. When the later observations disagree with the earlier ones, that can leave fewer effective runs than drawing `x` from its prior would. Reading `x` only after all its observations avoids it.
- **Limits.** An exact update doesn't draw `x` or list the observed distribution's outcomes, so it doesn't reach the limits that drawing would, such as `poisson`'s rate above 10¹⁵. Probabilities are computed as logarithms, so an observation's probability can be far below the smallest floating-point number.

## 15. Data

`let name: T = read(path)` binds data read from outside the program, such as a CSV or JSON file ([reading data](data-input.md)).

- **Before running.** The data is read before the program runs, as a value of the declared type `T`. Data that doesn't fit `T` is an error, and the program doesn't run.
- **A constant.** The value is the same in every world and every run, as if it had been written in the program. Reading it splits nothing and weighs nothing: it isn't evidence. To condition on data, `observe` it.
- **Part of the input.** The same program, data, environment, execution-date snapshot and seed give the same output for a given engine version.

## 16. Files and imports

A program is its entry file, the file that's run, and the files it imports, directly or not.

**Identity and loading.** The host resolves each import's path, relative to the importing file, to a file and an identity: the command line uses canonical paths on disk, and requires the `.probl` suffix. A file is loaded and parsed once per compilation, however many files import it. Imports can't form a cycle, including a file importing itself; the error names the cycle. A program compiled from text alone, without a host that loads files, can't import.

**Syntax.** Imports come before everything else in a file: `import { a, b as c } from "./file.probl"` imports `a` and `b`, the latter under the name `c`. `export` before a `fn`, `type`, `enum`, or a top-level `let` or `var` that names one value, makes it importable. A bare `import "./file.probl"` is reserved, and an error.

**Names.** Each file has its own top-level names: functions, types, enums, enum variants and variables. An imported name refers to the exporting file's definition, so an enum or record type imported through two files is the same type. An enum's variants are imported with it, qualified (`Side.Left`), in expressions and patterns alike. In a pattern, a bare name that isn't a variant of the file's own enums binds a new variable, even when an imported enum has a variant of that name; the compiler warns about it. Importing a name the file doesn't export, importing a name twice, or importing a name the file also defines at its top level, is an error.

Annotations on exported functions, values and record fields must not expose a private named type, including inside containers or unions. Export that type too, or use a public type imported from its defining file. Private types remain usable inside function bodies.

**Evaluation.** Files are evaluated depth first: each file's imports, in the order they're written, then its own top level; a file already evaluated is skipped. Each file's top level runs once per run, in the program's worlds, before the first statement of any file that imports it. So the program means the same as its files' top levels written out in that order, each in a namespace of its own:

- A draw in a file's top level splits the program's worlds once: every file that imports the value sees the same outcome in each world.
- An observation or a score in a file's top level is evidence for the whole program, as anywhere else.
- `print` and `simulate` behave as anywhere. A fault in a file follows the run's failure mode (section 11).
- Only the entry file may `report` or set pragmas. Every other file is evaluated before the entry's first statement, so every observation in an imported file comes before every report (section 7).

**Values and functions.** An imported variable is read-only in the importing file, which can copy it (`var mine = x`). It has the exporting file's value once that file's top level has run, so an exported `var` gives its final value. A named function reads the variables of its own file when it's called (section 6), whichever file calls it.

**Data.** A `read` in an imported file reads a path relative to that file, under the same rules as in the entry file (section 15): before the run, once, as a constant.

## 17. Model tests

Explicit test sources contain named `test` blocks with setup followed by terminal
`expect` assertions. Each test evaluates imports, file fixtures and its own setup
afresh, in one joint population. Fixtures are read-only to test bodies. Boolean
assertions inspect the final population without conditioning it; boolean recipes
are integrated. A positive counterexample fails regardless of display rounding.
Supported analytic predicates are almost-sure checks. A comparison with a
nonzero tail beyond the analytic CDF's precision is a capability error, rather
than a predicate rounded to a constant. Sampling and numerical integration
requests are rejected by the test runner.

Assertions and diagnostic reports are read-only, including through callbacks.
Incomplete model or nested-inference weight prevents a pass; impossible evidence
and runtime faults are errors. Execution enumerates without sampling fallback.
Population reductions in expectations are not implemented yet and are rejected
explicitly. [Model tests](model-tests.md) describes the current CLI/library subset,
replay settings and structured results; the [design](design/imports-and-tests.md)
describes the remaining query and editor stages.

## 18. Not specified yet

- **Particles, beam search and merged runs** (audit D4): how merged samples keep their statistical bookkeeping, and when particles resample.
- **A general method for models that aren't conjugate**, such as MCMC: its target, its moves and its report estimators ([inference guide](inference.md), section 2).
- **Nested estimates** (D4): `simulate` blocks that must be sampled, and how their error affects decisions.
- **General continuous composition**, beyond the supported single-draw functions and threshold conditioning in §13; other transforms and combinations of independent continuous draws need further representation and inference contracts.
- **Reports that update with later evidence** (filtering and smoothing).
- **A fault's details in a catch**, such as its message: see the [error-handling proposal](design/error-handling.md).

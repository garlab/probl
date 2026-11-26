//! Continuous distributions and sampling (docs/semantics.md, sections 13 and
//! 14). The sampled checks use fixed seeds, and bounds of several standard
//! errors.

mod common;

use common::*;
use probl_engine::{Limits, Options};

/// The first report's probability and standard error.
fn estimate(src: &str) -> (f64, f64) {
    let out = outcome(src);
    let acc = out.reports[0].groups.values().next().expect("the report was reached");
    (acc.chance(), acc.chance_se())
}

/// The first report's mean and standard error.
fn sampled_mean(src: &str) -> (f64, f64) {
    let out = outcome(src);
    out.reports[0]
        .groups
        .values()
        .next()
        .expect("the report was reached")
        .mean_se()
}

#[track_caller]
fn within(estimate: (f64, f64), exact: f64, errors: f64) {
    let (x, se) = estimate;
    assert!(
        (x - exact).abs() <= errors * se.max(1e-12),
        "estimate {x} ± {se}, exact {exact}"
    );
}

#[test]
fn comparisons_with_numbers_are_exact_when_enumerating() {
    close(chance("report normal(0, 1) > 1.96"), 0.024997895148220435);
    close(chance("report 1.96 < normal(0, 1)"), 0.024997895148220435);
    close(chance("report uniform(0, 10) <= 2.5"), 0.25);
    close(chance("report normal(0, 1) == 0"), 0.0);
    // `estimate90(a, b)`: 5% and 95% quantiles at a and b.
    close(chance("report estimate90(3%, 7%) < 3%"), 0.05);
    close(chance("report normal_estimate90(-8%, 0%) > 0%"), 0.05);
    // Against a distribution of numbers: each outcome, weighted.
    close(chance("report uniform(0, 6) < d6"), 3.5 / 6.0);
}

#[test]
fn questions_use_the_formulas() {
    let value = |src: &str| distribution(src)[0].0.as_f64().unwrap();
    close(value("report mean(normal(3, 2))"), 3.0);
    close(value("report sd(uniform(0, 12))"), 12f64.sqrt());
    close(value("report median(estimate90(3%, 7%))"), (0.03f64 * 0.07).sqrt());
    close(value("report cdf(exponential(2), 1)"), 1.0 - (-2f64).exp());
    close(
        value("report pdf(normal(0, 1), 0)"),
        1.0 / (2.0 * std::f64::consts::PI).sqrt(),
    );
    assert!((value("report quantile(normal_estimate90(-8%, 0%), 0.05)") + 0.08).abs() < 1e-9);
    // A mixture of a distribution and a number.
    close(value("report mean(one_of([normal(0, 1), 10]))"), 5.0);
}

#[test]
fn unsupported_continuous_operations_need_sampling() {
    let e = error("let x ~ normal(0, 1)\nreport x*x*x");
    assert!(e.contains("nonlinear arithmetic"), "{e}");
    assert!(e.contains("@mode sample"), "{e}");
    let e = error("fn see() { observe 1 from normal(0, 1) }\nsee()\nreport true");
    assert!(
        e.contains("inside a function isn't supported when enumerating yet"),
        "{e}"
    );
    // Anything but comparing with a number needs a value.
    let e = error("report normal(0, 1) * 2 > 1");
    assert!(
        e.contains("`*` on an undrawn normal distribution isn't supported yet"),
        "{e}"
    );
    assert!(e.contains("draw a value first"), "{e}");
    assert!(error("report round(normal(0, 1)) > 1").contains("needs a value"));
}

#[test]
fn estimates_need_positive_ends() {
    let e = error("report estimate90(0, 5) > 1");
    assert!(
        e.contains("two positive numbers") && e.contains("normal_estimate90(lo, hi)"),
        "{e}"
    );
    let e = error("report estimate(-1, 5, 80%) > 1");
    assert!(
        e.contains("two positive numbers") && e.contains("normal_estimate(lo, hi, level)"),
        "{e}"
    );
    assert!(error("report estimate90(5, 1) > 1").contains("below"));
    assert!(error("report normal_estimate(1, 1, 50%) > 1").contains("below"));
    assert!(error("report normal(0, 0) > 1").contains("above 0"));
}

/// docs/design/estimates.md: the level is a central interval, shown where
/// the estimate is written, and 90% is `estimate90` exactly.
#[test]
fn estimates_put_their_ends_at_the_level() {
    let value = |src: &str| distribution(src)[0].0.as_f64().unwrap();
    for (lo, hi) in [("5", "10"), ("3%", "7%"), ("0.001", "1e6")] {
        for (a, b) in [("estimate", "estimate90"), ("normal_estimate", "normal_estimate90")] {
            for q in ["0.01", "0.3", "0.5", "0.95"] {
                let exact = format!("{a}({lo}, {hi}, 90%)");
                let named = format!("{b}({lo}, {hi})");
                assert_eq!(
                    value(&format!("report quantile({exact}, {q})")).to_bits(),
                    value(&format!("report quantile({named}, {q})")).to_bits(),
                    "{exact} at {q}"
                );
            }
        }
    }
    for (level, low, high) in [
        ("50%", 0.25, 0.75),
        ("80%", 0.1, 0.9),
        ("99%", 0.005, 0.995),
        ("99.99%", 0.00005, 0.99995),
    ] {
        for (f, lo, hi) in [("estimate", 5.0, 10.0), ("normal_estimate", -3.0, 2.0)] {
            let d = format!("{f}({lo}, {hi}, {level})");
            let at = |p: f64| value(&format!("report quantile({d}, {p})"));
            assert!((at(low) - lo).abs() < 1e-9 * hi, "{d}: {}", at(low));
            assert!((at(high) - hi).abs() < 1e-9 * hi, "{d}: {}", at(high));
        }
    }
    // A level from a distribution makes a mixture of estimates.
    close(chance("report estimate(5, 10, one_of([80%, 90%])) > 10"), 0.075);
    // A tiny level is a wide spread, not a lost one: sd = (hi − lo) / 2z,
    // with z ≈ level × √(π/2).
    for x in ["1e-20", "1e-310"] {
        close(
            value(&format!("report sd(normal_estimate(-{x}, {x}, {x}))")),
            (2.0 / std::f64::consts::PI).sqrt(),
        );
    }
    // A tiny level whose spread is large, but finite.
    let wide = value("report sd(normal_estimate(0, 2.0, 1e-308))");
    assert!(
        (wide / (2.0 / (1e-308 * (2.0 * std::f64::consts::PI).sqrt())) - 1.0).abs() < 1e-12,
        "{wide}"
    );
    // The smallest level, whose z is a subnormal far from its exact value.
    close(
        value("report sd(normal_estimate(-5e-324, 5e-324, 5e-324))"),
        (2.0 / std::f64::consts::PI).sqrt(),
    );
    // The smallest width: dividing by z before halving keeps it.
    let sd = value("report sd(normal_estimate(0, 5e-324, 1e-310))");
    let expected = 5e-324 / (2.0 * 1e-310 * (std::f64::consts::PI / 2.0).sqrt());
    assert!((sd / expected - 1.0).abs() < 1e-6, "{sd} against {expected}");
}

#[test]
fn estimate_levels_are_strictly_between_0_and_100_percent() {
    for level in ["0%", "100%", "0", "1"] {
        let e = error(&format!("report estimate(5, 10, {level}) > 6"));
        assert!(e.contains("strictly between 0% and 100%"), "{level}: {e}");
    }
    assert!(compile_error("report estimate(5, 10, 1.5) > 6").contains("between 0 and 1"));
    assert!(error("let l = -0.5\nreport normal_estimate(5, 10, l) > 6").contains("between 0 and 1"));
    assert!(error("report estimate(5, 10, one_of([50%, 100%])) > 6").contains("strictly between"));
    let e = compile_error("report estimate(5, 10) > 6");
    assert!(
        e.contains("takes 3 arguments") && e.contains("estimate90(lo, hi)"),
        "{e}"
    );
}

/// The transition release: the old spellings say what to write instead.
#[test]
fn to_and_normal_range_say_what_replaced_them() {
    let e = compile_error("let x ~ 5 to 10\nreport x");
    assert!(
        e.contains("`a to b` is now written `estimate90(a, b)`") && e.contains("`a..b`"),
        "{e}"
    );
    for src in ["report normal_range(-1, 1) > 0", "let f = normal_range\nreport 1"] {
        let e = compile_error(src);
        assert!(e.contains("`normal_range` is now `normal_estimate90`"), "{e}");
    }
    // A program's own function of that name is still its own.
    let own = distribution("fn normal_range(a, b) { a + b }\nreport normal_range(1, 2)");
    close(own[0].0.as_f64().unwrap(), 3.0);
    // Looping over a continuous distribution doesn't suggest its support.
    let e = error("for i in estimate90(1, 5) { print(i) }");
    assert!(e.contains("can't loop over") && !e.contains("support"), "{e}");
}

/// Dates and datetimes take the level too, before rounding.
#[test]
fn date_estimates_take_a_level() {
    let start = "'2027-01-01'";
    let end = "'2027-01-10'";
    let early = |d: &str| chance(&format!("let d ~ {d}\nreport d < {start}"));
    let at_90 = early(&format!("estimate90({start}, {end})"));
    assert_eq!(
        at_90.to_bits(),
        early(&format!("estimate({start}, {end}, 90%)")).to_bits()
    );
    assert_eq!(
        at_90.to_bits(),
        early(&format!("normal_estimate90({start}, {end})")).to_bits()
    );
    // Rounding to whole days moves the share near the ends.
    assert!((at_90 - 0.0338).abs() < 5e-5, "{at_90}");
    assert!(early(&format!("estimate({start}, {end}, 50%)")) > 0.2);
    let t = "let t ~ estimate('2027-01-01T09:00:00', '2027-01-01T10:00:00', 80%)\nreport t < '2027-01-01T09:00:00'";
    close(chance(t), 0.1);
}

/// Only datetime laws mix: a choice between one and a datetime stays a
/// choice, whose outcomes can be observed, and a choice between a `simulate`
/// result and a normal draws a number each time.
#[test]
fn choices_that_include_owned_draws_stay_choices() {
    let observed = outcome(
        "let a = '2027-01-01T09:00:00'
let b = '2027-01-01T10:00:00'
let d = one_of([uniform(a, add_nanoseconds(a, 1)), b])
observe b from d
report true",
    );
    close(observed.evidence.expect("observed").to_f64(), 0.5);
    for mode in ["", "@mode sample(runs: 200, seed: 1)\n"] {
        let src = format!(
            "{mode}let j = simulate {{
  let x ~ normal(0, 1)
  x
}}
let y ~ one_of([j, normal(2, 1)])
report typeof y == \"float\"
report y + 1 > 1"
        );
        let out = outcome(&src);
        close(out.reports[0].chance().unwrap(), 1.0);
    }
}

/// A mixture's outcomes months apart: each is queried in its own coordinates,
/// to the nanosecond, as `P` compares them, whether a `simulate` result
/// holds them or a `one_of` chooses between laws. Rounded to nanoseconds,
/// the outcomes are a, a + 1ns, b and b + 1ns, a quarter each.
#[test]
fn datetime_mixture_queries_keep_nanoseconds() {
    let setup = "let a = '2027-01-01T00:00:00'
let b = '2027-08-01T00:00:00.000000001'
let last = add_nanoseconds(b, 1)
";
    let held = "let d = simulate {
  if chance { 50% => true, else => false } {
    let t ~ uniform(a, add_nanoseconds(a, 1))
    t
  } else {
    let t ~ uniform(b, last)
    t
  }
}
";
    let chosen = "let d = one_of([uniform(a, add_nanoseconds(a, 1)), uniform(b, last)])\n";
    for model in [held, chosen] {
        let report = |q: &str| distribution(&format!("{setup}{model}report {q}"))[0].0.clone();
        let value = |q: &str| report(q).as_f64().unwrap();
        let shown = |q: &str| report(q).to_string();
        close(value("cdf(d, last)"), 1.0);
        close(value("cdf(d, b)"), 0.75);
        close(value("pmf(d, b)"), 0.25);
        close(value("cdf(d, add_nanoseconds(b, -1))"), 0.5);
        for at in ["last", "b", "add_nanoseconds(b, -1)", "a"] {
            close(value(&format!("cdf(d, {at})")), value(&format!("P(d <= {at})")));
            close(value(&format!("pmf(d, {at})")), value(&format!("P(d == {at})")));
        }
        assert_eq!(shown("quantile(d, 0%)"), "2027-01-01T00:00:00");
        assert_eq!(shown("quantile(d, 10%)"), "2027-01-01T00:00:00");
        assert_eq!(shown("quantile(d, 50%)"), "2027-01-01T00:00:00.000000001");
        assert_eq!(shown("quantile(d, 90%)"), "2027-08-01T00:00:00.000000002");
        assert_eq!(shown("quantile(d, 100%)"), "2027-08-01T00:00:00.000000002");
        assert_eq!(shown("median_low(d)"), "2027-01-01T00:00:00.000000001");
        assert_eq!(shown("median_high(d)"), "2027-08-01T00:00:00.000000001");
        assert_eq!(shown("median(d)"), "2027-04-17T00:00:00.000000001");
        // A quantile is an outcome whose cumulative probability reaches the
        // level: never one below it, however close the level is.
        assert_eq!(shown("quantile(d, 1e-16)"), "2027-01-01T00:00:00");
        assert_eq!(
            shown("quantile(d, 0.5000000000000001)"),
            "2027-08-01T00:00:00.000000001"
        );
        assert_eq!(shown("quantile(d, 0.75)"), "2027-08-01T00:00:00.000000001");
        assert_eq!(
            shown("quantile(d, 0.7500000000000001)"),
            "2027-08-01T00:00:00.000000002"
        );
        // The mean of the four outcomes, exactly, as listing them gives it.
        assert_eq!(shown("mean(d)"), "2027-04-17T00:00:00.000000001");
        assert_eq!(
            shown("mean(one_of([a, add_nanoseconds(a, 1), b, last]))"),
            shown("mean(d)")
        );
    }
}

/// A broad law's single nanoseconds keep their probability: a uniform's two
/// ends have half a bin each, at the bottom and the top alike, and the middle
/// of a normal estimate months wide has its density.
#[test]
fn broad_datetime_laws_weigh_single_nanoseconds() {
    let model = "let a = '2027-01-01T00:00:00'
let z = '2027-08-01T00:00:00'
let d = uniform(a, z)
";
    let width = 212.0 * 86_400e9;
    let value = |q: &str| distribution(&format!("{model}report {q}"))[0].0.as_f64().unwrap();
    let near = |x: f64, y: f64| assert!((x / y - 1.0).abs() < 1e-9, "{x} against {y}");
    near(value("pmf(d, a)"), 0.5 / width);
    near(value("pmf(d, z)"), 0.5 / width);
    near(value("pmf(d, add_nanoseconds(a, 1000))"), 1.0 / width);
    for end in ["a", "z"] {
        let out = outcome(&format!("{model}observe {end} from d\nreport true"));
        near(out.evidence.expect("observed").to_f64(), 0.5 / width);
    }
    let sd = width / (2.0 * 1.644853626951472);
    near(
        value("pmf(estimate90(a, z), '2027-04-17T00:00:00')"),
        1.0 / (sd * (2.0 * std::f64::consts::PI).sqrt()),
    );
}

/// Medians split as listed outcomes do: at exactly half the weight, to within
/// the weights' rounding, between the outcome there and the next.
#[test]
fn datetime_medians_split_at_half_the_weight() {
    let mut choices = vec!["j".to_string(); 9];
    choices.extend((0..9).map(|i| format!("add_nanoseconds(b, {})", 3 * i)));
    let src = format!(
        "let a = '2027-01-01T00:00:00'
let j = uniform(a, add_nanoseconds(a, 1))
let b = '2027-08-01T00:00:00'
let d = one_of([{}])
",
        choices.join(", ")
    );
    let shown = |q: &str| distribution(&format!("{src}report {q}"))[0].0.to_string();
    assert_eq!(shown("median_low(d)"), "2027-01-01T00:00:00.000000001");
    assert_eq!(shown("median_high(d)"), "2027-08-01T00:00:00");
    assert_eq!(shown("median(d)"), "2027-04-17T00:00:00");
}

/// A mean exactly half way between nanoseconds goes to the earlier one.
#[test]
fn datetime_means_round_exact_halves_earlier() {
    let src = "let t = '2027-01-01T00:00:00'
let d = one_of([uniform(t, add_nanoseconds(t, 23)), t, add_nanoseconds(t, 1), add_nanoseconds(t, 2), add_nanoseconds(t, 3)])
report mean(d)";
    assert_eq!(distribution(src)[0].0.to_string(), "2027-01-01T00:00:00.000000003");
}

#[test]
fn broad_uniform_uses_the_same_bins_for_queries_and_conditioning() {
    let setup = "let a = '2027-01-01T00:00:00'
let b = '2027-08-01T00:00:00.000000003'
let d = uniform(a,b)
let after = add_nanoseconds(b,1)
";
    let width = 212.0 * 86_400e9 + 3.0;
    for query in ["pmf(d,b)", "P(d == b)", "P(b == d)"] {
        let value = distribution(&format!("{setup}report {query}"))[0].0.as_f64().unwrap();
        assert!((value * width - 0.5).abs() < 1e-12, "{query}: {value}");
    }
    for observe in ["observe b from d", "let t ~ d\nobserve t == b\nobserve t == b"] {
        let out = outcome(&format!("{setup}{observe}\nreport true"));
        assert!((out.evidence.unwrap().to_f64() * width - 0.5).abs() < 1e-12);
    }
    close(chance(&format!("{setup}let t ~ d\nobserve t >= b\nreport t == b")), 1.0);
    close(
        chance(&format!("{setup}report quantile(d,100%) == b and pmf(d,after) == 0")),
        1.0,
    );
    assert!(error(&format!("{setup}observe after from d\nreport true")).contains("impossible"));
    let contradictory = format!("{setup}let t ~ d\nlet e = t == b\nobserve not e\nobserve e\nreport true");
    assert!(error(&contradictory).contains("impossible"));
    let tail = format!("{setup}let f = simulate {{ let t ~ d; observe t >= add_nanoseconds(b,-1); t }}\n");
    close(
        chance(&format!(
            "{tail}report mean(f) == add_nanoseconds(b,-1) and quantile(f,100%) == b"
        )),
        1.0,
    );
    // Restricting the latent must also update values drawn from it.
    let text = distribution(&format!("{setup}let t ~ d\nobserve t == b\nreport t"));
    assert_eq!(text[0].0.to_string(), "2027-08-01T00:00:00.000000003");
}

#[test]
fn datetime_median_keeps_the_first_positive_atom_after_half() {
    let model = "let a = '2027-01-01T00:00:00'
let b = '2027-02-01T00:00:00'
let c = '2027-08-01T00:00:00'
let d = simulate {
  if 50% { let t ~ uniform(a,add_nanoseconds(a,1)); t }
  else { if 0.0000000000000004440892098500626 { b } else { c } }
}
report median_high(d) == b and median_low(d) == add_nanoseconds(a,1)";
    close(chance(model), 1.0);
}

#[test]
fn datetime_branch_medians_match_the_listed_outcomes() {
    let dates = "let jan = '2027-01-01T00:00:00'
let feb = '2027-02-01T00:00:00'
let mar = '2027-03-01T00:00:00'
let apr = '2027-04-01T00:00:00'";
    for n in [9, 21, 41, 45] {
        // 1/n + (1 - 1/n) * (n - 2)/(2n - 2) = 1/2 exactly.
        let branch = |february, march| {
            format!(
                "simulate {{
  if 1/{n} {{ jan }} else {{
    if {}/{} {{ {february} }} else {{ if 50% {{ {march} }} else {{ apr }} }}
  }}
}}",
                n - 2,
                2 * (n - 1)
            )
        };
        let points = branch("feb", "if 50% { mar } else { add_nanoseconds(mar,1) }");
        for february in ["feb", "let t ~ uniform(jan,feb); t"] {
            let law = branch(february, "let t ~ uniform(mar,add_nanoseconds(mar,1)); t");
            let src = format!(
                "{dates}
let d = {law}
let points = {points}
let low = median_low(d)
let high = median_high(d)
let mid = median(d)
report low == feb and high == mar and mid == '2027-02-15T00:00:00' \
       and low == median_low(points) and high == median_high(points) and mid == median(points)"
            );
            close(chance(&src), 1.0);
        }
    }
    // A tiny branch can straddle the split with one outcome on either side.
    let tiny = format!(
        "{dates}
let next = jan.add_nanoseconds(1)
let d = simulate {{
  if 0.0000000000000004440892098500626 {{ let t ~ uniform(jan,next); t }}
  else {{ if 50% {{ jan }} else {{ feb }} }}
}}
report median_low(d) == jan and median_high(d) == next"
    );
    close(chance(&tiny), 1.0);
}

#[test]
fn symmetric_datetime_estimates_have_their_common_median() {
    let src = "let c = '2027-07-22T00:00:00'
let f = simulate { let i ~ one_of(0..399); let t ~ estimate90(c.add_days(i-202),c.add_days(i-197)); t }
report median_low(f) == c and median(f) == c and median_high(f) == c and quantile(f,50%) == c";
    close(chance(src), 1.0);
    let half_tick = "let c = '2027-07-22T00:00:00'
let next = c.add_nanoseconds(1)
let d = one_of([estimate90(c.add_nanoseconds(-1),next),estimate90(c,next.add_nanoseconds(1))])
report median_low(d) == c and median_high(d) == next and median(d) == c and quantile(d,50%) == c";
    close(chance(half_tick), 1.0);
    let disjoint = "let a = '2027-01-01T00:00:00'
let b = '2027-08-01T00:00:00'
let d = one_of([estimate90(a,a.add_nanoseconds(1)),estimate90(b,b.add_nanoseconds(1))])
let lo = median_low(d)
let hi = median_high(d)
report lo < a.add_days(1) and hi > b.add_days(-1) and pmf(d,lo) > 0 and pmf(d,hi) > 0";
    close(chance(disjoint), 1.0);
}

#[test]
fn elapsed_time_quantiles_retain_the_conditioned_clock_ticks() {
    let setup = "let a = '2027-01-01T00:00:00'
let b = '2027-08-01T00:00:00'
let before = b.add_nanoseconds(-1)";
    let model = "let t ~ uniform(a,b)
observe t >= before";
    let d = format!("{setup}\nlet d = simulate {{ {model}; t-a }}");
    close(
        chance(&format!(
            "{d}
report quantile(d,0%) == before-a and quantile(d,5%) == before-a and median(d) == before-a \
       and median_low(d) == before-a and median_high(d) == before-a \
       and quantile(d,95%) == b-a and quantile(d,100%) == b-a"
        )),
        1.0,
    );
    let shown = output(&format!("{setup}\n{model}\nreport t-a"));
    assert!(
        shown.contains("5% 18,316,799,999,999,999ns") && shown.contains("95% 18,316,800,000,000,000ns"),
        "{shown}"
    );
    let split = "let a = '2027-01-01T00:00:00'
let d = simulate { let t ~ uniform(a,a.add_nanoseconds(1)); t-a }
report median(d) == nanoseconds(0.5) and mean(d) == nanoseconds(0.5) and quantile(d,50%) == '0ns'";
    close(chance(split), 1.0);
}

#[test]
fn repeated_datetime_choices_reach_the_exact_quantile() {
    let mut choices = vec!["u".to_string(); 10];
    choices.extend((0..10).map(|i| format!("add_nanoseconds(b,{i})")));
    let model = format!(
        "let a = '2027-01-01T00:00:00'
let b = '2027-08-01T00:00:00'
let u = uniform(a,add_nanoseconds(a,1))
let d = one_of([{}])
report quantile(d,50%) == add_nanoseconds(a,1) and quantile(d,0.5000000000000001) == b",
        choices.join(",")
    );
    close(chance(&model), 1.0);
}

#[test]
fn multi_day_mean_rounds_three_quarters_of_a_nanosecond_up() {
    close(
        chance(
            "let a = '2027-01-01T00:00:00'
let d = one_of([uniform(a, add_nanoseconds(a,1382400000000003)), add_nanoseconds(a,2)])
report mean(d) == add_nanoseconds(a,345600000000002)",
        ),
        1.0,
    );
}

#[test]
fn rounded_normal_bin_probabilities_are_symmetric_in_the_tails() {
    let model = "let a = '2027-01-01T00:00:00'
let d = estimate90(a,add_nanoseconds(a,329))
";
    let expected = 7.38710871664977e-25;
    for offset in [-836, 1165] {
        let t = format!("add_nanoseconds(a,{offset})");
        for query in [format!("pmf(d,{t})"), format!("P(d == {t})")] {
            let p = distribution(&format!("{model}report {query}"))[0].0.as_f64().unwrap();
            assert!((p / expected - 1.0).abs() < 1e-10, "{query}: {p}");
        }
        let out = outcome(&format!("{model}let t ~ d\nobserve t == {t}\nreport t == {t}"));
        assert!((out.evidence.unwrap().to_f64() / expected - 1.0).abs() < 1e-10);
        close(out.reports[0].chance().unwrap(), 1.0);
    }
    let tail = format!("{model}let f = simulate {{ let t ~ d; observe t >= add_nanoseconds(a,1165); t }}\n");
    // Conditional quantile and mean from summing the positive-tail bins.
    close(
        chance(&format!(
            "{tail}report quantile(f,0%) == add_nanoseconds(a,1165) and median(f) == add_nanoseconds(a,1171) and mean(f) == add_nanoseconds(a,1174)"
        )),
        1.0,
    );
}

/// A choice between datetime laws is a distribution of datetimes: a draw
/// gives one, and the choice has the declared type that says so.
#[test]
fn a_choice_of_datetime_laws_is_a_distribution_of_datetimes() {
    let choice = "one_of([uniform(a, add_nanoseconds(a, 1)), uniform(a, add_nanoseconds(a, 5))])";
    let src = format!(
        "let a = '2027-01-01T00:00:00'
let d: dist[datetime] = {choice}
let x ~ d
report typeof d == \"dist[datetime]\" and typeof x == \"datetime\""
    );
    close(chance(&src), 1.0);
    let e = error(&format!(
        "let a = '2027-01-01T00:00:00'\nlet d: dist[int] = {choice}\nreport 1"
    ));
    assert!(e.contains("but it's a dist[datetime]"), "{e}");
}

/// Equality and observation weigh each outcome: a datetime law by its
/// rounded probability, and another outcome, like "cancelled", by equality.
#[test]
fn datetime_laws_beside_other_outcomes_weigh_what_they_can_be() {
    let model = "let a = '2027-01-01T00:00:00'
let d = one_of([uniform(a, add_nanoseconds(a, 1)), \"cancelled\"])
";
    let value = |q: &str| distribution(&format!("{model}report {q}"))[0].0.as_f64().unwrap();
    close(value("pmf(d, a)"), 0.25);
    close(value("pmf(d, a)"), value("P(d == a)"));
    close(value("pmf(d, \"cancelled\")"), 0.5);
    // A continuous branch has a density there, which can't mix with them.
    let e = error(
        "let a = '2027-01-01T00:00:00'
observe 0 from one_of([uniform(a, add_nanoseconds(a, 1)), normal(0, 1), 0])
report true",
    );
    assert!(e.contains("can't mix a density"), "{e}");
    for (observed, evidence) in [("a", 0.25), ("\"cancelled\"", 0.5), ("add_nanoseconds(a, 2)", 0.0)] {
        let src = format!("{model}observe {observed} from d\nreport true");
        if evidence > 0.0 {
            close(outcome(&src).evidence.expect("observed").to_f64(), evidence);
        } else {
            assert!(error(&src).contains("impossible"), "{observed}");
        }
    }
}

/// Datetime laws round to whole nanoseconds, so observing a datetime they
/// can take weighs its probability, as drawing it and observing equality
/// does, in both modes.
#[test]
fn observing_a_datetime_from_a_law_weighs_its_probability() {
    let setup = "let a = '2027-01-01T09:00:00'
let b = add_nanoseconds(a, 1)
";
    for law in [
        "estimate(a, b, one_of([50%, 90%]))",
        "estimate90(a, b)",
        "uniform(one_of([a, b]), b)",
    ] {
        let pmf = distribution(&format!("{setup}report pmf({law}, b)"))[0]
            .0
            .as_f64()
            .unwrap();
        let drawn = chance(&format!("{setup}let x ~ {law}\nreport x == b"));
        close(pmf, drawn);
        for mode in ["", "@mode sample(runs: 500, seed: 3)\n"] {
            let out = outcome(&format!("{mode}{setup}observe b from {law}\nreport true"));
            let evidence = out.evidence.expect("observed").to_f64();
            assert!((evidence - pmf).abs() < 1e-9, "{mode}{law}: {evidence} against {pmf}");
        }
    }
    // A zero-width `uniform` gives its datetime, which joins the laws.
    let zero = distribution(&format!("{setup}report pmf(uniform(one_of([a, b]), b), b)"));
    close(zero[0].0.as_f64().unwrap(), 0.75);
    // A choice's laws weigh their outcomes: a with half of half.
    let choice = "let a = '2027-01-01T09:00:00'
let d = one_of([uniform(a, add_nanoseconds(a, 1)), '2027-01-01T10:00:00'])
observe a from d
report true";
    close(outcome(choice).evidence.expect("observed").to_f64(), 0.25);
}

/// A random level gives one distribution of datetimes, a mixture of the
/// estimates at each level, whose queries work as for one level.
#[test]
fn datetime_estimates_at_a_random_level_are_one_distribution() {
    let model = "let start = '2027-01-01T09:00:00'
let d = estimate(start, '2027-01-01T10:00:00', one_of([50%, 90%]))
";
    let report = |query: &str| distribution(&format!("{model}report {query}"));
    assert_eq!(report("typeof d")[0].0.to_string(), "dist[datetime]");
    // Below the start: 25% at 50%, 5% at 90%.
    close(report("cdf(d, start)")[0].0.as_f64().unwrap(), 0.15);
    close(report("P(d < start)")[0].0.as_f64().unwrap(), 0.15);
    assert_eq!(report("median(d)")[0].0.to_string(), "2027-01-01T09:30:00");
    close(chance(&format!("{model}let x ~ d\nreport x < start")), 0.15);
    // Unresolved weight in the level stops exact queries, as for `P`.
    let partial = "@epsilon 0.1
let level = simulate {
  var n = 0
  while chance { 50% => true, else => false } { n += 1 }
  if n == 0 { 50% } else { 90% }
}
let d = estimate('2027-01-01T09:00:00', '2027-01-01T10:00:00', level)
report cdf(d, '2027-01-01T09:00:00')";
    assert!(error(partial).contains("unresolved mass"), "{}", error(partial));
    // A random endpoint mixes the same way.
    let u = "let u = uniform(one_of(['2027-01-01T09:00:00', '2027-01-01T09:30:00']), '2027-01-01T10:00:00')\n";
    assert_eq!(
        distribution(&format!("{u}report median(u)"))[0].0.to_string(),
        "2027-01-01T09:40:00"
    );
}

const CRAPS: &str = r#"
let come_out ~ 2d6
var win = false
if come_out in [7, 11] {
  win = true
} else if come_out not in [2, 3, 12] {
  loop {
    let r ~ 2d6
    if r == come_out { win = true; break }
    if r == 7 { break }
  }
}
report win
"#;

#[test]
fn sampling_estimates_the_same_model() {
    let src = format!("@mode sample(runs: 50_000, seed: 1){CRAPS}");
    within(estimate(&src), 244.0 / 495.0, 5.0);
    let text = output(&src);
    assert!(text.starts_with("sample · 50,000 runs · seed 1"), "{text}");
    assert!(text.contains("% ± 0.2%"), "{text}");
}

#[test]
fn a_seed_repeats_its_run() {
    let with = |seed: u64| output(&format!("@mode sample(runs: 2_000, seed: {seed}){CRAPS}"));
    assert_eq!(with(5), with(5));
    assert_ne!(with(5), with(6));
    // The engine's settings don't change which paths are sampled.
    let src = format!("@mode sample(runs: 2_000, seed: 5){CRAPS}");
    let plain = exec(&src, &Options::default()).unwrap().output;
    let other = exec(
        &src,
        &Options {
            merge: false,
            memoize: false,
            ..Options::default()
        },
    )
    .unwrap()
    .output;
    assert_eq!(plain, other);
}

#[test]
fn runs_are_counted_separately() {
    // Runs that end in the same state must not merge: weights 0.9 or 0.1,
    // equally likely, give an effective sample size of n · 0.25 / 0.41.
    let src = "@mode sample(runs: 100_000, seed: 2)\nlet x ~ d6\nobserve true from bernoulli(prob(if x > 3 { 90% } else { 10% }))\nreport x > 3";
    let out = outcome(src);
    let ess = out.sample.as_ref().unwrap().effective;
    assert!(
        (ess / 100_000.0 - 0.25 / 0.41).abs() < 0.01,
        "effective sample size {ess}"
    );
    within(estimate(src), 0.9, 5.0);
}

#[test]
fn simulate_is_enumerated_when_sampling() {
    let src = "@mode sample(runs: 1_000, seed: 3)\nlet p = P(simulate { let x ~ d6\nobserve x > 3\nx == 6 })\nreport p";
    let d = distribution(src);
    assert_eq!(d.len(), 1);
    close(d[0].0.as_f64().unwrap(), 1.0 / 3.0);
    // A continuous draw inside it is an analytic outcome there too.
    let d =
        distribution("@mode sample(runs: 10, seed: 1)\nlet p = P(simulate { let x ~ normal(0, 1)\nx > 0 })\nreport p");
    assert_eq!(d.len(), 1);
    close(d[0].0.as_f64().unwrap(), 0.5);
}

#[test]
fn a_sampled_call_may_return_to_itself() {
    // Enumerating solves it by iteration, and sampling follows each run.
    let f = "fn tries() { if (chance { 50% => true, else => false }) { 1 } else { 1 + tries() } }\nreport tries()";
    assert!((mean(f) - 2.0).abs() < 1e-9);
    within(
        sampled_mean(&format!("@mode sample(runs: 20_000, seed: 4)\n{f}")),
        2.0,
        5.0,
    );
}

#[test]
fn densities_are_evidence_when_sampling() {
    // Normal prior, normal likelihood: the posterior mean of mu is 0.75.
    let src = "@mode sample(runs: 50_000, seed: 5)\nlet mu ~ normal(0, 1)\nobserve 1.5 from normal(mu, 1)\nreport mu";
    within(sampled_mean(src), 0.75, 5.0);
}

#[test]
fn a_choice_with_a_continuous_option_is_a_mixture() {
    let src = "@mode sample(runs: 20_000, seed: 6)\nlet x ~ if (chance { 50% => true, else => false }) { uniform(0, 1) } else { 5 }\nreport x == 5";
    within(estimate(src), 0.5, 5.0);
    let src = "@mode sample(runs: 20_000, seed: 6)\nlet x ~ one_of([uniform(0, 1), 5])\nreport x";
    within(sampled_mean(src), 2.75, 5.0);
}

#[test]
fn counts_are_drawn_directly() {
    // Sampling draws `binomial` and `poisson` without listing their outcomes,
    // and weighs evidence with their formulas.
    let src = "@mode sample(runs: 20_000, seed: 7)\nlet k ~ poisson(100.5)\nreport k";
    within(sampled_mean(src), 100.5, 5.0);
    let src = "@mode sample(runs: 20_000, seed: 7)\nlet p ~ one_of([10%, 50%])\nobserve 3 from binomial(10, prob(p))\nreport p == 10%";
    // P(3 | 10%) = 0.0574, P(3 | 50%) = 0.1172.
    within(estimate(src), 0.057395628 / (0.057395628 + 0.1171875), 5.0);
}

#[test]
fn a_report_that_is_rarely_reached_says_so() {
    let text = output(
        "@mode sample(runs: 10_000, seed: 8)\nif (chance { 10% => true, else => false }) { report true as \"rare\" }",
    );
    assert!(text.contains("(reached in ") && text.contains("% of runs)"), "{text}");
}

#[test]
fn evidence_no_run_survives_is_an_error() {
    let e = error("@mode sample(runs: 100, seed: 1)\nobserve false\nreport true");
    assert!(e.contains("every run was ruled out"), "{e}");
}

/// Run a sampled program on `threads` threads: its output (or error) and
/// what it printed.
fn on_threads(src: &str, threads: usize, max_work: u64) -> (Result<String, String>, Vec<String>) {
    let (program, _) = probl_sema::compile(src);
    let program = program.expect("the program compiles");
    let options = Options {
        limits: Limits {
            max_threads: threads,
            max_work,
            ..Limits::default()
        },
        ..Options::default()
    };
    let mut lines = Vec::new();
    let result = probl_engine::run(&program, &options, &mut |line: &str| lines.push(line.to_string()));
    (result.map(|o| o.output).map_err(|e| e.message), lines)
}

#[test]
fn the_output_does_not_depend_on_threads() {
    // 7,500 runs: 8 batches, the last one partial.
    let src = r#"
@mode sample(runs: 7_500, seed: 9)
let x ~ d6
let y ~ normal(x, 1)
observe y > 2
if x == 6 and y > 7.5 { print("high", x, round(y)) }
report x
report y > 4 as "y above 4"
report y by x mod 2
"#;
    let (one, printed) = on_threads(src, 1, u64::MAX);
    let one = one.unwrap();
    assert!(printed.len() > 20, "{printed:?}");
    assert!(one.contains("effective sample size"), "{one}");
    for threads in [2, 3, 8] {
        let (other, other_printed) = on_threads(src, threads, u64::MAX);
        assert_eq!(other.unwrap(), one, "{threads} threads");
        assert_eq!(other_printed, printed, "{threads} threads");
    }
}

#[test]
fn the_first_error_in_run_order_is_reported() {
    // About one run in a thousand fails, with its own index in the message:
    // most batches fail, and the first one's error must be reported, after
    // what the batches up to it printed.
    let src = r#"
@mode sample(runs: 20_000, seed: 3)
@on_error total
let k ~ d100
let m ~ d100
if m == 1 { print("run with", k) }
let xs = [0, 1, 2]
if m == 1 and k > 90 { report xs[k] }
report k
"#;
    let (one, printed) = on_threads(src, 1, u64::MAX);
    let e = one.unwrap_err();
    assert!(e.contains("is out of range"), "{e}");
    assert!(!printed.is_empty());
    for threads in [2, 8] {
        let (other, other_printed) = on_threads(src, threads, u64::MAX);
        assert_eq!(other.unwrap_err(), e, "{threads} threads");
        assert_eq!(other_printed, printed, "{threads} threads");
    }
}

#[test]
fn threads_share_the_work_budget() {
    let src = format!("@mode sample(runs: 20_000, seed: 1){CRAPS}");
    let steps = outcome(&src).stats.world_steps;
    // Half the work the runs need: each of 8 threads would have enough on
    // its own, but together they don't.
    for threads in [1, 8] {
        let (result, _) = on_threads(&src, threads, steps / 2);
        let e = result.unwrap_err();
        assert!(e.contains("used up its work budget"), "{threads} threads: {e}");
    }
    let (plenty, _) = on_threads(&src, 8, steps * 4);
    assert!(plenty.is_ok());
}

#[test]
fn the_evidence_is_estimated() {
    // Probabilities: two dice, P(x > 4 and y = 6) = 1/18.
    let src = "@mode sample(runs: 50_000, seed: 5)\nlet x ~ d6\nobserve x > 4\nlet y ~ d6\nobserve y == 6\nreport x";
    let out = outcome(src);
    let info = out.sample.as_ref().unwrap();
    let z = out.evidence.unwrap().to_f64();
    within((z, z * info.evidence_se), 1.0 / 18.0, 5.0);
    assert!(!info.densities);
    assert!(
        out.output.starts_with("sample · 50,000 runs · seed 5 · evidence 5."),
        "{}",
        out.output
    );
    assert!(out.output.contains("% ± 0.1"), "{}", out.output);
    // Densities: a normal prior and a normal observation; the observation's
    // marginal is normal(0, √2), so the log evidence is -1.5²/4 - ln(4π)/2.
    let src = "@mode sample(runs: 50_000, seed: 5)\nlet mu ~ normal(0, 1)\nobserve 1.5 from normal(mu, 1)\nreport mu";
    let out = outcome(src);
    let info = out.sample.as_ref().unwrap();
    assert!(info.densities);
    let ln_z = out.evidence.unwrap().log10() * std::f64::consts::LN_10;
    within(
        (ln_z, info.evidence_se),
        -1.5f64.powi(2) / 4.0 - (4.0 * std::f64::consts::PI).ln() / 2.0,
        5.0,
    );
    assert!(out.output.contains("· log evidence -1.8"), "{}", out.output);
    // Tiny evidence is written in scientific notation, with a relative error.
    let src =
        "@mode sample(runs: 20_000, seed: 5)\nlet x ~ d6\nrepeat 20 { observe true from bernoulli(10%) }\nreport x";
    let out = output(src);
    assert!(out.contains("evidence 1.00e-20 (± 0.00%)"), "{out}");
    // No evidence without observations.
    let out = outcome("@mode sample(runs: 1_000, seed: 5)\nlet x ~ d6\nreport x");
    assert!(
        out.evidence.is_none() && !out.output.contains("evidence"),
        "{}",
        out.output
    );
}

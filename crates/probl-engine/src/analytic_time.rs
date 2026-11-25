//! Time dimensions on analytic outcomes. Datetimes use an exact epoch and a
//! rounded relative offset, so calendar magnitude never consumes clock precision.
use crate::{
    analytic::{self, Analytic},
    continuous::{Mixture, Part},
    dates::DateTime,
    dist::Budget,
    duration,
    error::{Fault, OpError, OpResult},
    ops,
    value::Value,
};
use probl_syntax::ast::BinOp;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Duration(bool),
    DateTime(i128),
    Date(i32),
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Duration(false) => "duration",
            Self::Duration(true) => "squared_duration",
            Self::DateTime(_) => "datetime",
            Self::Date(_) => "date",
        }
    }
    /// Where the coordinates of a value of this kind start.
    fn origin(self) -> i128 {
        match self {
            Self::DateTime(t) => t,
            Self::Date(t) => t as i128,
            Self::Duration(_) => 0,
        }
    }
    pub fn value(self, n: f64) -> OpResult<Value> {
        match self {
            Self::Duration(squared) => duration::from_number(Value::Float(n), squared),
            Self::Date(origin) => probl_number::Integer::from_f64(duration::round_nanos(n))
                .and_then(|n| n.to_i64())
                .and_then(|n| crate::dates::add_days(origin, n))
                .map(Value::Date)
                .ok_or_else(|| OpError::fault(Fault::NumericOverflow, "date out of range (years 1..9999)")),
            Self::DateTime(origin) => probl_number::Integer::from_f64(duration::round_nanos(n))
                .and_then(|n| n.to_i128())
                .and_then(|n| origin.checked_add(n))
                .and_then(DateTime::from_total_nanos)
                .map(Value::DateTime)
                .ok_or_else(|| OpError::fault(Fault::NumericOverflow, "datetime out of range (years 1..9999)")),
        }
    }
}
pub fn kind(v: &Value) -> Option<Kind> {
    match v {
        Value::DateTime(t) => Some(Kind::DateTime(t.total_nanos())),
        Value::Date(d) => Some(Kind::Date(*d)),
        Value::Duration(d) => Some(Kind::Duration(d.squared)),
        Value::Analytic(a) => a.time,
        _ => None,
    }
}
pub fn has_time(v: &Value) -> bool {
    kind(v).is_some()
}

/// Strip only the time dimension. Datetime coordinates are relative to `origin`.
fn coordinate(v: &Value, origin: i128, budget: &mut Budget) -> OpResult<Value> {
    match v {
        Value::Analytic(a) => {
            let shift = match a.time {
                Some(Kind::DateTime(t)) => t - origin,
                Some(Kind::Date(t)) => t as i128 - origin,
                _ => 0,
            };
            let n = Value::Analytic(Arc::new(Analytic {
                time: None,
                ..(**a).clone()
            }));
            if shift == 0 {
                Ok(n)
            } else {
                ops::binary(BinOp::Add, &n, &Value::Int(shift.into()), budget)
            }
        }
        Value::DateTime(t) => Ok(Value::Int((t.total_nanos() - origin).into())),
        Value::Date(t) => Ok(Value::Int((*t as i128 - origin).into())),
        Value::Duration(d) => Ok(duration::number(d)),
        _ => Ok(v.clone()),
    }
}
pub(crate) fn wrap(v: Value, kind: Kind) -> OpResult<Value> {
    match v {
        Value::Analytic(a) => Analytic {
            time: Some(kind),
            int: false,
            ..(*a).clone()
        }
        .value(),
        Value::Int(_) | Value::Float(_) | Value::Prob(_) => match kind {
            Kind::Duration(squared) => duration::from_number(v, squared),
            _ => kind.value(v.as_f64().ok_or_else(|| OpError::new("datetime delay out of range"))?),
        },
        _ => Err(OpError::new("time arithmetic requires a real number")),
    }
}
fn bad() -> OpError {
    OpError::new("incompatible time dimensions for this operation")
}
fn compare(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
    )
}

pub(crate) fn binary(op: BinOp, a: &Value, b: &Value, budget: &mut Budget) -> OpResult<Value> {
    use BinOp::*;
    use Kind::*;
    let (ka, kb) = (kind(a), kind(b));
    if matches!(ka, Some(Date(_))) || matches!(kb, Some(Date(_))) {
        return date_binary(op, a, b, budget);
    }
    if compare(op) && ((ka == Some(Duration(false)) && kb.is_none()) || (kb == Some(Duration(false)) && ka.is_none())) {
        return Err(crate::duration::compare_hint(OpError::new(format!(
            "can't compare {} with {}",
            ops::article(&a.kind()),
            ops::article(&b.kind())
        ))));
    }
    // A fixed whole-nanosecond shift changes only the exact epoch.
    if let (Value::Analytic(t), Value::Duration(d)) = (a, b)
        && let Some(DateTime(origin)) = t.time
        && !d.squared
        && matches!(op, Add | Sub)
        && let Some(n) = d.amount.as_integer().and_then(|n| n.to_i128())
    {
        let origin = if op == Sub {
            origin.checked_sub(n)
        } else {
            origin.checked_add(n)
        }
        .ok_or_else(|| OpError::fault(Fault::NumericOverflow, "datetime delay out of range"))?;
        return datetime(
            coordinate(
                a,
                match t.time.unwrap() {
                    DateTime(o) => o,
                    _ => unreachable!(),
                },
                budget,
            )?,
            origin,
            budget,
        );
    }
    if op == Add && matches!(ka, Some(Duration(false))) && matches!(kb, Some(DateTime(_))) {
        return binary(op, b, a, budget);
    }
    let origin = match (ka, kb) {
        (Some(DateTime(t)), _) | (_, Some(DateTime(t))) => t,
        _ => 0,
    };
    let result =
        match (ka, kb) {
            (Some(DateTime(_)), Some(Duration(false))) if matches!(op, Add | Sub) => Some(DateTime(origin)),
            (Some(DateTime(_)), Some(DateTime(_))) if op == Sub => Some(Duration(false)),
            (Some(DateTime(_)), Some(DateTime(_))) if compare(op) => None,
            (Some(Duration(x)), Some(Duration(y))) if x == y && (matches!(op, Add | Sub) || compare(op)) => {
                if compare(op) { None } else { Some(Duration(x)) }
            }
            (Some(Duration(false)), Some(Duration(false))) if op == Mul => Some(Duration(true)),
            (Some(Duration(x)), Some(Duration(y))) if x == y && op == Div => None,
            (Some(Duration(true)), Some(Duration(false))) if op == Div => Some(Duration(false)),
            (Some(Duration(x)), None) if matches!(op, Mul | Div) => Some(Duration(x)),
            (None, Some(Duration(x))) if op == Mul => Some(Duration(x)),
            (Some(Duration(x)), None) if op == Pow => {
                return match b.as_f64() {
                    Some(0.0) => Ok(Value::Int(1.into())),
                    Some(1.0) => Ok(a.clone()),
                    Some(2.0) if !x => binary(Mul, a, a, budget),
                    _ => Err(bad()),
                };
            }
            (Some(Duration(x)), Some(Duration(y))) if x == y && matches!(op, IntDiv | Mod) => {
                return Err(analytic::unsupported(&format!(
                    "`{}` on analytic durations",
                    op.symbol()
                )));
            }
            _ => return Err(bad()),
        };
    let (x, y) = (coordinate(a, origin, budget)?, coordinate(b, origin, budget)?);
    let v = ops::binary(op, &x, &y, budget).map_err(|e| {
        if e.kind == crate::error::ErrorKind::Unsupported && matches!(op, Add | Sub)
            && [a,b].iter().any(|v| matches!(v,Value::Analytic(x) if x.quantized())) {
            e.help("sum the numeric delays before applying the time unit and rounding, when one final rounding is intended; otherwise use `@mode sample(runs: 10_000)`")
        } else { e }
    })?;
    match result {
        Some(DateTime(t)) => datetime(v, t, budget),
        Some(k) => wrap(v, k),
        None => Ok(v),
    }
}
fn datetime(v: Value, origin: i128, budget: &mut Budget) -> OpResult<Value> {
    let v = match v {
        Value::Analytic(a) => analytic::nanoseconds(&a, budget)?,
        v => v,
    };
    if let Value::Analytic(a) = &v {
        // Match other analytic domain checks: do not silently clamp or discard
        // probability outside the calendar. Extremely remote normal tails may
        // underflow to zero in the underlying CDF.
        let low = crate::dates::MIN as i128 * crate::dates::NANOS_PER_DAY;
        let high = (crate::dates::MAX as i128 + 1) * crate::dates::NANOS_PER_DAY;
        let outside = a.cdf(low.saturating_sub(origin).saturating_sub(1) as f64)
            + (1.0 - a.cdf(high.saturating_sub(origin).saturating_sub(1) as f64));
        if !outside.is_finite() || outside > 0.0 {
            return Err(OpError::new(
                "datetime arithmetic has outcomes outside the supported calendar (years 1..9999)",
            )
            .help("use bounded delays or move the starting datetime away from the calendar boundary"));
        }
    }
    wrap(v, Kind::DateTime(origin))
}
pub(crate) fn negate(x: &Analytic, kind: Kind) -> OpResult<Value> {
    if matches!(kind, Kind::DateTime(_) | Kind::Date(_)) {
        return Err(bad());
    }
    wrap(
        analytic::negate(&Analytic {
            time: None,
            ..x.clone()
        })?,
        kind,
    )
}

/// Homogeneous temporal marginal with an exact shared epoch.
pub fn mixture(outcomes: &[(Value, f64)]) -> Option<(Kind, Mixture)> {
    let k = kind(&outcomes.first()?.0)?;
    let origin = match k {
        Kind::DateTime(t) => t,
        Kind::Date(t) => t as i128,
        _ => 0,
    };
    let mut budget = Budget::unlimited();
    let parts = outcomes
        .iter()
        .map(|(v, p)| {
            if kind(v)?.name() != k.name() {
                return None;
            }
            let v = coordinate(v, origin, &mut budget).ok()?;
            let part = match v {
                Value::Analytic(a) => Part::Analytic((*a).clone()),
                v => Part::Point(v.as_f64()?),
            };
            Some((part, *p))
        })
        .collect::<Option<_>>()?;
    Some((k, Mixture { parts }))
}
pub fn quantile(outcomes: &[(Value, f64)], q: f64) -> Option<Value> {
    if let Some(parts) = Parts::new(outcomes).filter(Parts::on_lattice) {
        return parts.quantile(q).and_then(|t| parts.value(t)).ok();
    }
    let (k, m) = mixture(outcomes)?;
    k.value(m.quantile(q)).ok()
}
pub fn median(outcomes: &[(Value, f64)]) -> Option<Value> {
    if let Some(parts) = Parts::new(outcomes).filter(Parts::on_lattice) {
        let (lo, hi) = parts.median_bounds().ok()?;
        return parts.value((lo + hi).div_euclid(2)).ok();
    }
    let (k, m) = mixture(outcomes)?;
    let (lo, hi) = m.median_bounds();
    k.value(crate::stats::midpoint(lo, hi)).ok()
}

/// A temporal law's parts, each in coordinates from its own origin: on one
/// origin for all, a part months from it would sit at a float offset too
/// coarse to tell adjacent nanoseconds apart. Datetimes are rounded to whole
/// nanoseconds and dates are whole days, so their laws live on a lattice of
/// whole units, where `first` finds quantiles exactly.
struct Parts {
    kind: Kind,
    parts: Vec<(i128, Mixture, f64)>,
}

impl Parts {
    fn new(outcomes: &[(Value, f64)]) -> Option<Parts> {
        let kind = kind(&outcomes.first()?.0)?;
        let mut budget = Budget::unlimited();
        let parts = outcomes
            .iter()
            .map(|(v, w)| {
                let k = self::kind(v)?;
                if k.name() != kind.name() {
                    return None;
                }
                let part = match coordinate(v, k.origin(), &mut budget).ok()? {
                    Value::Analytic(a) => Part::Analytic((*a).clone()),
                    v => Part::Point(v.as_f64()?),
                };
                Some((
                    k.origin(),
                    Mixture {
                        parts: vec![(part, 1.0)],
                    },
                    *w,
                ))
            })
            .collect::<Option<_>>()?;
        Some(Parts { kind, parts })
    }

    /// Datetimes or dates from more than one origin, whose quantiles the
    /// lattice keeps exact. Parts that share one, like the levels of one
    /// estimate, keep the shared coordinates, and their earlier results.
    fn on_lattice(&self) -> bool {
        !matches!(self.kind, Kind::Duration(_)) && self.parts.windows(2).any(|w| w[0].0 != w[1].0)
    }

    fn total(&self) -> f64 {
        crate::stats::sum(self.parts.iter().map(|(_, _, w)| *w))
    }

    /// The weight at or below the lattice point `at`.
    fn below(&self, at: i128) -> f64 {
        crate::stats::sum(self.parts.iter().map(|(o, m, w)| w * m.cdf((at - o) as f64)))
    }

    /// The probability at or below the lattice point `at`.
    fn cdf(&self, at: i128) -> f64 {
        self.below(at) / self.total()
    }

    fn limits(&self) -> (i128, i128) {
        let (lo, hi) = (crate::dates::MIN as i128, crate::dates::MAX as i128);
        match self.kind {
            Kind::DateTime(_) => (
                lo * crate::dates::NANOS_PER_DAY,
                (hi + 1) * crate::dates::NANOS_PER_DAY - 1,
            ),
            _ => (lo, hi),
        }
    }

    fn out_of_range(&self) -> OpError {
        OpError::fault(
            Fault::NumericOverflow,
            format!("{} out of range (years 1..9999)", self.kind.name()),
        )
    }

    fn value(&self, t: i128) -> OpResult<Value> {
        match self.kind {
            Kind::DateTime(_) => DateTime::from_total_nanos(t).map(Value::DateTime),
            _ => i32::try_from(t)
                .ok()
                .filter(|d| crate::dates::valid(*d))
                .map(Value::Date),
        }
        .ok_or_else(|| self.out_of_range())
    }

    /// The first lattice point whose weight at or below it satisfies
    /// `reached`, which holds from some point on. The parts' quantiles at
    /// `q` bracket a search that checks the weight there.
    fn first(&self, q: f64, reached: impl Fn(f64) -> bool) -> OpResult<i128> {
        let reached = |t: i128| reached(self.below(t));
        let (min, max) = self.limits();
        let (mut lo, mut hi) = (max, min);
        for (o, m, w) in &self.parts {
            if *w <= 0.0 {
                continue;
            }
            let x = m.quantile(q);
            if !x.is_finite() {
                return Err(self.out_of_range());
            }
            // A part's own float quantile is a few units out at most.
            let margin = 2 + (x.abs() * 4.0 * f64::EPSILON).ceil() as i128;
            lo = lo.min(o.saturating_add(x.floor() as i128).saturating_sub(margin));
            hi = hi.max(o.saturating_add(x.ceil() as i128).saturating_add(margin));
        }
        let (mut lo, mut hi) = (lo.clamp(min, max), hi.clamp(min, max));
        let mut step = 1i128;
        while !reached(hi) {
            if hi == max {
                return Err(self.out_of_range());
            }
            hi = hi.saturating_add(step).min(max);
            step = step.saturating_mul(2);
        }
        step = 1;
        while reached(lo) {
            if lo == min {
                return Ok(min);
            }
            lo = lo.saturating_sub(step).max(min);
            step = step.saturating_mul(2);
        }
        while hi - lo > 1 {
            let mid = lo + (hi - lo) / 2;
            if reached(mid) {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        Ok(hi)
    }

    /// The least outcome at `q` = 0 and the greatest at 1, as for one law.
    fn quantile(&self, q: f64) -> OpResult<i128> {
        if q > 0.0 && q < 1.0 {
            // As for listed outcomes: the first whose weight reaches q of the
            // total, compared exactly, so a point below the level never answers.
            let target = q * self.total();
            return self.first(q, |below| below >= target);
        }
        let ends = self.parts.iter().filter(|(_, _, w)| *w > 0.0).map(|(o, m, _)| {
            let x = m.quantile(if q <= 0.0 { 0.0 } else { 1.0 });
            if x.is_finite() {
                Ok(o + duration::round_nanos(x) as i128)
            } else {
                Err(self.out_of_range())
            }
        });
        let ends = ends.collect::<OpResult<Vec<_>>>()?;
        let end = if q <= 0.0 { ends.iter().min() } else { ends.iter().max() };
        end.copied().ok_or_else(|| self.out_of_range())
    }

    /// The mean, rounded to a lattice point, ties earlier: the parts'
    /// origins add up exactly, and their means in their own coordinates,
    /// which are small for narrow parts, add to the fraction.
    fn mean(&self) -> OpResult<i128> {
        let mut origins = probl_number::moments::IntegerMoments::default();
        let mut rest = crate::stats::Sum::default();
        for (o, m, w) in &self.parts {
            if !origins.push(*o, *w) {
                return Err(self.out_of_range());
            }
            rest.add(w * m.mean());
        }
        let (whole, fraction) = origins.split_mean().ok_or_else(|| self.out_of_range())?;
        let extra = fraction + rest.value() / self.total();
        if !extra.is_finite() {
            return Err(self.out_of_range());
        }
        // Ties go earlier. The fraction and the parts' means are rounded, so
        // an exact half can land an ulp or two above it.
        let below = extra.floor();
        let tie = 8.0 * f64::EPSILON * extra.abs().max(1.0);
        let step = if extra - below > 0.5 + tie { below + 1.0 } else { below };
        Ok(whole.saturating_add(step as i128))
    }

    /// The median's bounds, as for listed outcomes: apart when the weight up
    /// to an outcome is half the total, to within its rounding, and the next
    /// outcome the other end.
    fn median_bounds(&self) -> OpResult<(i128, i128)> {
        let total = self.total();
        let half = |below: f64| crate::stats::half_split(below, total);
        let lo = self.first(0.5, |below| half(below) || below > total / 2.0)?;
        let hi = if half(self.below(lo)) {
            self.first(0.5_f64.next_up(), |below| !half(below) && below > total / 2.0)?
        } else {
            lo
        };
        Ok((lo, hi))
    }
}

/// A plain datetime or date on its lattice.
fn lattice_point(v: &Value) -> Option<i128> {
    match v {
        Value::DateTime(t) => Some(t.total_nanos()),
        Value::Date(d) => Some(*d as i128),
        _ => None,
    }
}

/// The outcomes, and the unresolved weight, of a distribution of datetime
/// laws: a law, or a choice that includes laws, like `one_of` of two
/// `uniform`s, whose laws' outcomes join the choice's, weighted.
fn law_outcomes(v: &Value) -> Option<(Vec<(Value, f64)>, f64)> {
    match v {
        Value::Joint(d) => Some((d.outcomes.clone(), d.missing)),
        Value::Dist(d) if d.outcomes.iter().any(|(x, _)| matches!(x, Value::Joint(_))) => {
            let mut missing = d.missing;
            let mut out = Vec::with_capacity(d.outcomes.len());
            for (x, p) in &d.outcomes {
                match x {
                    Value::Joint(inner) => {
                        missing += p * inner.missing;
                        out.extend(inner.outcomes.iter().map(|(y, q)| (y.clone(), p * q)));
                    }
                    x => out.push((x.clone(), *p)),
                }
            }
            Some((out, missing))
        }
        _ => None,
    }
}

/// The weight at the plain value `v` of a distribution's outcomes: a datetime
/// or date law's, from its own origin, as rounded to whole nanoseconds or days,
/// and any other outcome's when it's equal to `v`, so a choice between a law
/// and "cancelled" weighs both. A continuous branch has no weight at a single
/// value. `None` unless the outcomes include such a law and no other draw.
fn weight_at(outcomes: &[(Value, f64)], v: &Value) -> Option<f64> {
    if analytic::contains(v) {
        return None;
    }
    let mut law = false;
    let mut seen = crate::stats::Sum::default();
    for (x, w) in outcomes {
        match x {
            Value::Analytic(a) => {
                let k = a.time.filter(|k| !matches!(k, Kind::Duration(_)))?;
                law = true;
                if let (Some(at), Some(kv)) = (lattice_point(v), kind(v))
                    && kv.name() == k.name()
                {
                    let part = match coordinate(x, k.origin(), &mut Budget::unlimited()).ok()? {
                        Value::Analytic(a) => Part::Analytic((*a).clone()),
                        _ => return None,
                    };
                    let one = Mixture {
                        parts: vec![(part, 1.0)],
                    };
                    seen.add(w * mass(&one, at - k.origin()));
                }
            }
            Value::Continuous(_) | Value::MultivariateNormal(_) => {}
            x if analytic::contains(x) || x.is_uncertain() => return None,
            x => {
                if ops::equals(x, v) {
                    seen.add(*w);
                }
            }
        }
    }
    law.then(|| seen.value().max(0.0))
}

/// One part's probability at the lattice point `offset` from its origin.
fn mass(m: &Mixture, offset: i128) -> f64 {
    if let [(Part::Analytic(a), _)] = &m.parts[..]
        && let Some(p) = rounded_law_mass(a, offset)
    {
        return p;
    }
    m.cdf(offset as f64) - m.cdf((offset - 1) as f64)
}

/// The probability at `k` of a law that `uniform`, `estimate` and
/// `normal_estimate` build: a uniform or normal draw rounded to whole
/// nanoseconds, ties earlier, so the value is k when the draw is in
/// (k − ½, k + ½]. Measured from the family itself, in exact integer
/// coordinates, where the CDF can't resolve one nanosecond: within an ulp of
/// 1 near the top of a broad uniform, and across a broad normal. `None` for
/// any other shape.
fn rounded_law_mass(a: &Analytic, k: i128) -> Option<f64> {
    if a.weight.is_some() || a.form.is_some() || a.domain.0 != [(0.0, 1.0)] {
        return None;
    }
    let [(_, f)] = &a.pieces[..] else {
        return None;
    };
    let identity = |g: &analytic::Affine| g.scale == 1.0 && g.offset == 0.0;
    if f.kernel != analytic::Kernel::Nanosecond
        || !identity(&f.inner)
        || f.quantum != 1.0
        || f.outer.scale != 1.0
        || f.outer.offset.fract() != 0.0
    {
        return None;
    }
    let n = k.checked_sub(f.outer.offset as i128)?;
    match a.family {
        crate::continuous::Family::Uniform { lo, hi } if lo.fract() == 0.0 && hi.fract() == 0.0 && hi > lo => {
            // In halves, so the ends' half bins are exact.
            let (lo2, hi2) = (2 * lo as i128, 2 * hi as i128);
            let inside = (2 * n + 1).min(hi2) - (2 * n - 1).max(lo2);
            Some(inside.max(0) as f64 / 2.0 / (hi - lo))
        }
        crate::continuous::Family::Normal { mean, sd } if sd > 1e3 && (2.0 * mean).fract() == 0.0 => {
            // An estimate's centre is a whole or half unit: n − mean exactly.
            let d = (2 * n - (2.0 * mean) as i128) as f64 / 2.0;
            // The density barely changes across one bin: Simpson's rule.
            let pdf = |x: f64| libm::exp(-0.5 * (x / sd) * (x / sd)) / (sd * (2.0 * std::f64::consts::PI).sqrt());
            Some((pdf(d - 0.5) + 4.0 * pdf(d) + pdf(d + 0.5)) / 6.0)
        }
        _ => None,
    }
}

/// What observing the plain value `v` from a distribution that includes
/// datetime laws weighs: rounded to whole nanoseconds or days, each outcome
/// has a probability. The weight of `v`, the unresolved weight, and the
/// weight of the other outcomes; `None` when `d` holds no such laws.
pub(crate) fn observed(d: &Value, v: &Value) -> Option<(f64, f64, f64)> {
    let (outcomes, missing) = law_outcomes(d)?;
    // A continuous branch has a density, not a probability, at `v`: leave the
    // mixture to the rule that rejects mixing them.
    if outcomes.iter().any(|(x, _)| x.is_uncertain()) {
        return None;
    }
    let seen = weight_at(&outcomes, v)?;
    let total = crate::stats::sum(outcomes.iter().map(|(_, w)| *w));
    Some((seen, missing, (total - seen).max(0.0)))
}

pub fn moments(outcomes: &[(Value, f64)]) -> Option<crate::time_stats::Moments> {
    let (k, m) = mixture(outcomes)?;
    if matches!(k, Kind::Date(_)) {
        return None;
    }
    let squared = k == Kind::Duration(true);
    // From the parts' own origins when they differ, to the nanosecond.
    let mean = match Parts::new(outcomes).filter(Parts::on_lattice) {
        Some(parts) => parts.value(parts.mean().ok()?).ok()?,
        None => k.value(m.mean()).ok()?,
    };
    let sd = m.sd();
    Some(crate::time_stats::Moments {
        mean,
        sd: duration::from_number(Value::Float(sd), squared).ok(),
        variance: if squared {
            None
        } else {
            duration::from_number(Value::Float(sd * sd), true).ok()
        },
    })
}

/// Typed queries on a `simulate` distribution of analytic temporal values, or
/// a choice that includes datetime laws.
pub(crate) fn query(b: probl_sema::Builtin, args: &[Value]) -> Option<OpResult<Value>> {
    use probl_sema::Builtin as B;
    let (outcomes, _) = law_outcomes(&args[0])?;
    if b == B::Pmf && mixture(&outcomes).is_none() {
        // Laws beside other outcomes, like "cancelled": each weighs `v`.
        let seen = weight_at(&outcomes, &args[1])?;
        let total = crate::stats::sum(outcomes.iter().map(|(_, w)| *w));
        return Some(ops::computed_prob(seen / total, "pmf"));
    }
    let (kind, m) = mixture(&outcomes)?;
    let parts = Parts::new(&outcomes)?;
    let lattice = parts.on_lattice();
    Some((|| {
        let value = match b {
            B::Sd | B::Variance if matches!(kind, Kind::Date(_)) => {
                return Err(OpError::new("dates do not support spread statistics"));
            }
            B::Mean if lattice => parts.value(parts.mean()?)?,
            B::Mean => kind.value(m.mean())?,
            B::Sd => duration::from_number(Value::Float(m.sd()), kind == Kind::Duration(true))?,
            B::Variance if kind != Kind::Duration(true) => duration::from_number(Value::Float(m.variance()), true)?,
            B::Quantile if lattice => parts.value(parts.quantile(ops::to_prob(&args[1])?)?)?,
            B::Quantile => kind.value(m.quantile(ops::to_prob(&args[1])?))?,
            B::Median | B::MedianLow | B::MedianHigh if lattice => {
                let (lo, hi) = parts.median_bounds()?;
                parts.value(match b {
                    B::MedianLow => lo,
                    B::MedianHigh => hi,
                    _ => (lo + hi).div_euclid(2),
                })?
            }
            B::Median | B::MedianLow | B::MedianHigh => {
                let (lo, hi) = m.median_bounds();
                kind.value(match b {
                    B::MedianLow => lo,
                    B::MedianHigh => hi,
                    _ => crate::stats::midpoint(lo, hi),
                })?
            }
            B::Cdf | B::Pmf => {
                if crate::analytic_time::kind(&args[1]).map(Kind::name) != Some(kind.name()) {
                    return Err(bad());
                }
                let p = match (lattice_point(&args[1]), b) {
                    // Each part from its own origin, where the query's offset
                    // is exact near it.
                    (Some(at), B::Cdf) => parts.cdf(at),
                    (Some(_), _) => weight_at(&outcomes, &args[1]).ok_or_else(bad)? / parts.total(),
                    (None, B::Cdf) => {
                        let at = coordinate(&args[1], 0, &mut Budget::unlimited())?
                            .as_f64()
                            .ok_or_else(bad)?;
                        m.cdf(at)
                    }
                    (None, _) => return Err(analytic::unsupported("pmf of analytic durations")),
                };
                ops::computed_prob(p, b.name())?
            }
            B::Pdf => {
                return Err(OpError::new(
                    "pdf needs a continuous numeric distribution; use cdf for temporal forecasts",
                ));
            }
            _ => {
                return Err(analytic::unsupported(&format!(
                    "`{}` on analytic time distributions",
                    b.name()
                )));
            }
        };
        Ok(value)
    })())
}

fn date_binary(op: BinOp, a: &Value, b: &Value, budget: &mut Budget) -> OpResult<Value> {
    use BinOp::*;
    use Kind::*;
    if op == Add && !matches!(kind(a), Some(Date(_))) {
        return date_binary(op, b, a, budget);
    }
    let Some(Date(origin)) = kind(a) else {
        return Err(bad());
    };
    let x = coordinate(a, origin as i128, budget)?;
    match kind(b) {
        Some(Date(_)) if compare(op) || op == Sub => {
            let y = coordinate(b, origin as i128, budget)?;
            let result = ops::binary(op, &x, &y, budget)?;
            if op == Sub {
                duration::construct(&result, crate::dates::NANOS_PER_DAY as u64, budget)
            } else {
                Ok(result)
            }
        }
        Some(Duration(false)) if matches!(op, Add | Sub) => {
            let n = coordinate(b, 0, budget)?;
            let days = ops::binary(Div, &n, &Value::Int(crate::dates::NANOS_PER_DAY.into()), budget)?;
            let integral = match &days {
                Value::Analytic(a) => a.pieces.iter().all(|(_, f)| f.integer_valued()),
                v => v.as_f64().is_some_and(|n| n.fract() == 0.0),
            };
            if !integral {
                return Err(crate::duration::whole_days_error());
            }
            let v = ops::binary(op, &x, &days, budget)?;
            date_from_days(v, origin)
        }
        None if matches!(op, Add | Sub) && (matches!(b, Value::Int(_)) || matches!(b,Value::Analytic(a) if a.int)) => {
            date_from_days(ops::binary(op, &x, b, budget)?, origin)
        }
        _ => Err(bad()),
    }
}
fn date_from_days(v: Value, origin: i32) -> OpResult<Value> {
    if let Value::Analytic(a) = &v {
        let outside = a.cdf((crate::dates::MIN as i64 - origin as i64 - 1) as f64)
            + (1.0 - a.cdf((crate::dates::MAX as i64 - origin as i64) as f64));
        if !outside.is_finite() || outside > 0.0 {
            return Err(
                OpError::new("date arithmetic has outcomes outside the supported calendar (years 1..9999)")
                    .help("use bounded delays or move the starting date away from the calendar boundary"),
            );
        }
    }
    wrap(v, Kind::Date(origin))
}

/// Calendar/clock projections on the same latent, preserving observations.
pub(crate) fn project(b: probl_sema::Builtin, a: &Analytic, budget: &mut Budget) -> OpResult<Value> {
    use probl_sema::Builtin as B;
    let n = Analytic {
        time: None,
        ..a.clone()
    };
    match (b, a.time) {
        (B::Date, Some(Kind::Date(_))) | (B::DateTime, Some(Kind::DateTime(_))) => {
            Ok(Value::Analytic(Arc::new(a.clone())))
        }
        (B::DateTime, Some(Kind::Date(origin))) => {
            let v = ops::binary(
                BinOp::Mul,
                &Value::Analytic(Arc::new(n)),
                &Value::Int(crate::dates::NANOS_PER_DAY.into()),
                budget,
            )?;
            wrap(v, Kind::DateTime(origin as i128 * crate::dates::NANOS_PER_DAY))
        }
        (B::Date, Some(Kind::DateTime(origin))) => {
            let day = origin.div_euclid(crate::dates::NANOS_PER_DAY);
            let clock = origin.rem_euclid(crate::dates::NANOS_PER_DAY);
            let v = analytic::time_floor(&n, clock as f64, crate::dates::NANOS_PER_DAY as f64, budget)?;
            wrap(v, Kind::Date(day as i32))
        }
        (B::Hour | B::Minute | B::Second | B::Nanosecond, Some(Kind::DateTime(origin))) => {
            let (unit, modulus) = match b {
                B::Hour => (3_600_000_000_000.0, 24.0),
                B::Minute => (60_000_000_000.0, 60.0),
                B::Second => (1_000_000_000.0, 60.0),
                _ => (1.0, 1_000_000_000.0),
            };
            let clock = origin.rem_euclid(crate::dates::NANOS_PER_DAY) as f64;
            match analytic::time_floor(&n, clock, unit, budget)? {
                Value::Analytic(x) => analytic::clock_field(&x, modulus, budget),
                v => Ok(Value::Int(
                    probl_number::Integer::from_f64(v.as_f64().unwrap().rem_euclid(modulus)).unwrap(),
                )),
            }
        }
        _ => Err(OpError::new(format!(
            "`{}` needs a compatible calendar value",
            b.name()
        ))),
    }
}

/// A continuous interval on the relative clock, rounded to nanoseconds when
/// drawn. The exact epoch is never folded into a binary64 timestamp.
/// Uniform when `z` is `None`; otherwise a normal estimate whose central
/// interval, at the level with normal quantile `z`, runs from `lo` to `hi`.
pub(crate) fn distribution(
    lo: DateTime,
    hi: DateTime,
    z: Option<crate::continuous::Level>,
    budget: &mut Budget,
) -> OpResult<Value> {
    use crate::{continuous::Family, dist::Dist};
    let width = hi.total_nanos() - lo.total_nanos();
    if width == 0 && z.is_none() {
        return Ok(Dist::from_pairs(vec![(Value::DateTime(lo), 1.0)], 0.0).into_value());
    }
    if width <= 0 {
        return Err(OpError::fault(
            Fault::DomainError,
            "datetime interval needs its lower endpoint before its upper endpoint",
        ));
    }
    let family = match z {
        None => Family::uniform(0.0, width as f64)?,
        Some(z) => Family::normal_estimate(0.0, width as f64, z, "a datetime estimate")?,
    };
    let v = datetime(
        Value::Analytic(Arc::new(Analytic::new(0, family))),
        lo.total_nanos(),
        budget,
    )?;
    crate::joint::of(vec![(v, 1.0)], 0.0, budget)
}

//! Time dimensions on analytic outcomes. Datetimes use an exact epoch and a
//! rounded relative offset, so calendar magnitude never consumes clock precision.
pub(crate) mod clock;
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
use clock::Clock;
use num_rational::BigRational;
use num_traits::{ToPrimitive, Zero};
use probl_syntax::ast::BinOp;
use std::cmp::Ordering;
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
    if compare(op) {
        let operands = match (a, b) {
            (Value::Analytic(x), Value::DateTime(at)) => Some((x, at, op)),
            (Value::DateTime(at), Value::Analytic(x)) => {
                let reversed = match op {
                    Lt => Gt,
                    Le => Ge,
                    Gt => Lt,
                    Ge => Le,
                    _ => op,
                };
                Some((x, at, reversed))
            }
            _ => None,
        };
        if let Some((x, at, op)) = operands
            && let Some(Kind::DateTime(origin)) = x.time
            && let Some((clock, shift)) = rounded_clock(x)
        {
            let yes = clock.region(op, at.total_nanos() - origin - shift);
            if budget.certify_tails && clock.sd.is_some() {
                for side in [&yes, &yes.complement()] {
                    let feasible = x.domain.intersect(side);
                    if !feasible.0.is_empty() && feasible.mass() == 0.0 {
                        return Err(analytic::comparison_precision());
                    }
                }
            }
            return Ok(analytic::Event::single(x.latent(), yes).value(budget.certify_tails));
        }
    }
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
        let outside = match rounded_clock(a) {
            Some((c, shift)) => {
                a.share(&c.region(BinOp::Lt, low.saturating_sub(origin).saturating_sub(shift)))
                    + a.share(&c.region(BinOp::Ge, high.saturating_sub(origin).saturating_sub(shift)))
            }
            None => {
                a.cdf(low.saturating_sub(origin).saturating_sub(1) as f64)
                    + (1.0 - a.cdf(high.saturating_sub(origin).saturating_sub(1) as f64))
            }
        };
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
    if let Some(parts) = Parts::new(outcomes).filter(Parts::order_on_lattice) {
        return parts.quantile(q).and_then(|t| parts.value(t)).ok();
    }
    let (k, m) = mixture(outcomes)?;
    k.value(m.quantile(q)).ok()
}
pub fn median(outcomes: &[(Value, f64)]) -> Option<Value> {
    if let Some(parts) = Parts::new(outcomes).filter(Parts::order_on_lattice) {
        let (lo, hi) = parts.median_bounds().ok()?;
        return parts.midpoint(lo, hi).ok();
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
    duration_bounds: Option<(i128, i128)>,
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
                let (origin, part) = match coordinate(v, k.origin(), &mut budget).ok()? {
                    Value::Analytic(a) => (k.origin(), Part::Analytic((*a).clone())),
                    Value::Int(n)
                        if matches!(k, Kind::Duration(false))
                            && let Some(tick) = n.to_i128() =>
                    {
                        (tick, Part::Point(0.0))
                    }
                    v => (k.origin(), Part::Point(v.as_f64()?)),
                };
                Some((
                    origin,
                    Mixture {
                        parts: vec![(part, 1.0)],
                    },
                    *w,
                ))
            })
            .collect::<Option<Vec<_>>>()?;
        // An elapsed time derived from a rounded clock still has integer
        // outcomes. Use that clock's support; other durations can be fractional.
        let duration_bounds = if kind == Kind::Duration(false) {
            parts
                .iter()
                .try_fold((i128::MAX, i128::MIN), |(min, max), (o, m, _)| {
                    let (lo, hi) = match m.parts.as_slice() {
                        [(Part::Point(0.0), _)] => (*o, *o),
                        _ => {
                            let (a, c, shift) = native(m)?;
                            let (lo, hi) = match &a.domain.1 {
                                Some(domain) => domain.search_bounds()?,
                                None if a.domain.is_full() && c.sd.is_none() => (0, c.width),
                                _ => return None,
                            };
                            (shift.checked_add(lo)?, shift.checked_add(hi)?)
                        }
                    };
                    Some((min.min(lo), max.max(hi)))
                })
                .filter(|(lo, hi)| hi.checked_sub(*lo).is_some())
        } else {
            None
        };
        Some(Parts {
            kind,
            parts,
            duration_bounds,
        })
    }

    /// Use integer coordinates for separate origins, exact uniform endpoints
    /// and restrictions whose boundaries need more precision than a float.
    fn on_lattice(&self) -> bool {
        !matches!(self.kind, Kind::Duration(_))
            && (self.parts.windows(2).any(|w| w[0].0 != w[1].0)
                || self
                    .parts
                    .iter()
                    .any(|(_, m, _)| native(m).is_some_and(|(a, c, _)| c.sd.is_none() || a.domain.1.is_some())))
    }

    fn order_on_lattice(&self) -> bool {
        self.on_lattice() || self.duration_bounds.is_some()
    }

    fn total(&self) -> f64 {
        crate::stats::sum(self.parts.iter().map(|(_, _, w)| *w))
    }

    /// The weight at or below the lattice point `at`.
    fn below(&self, at: i128) -> f64 {
        crate::stats::sum(self.parts.iter().map(|(o, m, w)| w * part_cdf(m, at - o)))
    }

    /// The probability at or below the lattice point `at`.
    fn cdf(&self, at: i128) -> f64 {
        self.below(at) / self.total()
    }

    fn limits(&self) -> (i128, i128) {
        if let Some(bounds) = self.duration_bounds {
            return bounds;
        }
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
        if matches!(self.kind, Kind::Duration(_)) {
            return OpError::fault(Fault::NumericOverflow, "duration has no finite endpoint");
        }
        OpError::fault(
            Fault::NumericOverflow,
            format!("{} out of range (years 1..9999)", self.kind.name()),
        )
    }

    fn value(&self, t: i128) -> OpResult<Value> {
        match self.kind {
            Kind::Duration(squared) => return duration::from_number(Value::Int(t.into()), squared),
            Kind::DateTime(_) => DateTime::from_total_nanos(t).map(Value::DateTime),
            _ => i32::try_from(t)
                .ok()
                .filter(|d| crate::dates::valid(*d))
                .map(Value::Date),
        }
        .ok_or_else(|| self.out_of_range())
    }

    fn midpoint(&self, lo: i128, hi: i128) -> OpResult<Value> {
        crate::builtins::midpoint(&self.value(lo)?, &self.value(hi)?, &mut Budget::unlimited())
    }

    /// The first lattice point whose weight at or below it satisfies
    /// `reached`, which holds from some point on. The parts' quantiles at
    /// `q` bracket a search that checks the weight there.
    fn first(&self, q: f64, reached: impl Fn(i128) -> bool) -> OpResult<i128> {
        let (min, max) = self.limits();
        let (mut lo, mut hi) = (max, min);
        for (o, m, w) in &self.parts {
            if *w <= 0.0 {
                continue;
            }
            if let Some((a, _, shift)) = native(m)
                && let Some((first, last)) = a.domain.1.as_ref().and_then(|d| d.search_bounds())
            {
                lo = lo.min(o + shift + first);
                hi = hi.max(o + shift + last);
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
        if q == 0.5
            && let Some((lo, _)) = self.symmetric_normal_medians()
        {
            return Ok(lo);
        }
        if let [(origin, m, _)] = &self.parts[..]
            && let Some((a, clock, shift)) = native(m)
            && clock.sd.is_none()
            && a.domain.is_full()
        {
            let offset = BigRational::from_float(q).expect("finite quantile")
                * BigRational::from_integer(clock.width.into())
                - BigRational::new(1.into(), 2.into());
            return Ok(origin
                + shift
                + offset
                    .ceil()
                    .to_integer()
                    .to_i128()
                    .ok_or_else(|| self.out_of_range())?);
        }
        if q > 0.0 && q < 1.0 {
            // As for listed outcomes: the first whose weight reaches q of the
            // total, compared exactly, so a point below the level never answers.
            return self.first(q, |at| self.compare_cdf(at, q) != Ordering::Less);
        }
        let ends = self.parts.iter().filter(|(_, _, w)| *w > 0.0).map(|(o, m, _)| {
            if let Some((a, clock, shift)) = native(m) {
                let upper = q >= 1.0;
                let end = match &a.domain.1 {
                    Some(d) => d.endpoint(upper),
                    None if a.domain.is_full() && clock.sd.is_none() => Some(if upper { clock.width } else { 0 }),
                    _ => None,
                };
                if let Some(end) = end {
                    return Ok(o + shift + end);
                }
            }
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

    /// Compare in weight space, as for listed atoms. Resolve ambiguous cuts
    /// inside uniform components using their exact half-bin boundaries.
    fn compare_cdf(&self, at: i128, q: f64) -> Ordering {
        let target = q * self.total();
        let below = self.below(at);
        if !below.is_finite() || (below - target).abs() > 4.0 * f64::EPSILON * target {
            return below.total_cmp(&target);
        }
        let mut sum = BigRational::zero();
        let mut total = BigRational::zero();
        let mut has_fraction = false;
        for (o, m, w) in &self.parts {
            let weight = BigRational::from_float(*w).expect("finite outcome weight");
            total += &weight;
            if let Some((a, c, shift)) = native(m)
                && c.sd.is_none()
                && a.domain.is_full()
            {
                let k = at - o - shift;
                if (0..c.width).contains(&k) {
                    has_fraction = true;
                    sum += weight * BigRational::new((2 * k + 1).into(), (2 * c.width).into());
                    continue;
                }
            }
            let p = BigRational::from_float(part_cdf(m, at - o)).expect("finite component CDF");
            sum += weight * p;
        }
        if has_fraction {
            sum.cmp(&(total * BigRational::from_float(q).expect("finite quantile")))
        } else {
            below.total_cmp(&target)
        }
    }

    /// Native clocks are symmetric about their exact half-tick centre.
    /// Keep the component means and weights exact through the final rounding.
    fn mean(&self) -> OpResult<i128> {
        let mut sum = BigRational::zero();
        let mut total = BigRational::zero();
        for (o, m, w) in &self.parts {
            let offset = if let Some((a, c, shift)) = native(m)
                && a.domain.is_full()
            {
                BigRational::new((c.width + 2 * shift).into(), 2.into())
            } else if let Some((a, _, shift)) = native(m)
                && let Some((mean, _)) = a.domain.1.as_ref().and_then(|d| d.moments())
            {
                mean + BigRational::from_integer(shift.into())
            } else {
                BigRational::from_float(m.mean()).ok_or_else(|| self.out_of_range())?
            };
            let w = BigRational::from_float(*w).ok_or_else(|| self.out_of_range())?;
            sum += &w * (BigRational::from_integer((*o).into()) + offset);
            total += w;
        }
        if total.is_zero() {
            return Err(self.out_of_range());
        }
        // ceil(mean - 1/2) chooses the earlier tick at an exact tie.
        (sum / total - BigRational::new(1.into(), 2.into()))
            .ceil()
            .to_integer()
            .to_i128()
            .ok_or_else(|| self.out_of_range())
    }

    /// A mixture of full normals with matching weights and spreads at
    /// reflected centres is symmetric before rounding. Its median lies in
    /// the bin containing that centre, or in both bins if it is on a cut.
    fn symmetric_normal_medians(&self) -> Option<(i128, i128)> {
        let mut components = Vec::with_capacity(self.parts.len());
        let (mut left, mut right) = (i128::MAX, i128::MIN);
        for (o, m, w) in &self.parts {
            let (a, c, shift) = native(m)?;
            let sd = c.sd?;
            if !a.domain.is_full() {
                return None;
            }
            let centre = 2 * (o + shift) + c.width;
            left = left.min(centre);
            right = right.max(centre);
            components.push((sd.to_bits(), w.to_bits(), centre));
        }
        // Centres above are in half-ticks, so their sum is four times
        // the midpoint. This also handles half-tick and pre-epoch centres.
        let centre4 = left + right;
        components.sort_unstable();
        for group in components.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
            if !group.iter().zip(group.iter().rev()).all(|(a, b)| a.2 + b.2 == centre4) {
                return None;
            }
        }
        let lo = (centre4 + 1).div_euclid(4);
        let hi = (centre4 + 2).div_euclid(4);
        let supported = |at| self.parts.iter().any(|(o, m, w)| *w > 0.0 && mass(m, at - o) > 0.0);
        // In a gap between numerically disjoint normals, find the last
        // represented tick before the centre and the first one after it.
        let low = if supported(lo) {
            lo
        } else {
            self.first(0.5, |at| at >= lo || !self.has_mass_after(at, lo)).ok()?
        };
        let high = if low == hi || supported(hi) {
            hi
        } else {
            self.first(0.5, |at| at > low && self.has_mass_after(low, at)).ok()?
        };
        Some((low, high))
    }

    /// Within rounding distance of half, distinguish error in the branch
    /// weights from genuine probability in the last bins of a broad branch.
    fn median_tail_order(&self, at: i128, total: f64) -> Option<Ordering> {
        let mut branches = crate::stats::Sum::default();
        let mut tails = crate::stats::Sum::default();
        for (o, m, w) in &self.parts {
            let t = at - o;
            let p = part_cdf(m, t);
            if p >= 0.5 {
                branches.add(*w);
                let upper = match native(m) {
                    Some((a, c, shift)) => a.share(&c.region(BinOp::Gt, t - shift)),
                    None => 1.0 - p,
                };
                tails.add(-w * upper);
            } else {
                tails.add(w * p);
            }
        }
        crate::stats::half_split(branches.value(), total).then(|| tails.value().total_cmp(&0.0))
    }

    /// Whether any component has positive mass in (lo, hi], even when its
    /// weighted contribution is too small to change the summed CDF.
    fn has_mass_after(&self, lo: i128, hi: i128) -> bool {
        self.parts.iter().filter(|(_, _, w)| *w > 0.0).any(|(o, m, _)| {
            if let Some((a, c, shift)) = native(m) {
                let interval = c
                    .region(BinOp::Gt, lo - o - shift)
                    .intersect(&c.region(BinOp::Le, hi - o - shift));
                a.share(&interval) > 0.0
            } else {
                m.cdf((hi - o) as f64) > m.cdf((lo - o) as f64)
            }
        })
    }

    fn median_bounds(&self) -> OpResult<(i128, i128)> {
        if let Some(bounds) = self.symmetric_normal_medians() {
            return Ok(bounds);
        }
        let total = self.total();
        let half = |below| crate::stats::half_split(below, total);
        let mut lo = self.first(0.5, |t| {
            let below = self.below(t);
            below > total / 2.0 || half(below)
        })?;
        if !half(self.below(lo)) {
            return Ok((lo, lo));
        }

        // Across a dense clock, several adjacent *positive* bins may fit in
        // the rounding tolerance. Locate the actual crossing inside that run.
        let bin = crate::stats::sum(self.parts.iter().map(|(o, m, w)| w * mass(m, lo - o)));
        let next = crate::stats::sum(
            self.parts
                .iter()
                .filter(|(_, _, w)| !half(total / 2.0 + w))
                .map(|(o, m, w)| w * mass(m, lo.saturating_add(1) - o)),
        );
        if next > 0.0 && half(total / 2.0 + bin) && half(total / 2.0 + next) {
            let compare = |t| {
                let below = self.below(t);
                if half(below) {
                    self.median_tail_order(t, total)
                        .unwrap_or_else(|| self.compare_cdf(t, 0.5))
                } else {
                    below.total_cmp(&(total / 2.0))
                }
            };
            lo = self.first(0.5, |t| compare(t) != Ordering::Less)?;
            if compare(lo) != Ordering::Equal {
                return Ok((lo, lo));
            }
        }
        // At a split, the upper median is the very next positive outcome,
        // however little its weight changes the cumulative probability.
        let hi = self.first(0.5, |t| t > lo && self.has_mass_after(lo, t))?;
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

/// A rounded, untranslated latent, optionally shifted by a whole number of ticks.
fn rounding_shift(a: &Analytic) -> Option<i128> {
    let [(_, f)] = &a.pieces[..] else { return None };
    if a.weight.is_some()
        || a.form.is_some()
        || f.kernel != analytic::Kernel::Nanosecond
        || f.inner != analytic::Affine::IDENTITY
        || f.outer.scale != 1.0
        || f.outer.offset.fract() != 0.0
        || f.quantum != 1.0
    {
        return None;
    }
    Some(f.outer.offset as i128)
}

fn rounded_clock(a: &Analytic) -> Option<(Clock, i128)> {
    let width = a.clock_width?;
    let shift = rounding_shift(a)?;
    let sd = match a.family {
        crate::continuous::Family::Uniform { .. } => None,
        crate::continuous::Family::Normal { sd, .. } => Some(sd),
        _ => return None,
    };
    Some((Clock { width, sd }, shift))
}

fn native(m: &Mixture) -> Option<(&Analytic, Clock, i128)> {
    let [(Part::Analytic(a), _)] = &m.parts[..] else {
        return None;
    };
    let (c, shift) = rounded_clock(a)?;
    Some((a, c, shift))
}

fn part_cdf(m: &Mixture, t: i128) -> f64 {
    match native(m) {
        Some((a, c, shift)) if a.domain.is_full() => c.cdf(t - shift),
        Some((a, c, shift)) => a.share(&c.region(BinOp::Le, t - shift)),
        None => m.cdf(t as f64),
    }
}

pub(crate) fn clock_moments(a: &Analytic) -> Option<(f64, f64)> {
    let (c, shift) = rounded_clock(a)?;
    if a.domain.is_full() {
        if c.sd.is_some() {
            return None;
        }
        let n = c.width as f64;
        return Some((n / 2.0 + shift as f64, (n * n + 2.0) / 12.0));
    }
    let (mean, var) = a.domain.1.as_ref()?.moments()?;
    Some(((mean + BigRational::from_integer(shift.into())).to_f64()?, var))
}

pub(crate) fn datetime_at_tick(a: &Analytic, tick: i128) -> Option<OpResult<Value>> {
    let Kind::DateTime(origin) = a.time? else { return None };
    let (_, shift) = rounded_clock(a)?;
    Some(
        DateTime::from_total_nanos(origin + tick + shift)
            .map(Value::DateTime)
            .ok_or_else(|| OpError::fault(Fault::NumericOverflow, "datetime out of range (years 1..9999)")),
    )
}

pub(crate) fn fixed_datetime(a: &Analytic) -> Option<OpResult<Value>> {
    datetime_at_tick(a, a.domain.1.as_ref()?.singleton()?)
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

/// Probability of the rounded bin (k−½,k+½], including when the
/// constructor obtained its uniform or normal family from clock arithmetic.
fn rounded_law_mass(a: &Analytic, k: i128) -> Option<f64> {
    if let Some((clock, shift)) = rounded_clock(a) {
        return Some(if a.domain.is_full() {
            clock.bin_mass(k - shift)
        } else {
            a.share(&clock.region(BinOp::Eq, k - shift))
        });
    }
    if !a.domain.is_full() {
        return None;
    }
    let offset = k.checked_sub(rounding_shift(a)?)?;
    use crate::continuous::Family;
    match a.family {
        Family::Uniform { lo, hi } if lo.fract() == 0.0 && hi.fract() == 0.0 => {
            let start = lo as i128;
            let width = (hi as i128).checked_sub(start)?;
            (width > 0).then(|| Clock { width, sd: None }.bin_mass(offset.saturating_sub(start)))
        }
        Family::Normal { mean, sd } if (2.0 * mean).fract() == 0.0 => {
            let centre = mean.floor();
            let width = if centre == mean { 0 } else { 1 };
            Some(Clock { width, sd: Some(sd) }.bin_mass(offset.saturating_sub(centre as i128)))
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
            B::Quantile if parts.order_on_lattice() => parts.value(parts.quantile(ops::to_prob(&args[1])?)?)?,
            B::Quantile => kind.value(m.quantile(ops::to_prob(&args[1])?))?,
            B::Median | B::MedianLow | B::MedianHigh if parts.order_on_lattice() => {
                let (lo, hi) = parts.median_bounds()?;
                match b {
                    B::MedianLow => parts.value(lo)?,
                    B::MedianHigh => parts.value(hi)?,
                    _ => parts.midpoint(lo, hi)?,
                }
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
    let mut draw = Analytic::new(0, family);
    draw.clock_width = Some(width);
    let v = datetime(Value::Analytic(Arc::new(draw)), lo.total_nanos(), budget)?;
    crate::joint::of(vec![(v, 1.0)], 0.0, budget)
}

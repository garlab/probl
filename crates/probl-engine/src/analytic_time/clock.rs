//! A cut after a rounded clock tick is a half-integer in the underlying draw.
//! Keep these cuts on the latent when conditioning. Two cuts can have the same
//! binary64 CDF, even when the interval between them has measurable probability.
use crate::analytic::Domain;
use crate::continuous::{Rng, std_normal_cdf, std_normal_pdf};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{ToPrimitive, Zero};
use probl_syntax::ast::BinOp;
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Clock {
    pub width: i128,
    pub sd: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Cut {
    Probability(f64),
    After(i128),
}

const START: Cut = Cut::Probability(0.0);
const END: Cut = Cut::Probability(1.0);

impl Clock {
    fn after(self, tick: i128) -> Cut {
        if self.sd.is_none() && tick < 0 {
            START
        } else if self.sd.is_none() && tick >= self.width {
            END
        } else {
            Cut::After(tick)
        }
    }

    // Twice the distance from the centre, before conversion to floating point.
    fn z(self, tick: i128, sd: f64) -> f64 {
        tick.saturating_mul(2).saturating_add(1).saturating_sub(self.width) as f64 * 0.5 / sd
    }

    fn tail(self, edge: Cut, upper: bool) -> f64 {
        match edge {
            Cut::Probability(p) => {
                if upper {
                    1.0 - p
                } else {
                    p
                }
            }
            Cut::After(t) => match self.sd {
                Some(sd) => {
                    let z = self.z(t, sd);
                    std_normal_cdf(if upper { -z } else { z })
                }
                None => {
                    let n = 2 * t + 1;
                    let span = 2 * self.width;
                    (if upper { span - n } else { n }) as f64 / span as f64
                }
            },
        }
    }

    fn cmp(self, a: Cut, b: Cut) -> Ordering {
        match (a, b) {
            (Cut::After(x), Cut::After(y)) => x.cmp(&y),
            (Cut::Probability(x), Cut::Probability(y)) => x.total_cmp(&y),
            (Cut::After(_), START) | (END, Cut::After(_)) => Ordering::Greater,
            (START, Cut::After(_)) | (Cut::After(_), END) => Ordering::Less,
            _ => {
                if self.tail(a, false) > 0.5 && self.tail(b, false) > 0.5 {
                    self.tail(b, true).total_cmp(&self.tail(a, true))
                } else {
                    self.tail(a, false).total_cmp(&self.tail(b, false))
                }
            }
        }
    }

    fn measure(self, lo: Cut, hi: Cut) -> f64 {
        if lo == hi {
            return 0.0;
        }
        if let (Cut::After(a), Cut::After(b)) = (lo, hi) {
            let width = (b - a) as f64;
            match self.sd {
                None => return width / self.width as f64,
                Some(sd) => {
                    let span = width / sd;
                    let mid = (a + b + 1 - self.width) as f64 * 0.5 / sd;
                    // Integrate locally when subtracting nearly equal tails would
                    // lose precision. The bound includes the slope in the tails.
                    if span * (1.0 + mid.abs()) < 1e-3 {
                        return span
                            * (std_normal_pdf(mid - span / 2.0)
                                + 4.0 * std_normal_pdf(mid)
                                + std_normal_pdf(mid + span / 2.0))
                            / 6.0;
                    }
                }
            }
        }
        if self.tail(lo, false) >= 0.5 {
            self.tail(lo, true) - self.tail(hi, true)
        } else {
            self.tail(hi, false) - self.tail(lo, false)
        }
    }

    pub fn cdf(self, t: i128) -> f64 {
        self.tail(self.after(t), false)
    }

    pub fn bin_mass(self, t: i128) -> f64 {
        self.measure(self.after(t.saturating_sub(1)), self.after(t))
    }

    pub fn full_domain(self) -> ClockDomain {
        ClockDomain {
            clock: self,
            ranges: vec![(START, END)],
        }
    }

    pub fn region(self, op: BinOp, t: i128) -> Domain {
        use BinOp::*;
        let before = self.after(t.saturating_sub(1));
        let after = self.after(t);
        let interval = match op {
            Lt => (START, before),
            Le => (START, after),
            Ge => (before, END),
            Gt => (after, END),
            Eq | Ne => (before, after),
            _ => unreachable!("clock comparison"),
        };
        let mut ranges = Vec::new();
        if self.cmp(interval.0, interval.1).is_lt() {
            ranges.push(interval);
        }
        let domain = ClockDomain { clock: self, ranges }.domain();
        if op == Ne { domain.complement() } else { domain }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ClockDomain {
    clock: Clock,
    ranges: Vec<(Cut, Cut)>,
}

impl ClockDomain {
    fn domain(self) -> Domain {
        let approx = self
            .ranges
            .iter()
            .map(|&(a, b)| (self.clock.tail(a, false), self.clock.tail(b, false)))
            .collect();
        Domain(approx, Some(Box::new(self)))
    }

    pub fn key(&self) -> impl Ord + std::hash::Hash + use<> {
        let key = |cut| match cut {
            Cut::Probability(p) => (false, p.to_bits() as i128),
            Cut::After(t) => (true, t),
        };
        (
            self.clock.width,
            self.clock.sd.map(f64::to_bits),
            self.ranges.iter().map(|&(a, b)| (key(a), key(b))).collect::<Vec<_>>(),
        )
    }

    pub fn mass(&self) -> f64 {
        crate::stats::sum(self.ranges.iter().map(|&(a, b)| self.clock.measure(a, b)))
    }

    pub fn full(&self) -> bool {
        self.ranges == [(START, END)]
    }

    fn first_tick(&self, edge: Cut) -> Option<i128> {
        match edge {
            Cut::After(t) => Some(t + 1),
            START if self.clock.sd.is_none() => Some(0),
            _ => None,
        }
    }

    fn last_tick(&self, edge: Cut) -> Option<i128> {
        match edge {
            Cut::After(t) => Some(t),
            END if self.clock.sd.is_none() => Some(self.clock.width),
            _ => None,
        }
    }

    pub fn endpoint(&self, upper: bool) -> Option<i128> {
        if upper {
            self.last_tick(self.ranges.last()?.1)
        } else {
            self.first_tick(self.ranges.first()?.0)
        }
    }

    pub fn bounds(&self) -> Option<(i128, i128)> {
        Some((self.endpoint(false)?, self.endpoint(true)?))
    }

    pub fn singleton(&self) -> Option<i128> {
        let (lo, hi) = self.bounds()?;
        (lo == hi).then_some(lo)
    }

    /// Raw moments on the discrete uniform clock. An interior tick has two
    /// half-bins, either endpoint one. The sums of k and k² over a run are
    /// polynomials, so even a calendar-wide restriction costs one step per run.
    fn uniform_moments(&self) -> Option<(BigRational, f64)> {
        let mut count = BigInt::zero();
        let mut first = BigInt::zero();
        let mut second = BigInt::zero();
        for &(a, b) in &self.ranges {
            let (lo, hi) = (self.first_tick(a)?, self.last_tick(b)?);
            let n = BigInt::from(hi - lo + 1);
            let start = BigInt::from(lo);
            // Sums of j and j² over j = 0 .. n-1, with both half-bins.
            let sum_j = &n * (&n - 1);
            let sum_j2 = &sum_j * (2 * &n - 1) / 3;
            count += 2 * &n;
            first += 2 * &n * &start + &sum_j;
            second += 2 * &n * &start * &start + 2 * &start * &sum_j + sum_j2;
            if lo == 0 {
                count -= 1;
            }
            if hi == self.clock.width {
                count -= 1;
                first -= hi;
                second -= BigInt::from(hi) * hi;
            }
        }
        if count.is_zero() {
            return None;
        }
        let mean = BigRational::new(first, count.clone());
        let variance = BigRational::new(second, count) - &mean * &mean;
        Some((mean, variance.to_f64()?))
    }

    /// Finite bounds for searching a normal: beyond 40 standard deviations
    /// even a whole tail has zero mass in binary64.
    fn normal_span(&self, a: Cut, b: Cut, sd: f64) -> Option<(i128, i128)> {
        let reach = (40.0 * sd).ceil() as i128 + 2;
        let centre = self.clock.width / 2;
        let lo = match a {
            START => centre - reach,
            Cut::After(k) => k + 1,
            _ => return None,
        };
        let hi = match b {
            END => centre + reach,
            Cut::After(k) => k,
            _ => return None,
        };
        Some((lo.max(centre - reach), hi.min(centre + reach)))
    }

    pub fn search_bounds(&self) -> Option<(i128, i128)> {
        match self.clock.sd {
            Some(sd) => self.normal_span(self.ranges.first()?.0, self.ranges.last()?.1, sd),
            None => self.bounds(),
        }
    }

    fn normal_quantile(&self, a: Cut, b: Cut, span: (i128, i128), q: f64) -> i128 {
        let (mut lo, mut hi) = span;
        let mass = self.clock.measure(a, b);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.clock.measure(a, Cut::After(mid)) / mass >= q {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        lo
    }

    pub fn moments(&self) -> Option<(BigRational, f64)> {
        let Some(sd) = self.clock.sd else {
            return self.uniform_moments();
        };
        let mut parts = Vec::new();
        let origin = self.normal_quantile(
            self.ranges.first()?.0,
            self.ranges.last()?.1,
            self.search_bounds()?,
            0.5,
        );
        for &(a, b) in &self.ranges {
            let mass = self.clock.measure(a, b);
            if mass <= 0.0 {
                continue;
            }
            let (lo, hi) = self.normal_span(a, b, sd)?;
            let centre = self.normal_quantile(a, b, (lo, hi), 0.5);
            // Use the same bin-sum and quadrature methods as other rounded
            // outcomes, in local coordinates even when both CDFs round to 1.
            let expected = |f: &dyn Fn(f64) -> f64| {
                if hi - lo <= 4096 {
                    Some(crate::stats::sum((lo..=hi).map(|k| {
                        f((k - centre) as f64) * (self.clock.measure(Cut::After(k - 1), Cut::After(k)) / mass)
                    })))
                } else {
                    crate::quadrature::moment(
                        |q| f((self.normal_quantile(a, b, (lo, hi), q) - centre) as f64),
                        0.0,
                        1.0,
                        1e-10,
                    )
                }
            };
            let mean = expected(&|x| x)?;
            let variance = expected(&|x| (x - mean).powi(2))?;
            parts.push(((centre - origin) as f64 + mean, variance.sqrt(), mass));
        }
        let mean = crate::stats::weighted_mean(parts.iter().map(|&(m, _, w)| (m, w)));
        let sd = crate::stats::weighted_sd(parts.iter().copied());
        Some((
            BigRational::from_integer(origin.into()) + BigRational::from_float(mean)?,
            sd * sd,
        ))
    }

    pub fn contains_tick(&self, tick: i128) -> bool {
        let cut = self.clock.after(tick);
        self.ranges
            .iter()
            .any(|&(lo, hi)| self.clock.cmp(lo, cut).is_lt() && !self.clock.cmp(cut, hi).is_gt())
    }

    /// Sample in the original clock coordinates. The CDF coordinate alone
    /// cannot identify one nanosecond near the upper endpoint of a wide law.
    pub fn sample(&self, rng: &mut Rng) -> Option<(f64, f64, i128)> {
        if let Some(sd) = self.clock.sd {
            let i = rng.choose(self.ranges.iter().map(|&(a, b)| self.clock.measure(a, b)))?;
            let (a, b) = self.ranges[i];
            let span = self.normal_span(a, b, sd)?;
            let lo = self.normal_quantile(a, b, span, rng.open());
            return Some((self.clock.tail(Cut::After(lo), false), lo as f64, lo));
        }
        let half = |edge| match edge {
            START => Some(0),
            END => Some(2 * self.clock.width),
            Cut::After(t) => Some(2 * t + 1),
            _ => None,
        };
        let mut count = 0i128;
        for &(a, b) in &self.ranges {
            count += half(b)? - half(a)?;
        }
        if count == 0 {
            return None;
        }
        let mut index = random_below(count as u128, rng) as i128;
        for &(a, b) in &self.ranges {
            let start = half(a)?;
            let len = half(b)? - start;
            if index < len {
                let h = start + index;
                let raw = (h as f64 + 0.5) * 0.5;
                return Some((raw / self.clock.width as f64, raw, (h + 1) / 2));
            }
            index -= len;
        }
        None
    }

    pub fn complement(&self) -> Domain {
        let mut out = Vec::new();
        let mut prev = START;
        for &(a, b) in &self.ranges {
            if self.clock.cmp(prev, a).is_lt() {
                out.push((prev, a));
            }
            prev = b;
        }
        if self.clock.cmp(prev, END).is_lt() {
            out.push((prev, END));
        }
        ClockDomain {
            clock: self.clock,
            ranges: out,
        }
        .domain()
    }

    pub fn intersect(&self, other: &Domain) -> Domain {
        let ranks;
        let rhs = if let Some(d) = &other.1 {
            debug_assert_eq!(self.clock, d.clock);
            &d.ranges
        } else {
            ranks = other
                .0
                .iter()
                .map(|&(a, b)| (Cut::Probability(a), Cut::Probability(b)))
                .collect();
            &ranks
        };
        let (mut i, mut j) = (0, 0);
        let mut out = Vec::new();
        while i < self.ranges.len() && j < rhs.len() {
            let (a, b) = self.ranges[i];
            let (c, d) = rhs[j];
            let lo = if self.clock.cmp(a, c).is_lt() { c } else { a };
            let hi = if self.clock.cmp(b, d).is_gt() { d } else { b };
            if self.clock.cmp(lo, hi).is_lt() {
                out.push((lo, hi));
            }
            if self.clock.cmp(b, d).is_lt() {
                i += 1;
            } else {
                j += 1;
            }
        }
        ClockDomain {
            clock: self.clock,
            ranges: out,
        }
        .domain()
    }
}

/// Uniform integer in [0,n), including widths greater than 64 bits.
fn random_below(n: u128, rng: &mut Rng) -> u128 {
    if n == 1 {
        return 0;
    }
    let bits = u128::BITS - (n - 1).leading_zeros();
    loop {
        let x = if bits <= 64 {
            (rng.next_u64() >> (64 - bits)) as u128
        } else {
            ((rng.next_u64() >> (128 - bits)) as u128) << 64 | rng.next_u64() as u128
        };
        if x < n {
            return x;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampling_keeps_the_last_two_clock_bins_distinct() {
        // This width exceeds both the precision of a float and the range of u64.
        let width = (1_i128 << 67) + 3;
        let clock = Clock { width, sd: None };
        let tail = clock.region(BinOp::Ge, width - 1);
        let tail = tail.1.unwrap();
        let mut rng = Rng::new(27);
        let mut endpoints = 0;
        for _ in 0..3000 {
            let (_, _, tick) = tail.sample(&mut rng).unwrap();
            assert!(tick == width || tick == width - 1);
            endpoints += usize::from(tick == width);
            let (_, _, any) = clock.full_domain().sample(&mut rng).unwrap();
            assert!((0..=width).contains(&any));
        }
        // Two half-bins at the interior tick, one at the endpoint.
        assert!((900..1100).contains(&endpoints), "{endpoints}");
    }
}

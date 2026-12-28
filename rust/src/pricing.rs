//! Prices of ordinary and exotic options when the share price moves smoothly (Black-Scholes).
use crate::rng::Rng;

#[derive(Clone, Copy)]
pub struct Market { pub rate: f64, pub vol: f64 }

pub const MARKET: Market = Market { rate: 0.03, vol: 0.20 };

/// Chance that a standard normal draw is below x (Hart's method, as given by West, 2005).
pub fn normal_cdf(x: f64) -> f64 {
    let z = x.abs();
    let mut tail = 0.0;
    if z < 37.0 {
        let e = (-z * z / 2.0).exp();
        if z < 7.07106781186547 {
            let poly = |first: f64, rest: &[f64]| rest.iter().fold(first, |a, c| a * z + c);
            let a = poly(3.52624965998911e-02 * z + 0.700383064443688, &[6.37396220353165, 33.912866078383, 112.079291497871, 221.213596169931, 220.206867912376]);
            let b = poly(8.83883476483184e-02 * z + 1.75566716318264, &[16.064177579207, 86.7807322029461, 296.564248779674, 637.333633378831, 793.826512519948, 440.413735824752]);
            tail = e * a / b;
        } else {
            let b = [4.0, 3.0, 2.0, 1.0].iter().fold(z + 0.65, |b, c| z + c / b);
            tail = e / b / 2.506628274631;
        }
    }
    if x > 0.0 { 1.0 - tail } else { tail }
}

pub fn call(m: Market, s: f64, k: f64, t: f64) -> f64 {
    if t <= 0.0 { return (s - k).max(0.0); }
    let w = m.vol * t.sqrt();
    let d1 = ((s / k).ln() + (m.rate + m.vol * m.vol / 2.0) * t) / w;
    s * normal_cdf(d1) - k * (-m.rate * t).exp() * normal_cdf(d1 - w)
}
pub fn digital(m: Market, s: f64, k: f64, t: f64, pays: f64) -> f64 {
    let w = m.vol * t.sqrt();
    pays * (-m.rate * t).exp() * normal_cdf(((s / k).ln() + (m.rate - m.vol * m.vol / 2.0) * t) / w)
}
/// Dies if the price touches a barrier below (needs barrier < strike).
pub fn down_and_out(m: Market, s: f64, k: f64, h: f64, t: f64) -> f64 {
    if s <= h { return 0.0; }
    call(m, s, k, t) - (h / s).powf(2.0 * m.rate / (m.vol * m.vol) - 1.0) * call(m, h * h / s, k, t)
}
/// Dies if the price touches a barrier above (needs barrier > strike). Reiner and Rubinstein (1991).
pub fn up_and_out(m: Market, s: f64, k: f64, h: f64, t: f64) -> f64 {
    if s >= h { return 0.0; }
    if t <= 0.0 { return (s - k).max(0.0); }
    let w = m.vol * t.sqrt();
    let mu = m.rate / (m.vol * m.vol) - 0.5;
    let (shift, df) = ((1.0 + mu) * w, (-m.rate * t).exp());
    let (x1, x2) = ((s / k).ln() / w + shift, (s / h).ln() / w + shift);
    let (y1, y2) = ((h * h / (s * k)).ln() / w + shift, (h / s).ln() / w + shift);
    let p = (h / s).powf(2.0 * mu);
    let q = p * (h / s) * (h / s);
    let a = s * normal_cdf(x1) - k * df * normal_cdf(x1 - w);
    let b = s * normal_cdf(x2) - k * df * normal_cdf(x2 - w);
    let c = s * q * normal_cdf(-y1) - k * df * p * normal_cdf(-y1 + w);
    let d = s * q * normal_cdf(-y2) - k * df * p * normal_cdf(-y2 + w);
    (a - b + c - d).max(0.0)
}
/// Pays the last price minus the lowest price of the year.
pub fn lookback(m: Market, s: f64, t: f64) -> f64 {
    let w = m.vol * t.sqrt();
    let q = m.vol * m.vol / (2.0 * m.rate);
    let a = (m.rate + m.vol * m.vol / 2.0) * t / w;
    s * normal_cdf(a) - s * q * normal_cdf(-a) - s * (-m.rate * t).exp() * (normal_cdf(a - w) - q * normal_cdf(-a + 2.0 * m.rate * t.sqrt() / m.vol))
}
/// A call on the geometric average of n evenly spaced prices.
pub fn geometric_asian(m: Market, s: f64, k: f64, t: f64, n: usize) -> f64 {
    let n = n as f64;
    let mean = s.ln() + (m.rate - m.vol * m.vol / 2.0) * t * (n + 1.0) / (2.0 * n);
    let sd = m.vol * (t * (n + 1.0) * (2.0 * n + 1.0) / (6.0 * n * n)).sqrt();
    let d = (mean - k.ln()) / sd;
    (-m.rate * t).exp() * ((mean + sd * sd / 2.0).exp() * normal_cdf(d + sd) - k * normal_cdf(d))
}
/// A put that may be used on `dates` evenly spaced days. dates = 0 means any day.
pub fn bermudan_put(m: Market, s: f64, k: f64, t: f64, dates: usize) -> f64 {
    let n = 3120; // divides evenly into 1, 2, 4, 12 and 52 dates
    let dt = t / n as f64;
    let u = (m.vol * dt.sqrt()).exp();
    let up = ((m.rate * dt).exp() - 1.0 / u) / (u - 1.0 / u);
    let df = (-m.rate * dt).exp();
    let price: Vec<f64> = (0..=2 * n).map(|i| s * ((i as f64 - n as f64) * m.vol * dt.sqrt()).exp()).collect();
    let mut v: Vec<f64> = (0..=n).map(|j| (k - price[2 * j]).max(0.0)).collect();
    for i in (0..n).rev() {
        let may_use = dates == 0 || (i > 0 && i % (n / dates) == 0);
        for j in 0..=i {
            v[j] = df * (up * v[j + 1] + (1.0 - up) * v[j]);
            if may_use { v[j] = v[j].max(k - price[2 * j + n - i]); }
        }
    }
    v[0]
}

/// `error` is half the width of a 95% range.
#[derive(Clone, Copy)]
pub struct Estimate { pub value: f64, pub error: f64 }

#[derive(Clone, Copy, Default)]
pub struct Average { n: f64, sum: f64, squares: f64 }
impl Average {
    pub fn add(&mut self, x: f64) { self.n += 1.0; self.sum += x; self.squares += x * x; }
    pub fn mean(&self) -> f64 { self.sum / self.n }
    pub fn sd(&self) -> f64 { (self.squares / self.n - self.mean() * self.mean()).max(0.0).sqrt() }
    pub fn estimate(&self) -> Estimate { Estimate { value: self.mean(), error: 1.96 * self.sd() / self.n.sqrt() } }
}

/// Prices five options from the same simulated years: call, digital, down-and-out, up-and-out, lookback.
/// Between two steps, the exact odds of touching a barrier, and the exact spread of the minimum, are used.
pub fn simulate(m: Market, s: f64, k: f64, low: f64, high: f64, t: f64, paths: usize, seed: u64) -> [Estimate; 5] {
    let steps = 50;
    let dt = t / steps as f64;
    let var = m.vol * m.vol * dt;
    let drift = (m.rate - m.vol * m.vol / 2.0) * dt;
    let df = (-m.rate * t).exp();
    let (lo, hi) = ((low / s).ln(), (high / s).ln());
    let mut a = [Average::default(); 5];
    let mut g = Rng::new(seed);
    for _ in 0..paths {
        let (mut x, mut least, mut alive_low, mut alive_high) = (0.0f64, 0.0f64, 1.0, 1.0);
        for _ in 0..steps {
            let y = x + drift + var.sqrt() * g.normal();
            alive_low *= if x > lo && y > lo { 1.0 - (-2.0 * (x - lo) * (y - lo) / var).exp() } else { 0.0 };
            alive_high *= if x < hi && y < hi { 1.0 - (-2.0 * (hi - x) * (hi - y) / var).exp() } else { 0.0 };
            least = least.min((x + y - ((y - x) * (y - x) - 2.0 * var * (1.0 - g.uniform()).ln()).sqrt()) / 2.0);
            x = y;
        }
        let last = s * x.exp();
        let pay = df * (last - k).max(0.0);
        let digital = if last > k { 10.0 * df } else { 0.0 };
        for (a, v) in a.iter_mut().zip([pay, digital, pay * alive_low, pay * alive_high, df * (last - s * least.exp())]) { a.add(v); }
    }
    a.map(|a| a.estimate())
}

pub struct Asian { pub plain: Estimate, pub helped: Estimate }

/// A call on the plain average of n prices, which has no exact formula. The geometric average
/// does, and moves almost in step, so its known error corrects the estimate (a control variate).
pub fn asian(m: Market, s: f64, k: f64, t: f64, n: usize, paths: usize, seed: u64) -> Asian {
    let dt = t / n as f64;
    let (drift, step, df) = ((m.rate - m.vol * m.vol / 2.0) * dt, m.vol * dt.sqrt(), (-m.rate * t).exp());
    let known = geometric_asian(m, s, k, t, n);
    let (mut plain, mut helped) = (Average::default(), Average::default());
    let mut g = Rng::new(seed);
    for _ in 0..paths {
        let (mut x, mut sum, mut logs) = (s.ln(), 0.0, 0.0);
        for _ in 0..n {
            x += drift + step * g.normal();
            sum += x.exp();
            logs += x;
        }
        let pay = df * (sum / n as f64 - k).max(0.0);
        let twin = df * ((logs / n as f64).exp() - k).max(0.0);
        plain.add(pay);
        helped.add(pay - twin + known);
    }
    Asian { plain: plain.estimate(), helped: helped.estimate() }
}

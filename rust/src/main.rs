//! Exotic options: prices, and what happens to the seller and the buyer when prices jump.
mod pricing;
mod rng;
use pricing::*;
use rng::Rng;
use std::io::{self, Write};

const S: f64 = 100.0;
const K: f64 = 100.0;
const LOW: f64 = 90.0;
const HIGH: f64 = 120.0;
const YEAR: f64 = 1.0;
type Out<'a> = &'a mut dyn Write;

fn prices(f: Out, paths: usize) -> io::Result<()> {
    let m = MARKET;
    let x = simulate(m, S, K, LOW, HIGH, YEAR, paths, 1);
    let exact = [call(m, S, K, YEAR), digital(m, S, K, YEAR, 10.0), down_and_out(m, S, K, LOW, YEAR), up_and_out(m, S, K, HIGH, YEAR), lookback(m, S, YEAR)];
    let names = ["Ordinary call", "\"Digital, pays 10\"", "\"Down-and-out call, barrier 90\"", "\"Up-and-out call, barrier 120\"", "Lookback"];
    writeln!(f, "option,formula,simulated,error")?;
    for i in 0..5 { writeln!(f, "{},{:.6},{:.6},{:.6}", names[i], exact[i], x[i].value, x[i].error)?; }
    Ok(())
}
fn averages(f: Out, most: usize) -> io::Result<()> {
    writeln!(f, "paths,plain,plain_error,helped,helped_error")?;
    let mut n = 100;
    while n <= most {
        let a = asian(MARKET, S, K, YEAR, 252, n, 5);
        writeln!(f, "{n},{:.6},{:.6},{:.6},{:.6}", a.plain.value, a.plain.error, a.helped.value, a.helped.error)?;
        n *= 10;
    }
    Ok(())
}
fn exercise(f: Out, _: usize) -> io::Result<()> {
    writeln!(f, "dates,put")?;
    for d in [1, 2, 4, 12, 52, 0] { writeln!(f, "{d},{:.6}", bermudan_put(MARKET, S, K, YEAR, d))?; }
    Ok(())
}

#[derive(Clone, Copy, PartialEq)]
enum Kind { Call, UpOut }

/// A seller's year: collect the price, then hold delta shares and rebalance n times. In the smooth
/// market the model is right. In the jumpy one, prices have the same total volatility, but more than half
/// of the variance comes in sudden moves, about one a year.
fn hedge(g: &mut Rng, kind: Kind, jumpy: bool, n: usize) -> f64 {
    let m = MARKET;
    let (dt, jump_sd) = (YEAR / n as f64, 0.15f64);
    let (lambda, own) = if jumpy { (1.0, (m.vol * m.vol - jump_sd * jump_sd).sqrt()) } else { (0.0, m.vol) };
    let pull = lambda * ((jump_sd * jump_sd / 2.0).exp() - 1.0); // keeps the average return the same
    let value = |s, t| if kind == Kind::Call { call(m, s, K, t) } else { up_and_out(m, s, K, HIGH, t) };
    let grow = (m.rate * dt).exp();
    let (mut s, mut cash, mut shares, mut alive) = (S, value(S, YEAR), 0.0, true);
    for i in 0..n {
        let left = YEAR - i as f64 * dt;
        let bump = s * 1e-4;
        let want = if alive { (value(s + bump, left) - value(s - bump, left)) / (2.0 * bump) } else { 0.0 };
        cash -= (want - shares) * s;
        shares = want;
        let mut x = (m.rate - pull - own * own / 2.0) * dt + own * dt.sqrt() * g.normal();
        let touch = g.uniform();
        // Between two checks the price may have touched the barrier and come back.
        if kind == Kind::UpOut && alive {
            let a = (HIGH / s).ln();
            if x >= a || touch < (-2.0 * a * (a - x) / (own * own * dt)).exp() {
                // A smooth price can be sold at the barrier itself, so close the hedge there.
                alive = false;
                cash += shares * HIGH;
                shares = 0.0;
            }
        }
        let (arrives, size) = (g.uniform(), jump_sd * g.normal());
        if arrives < 1.0 - (-lambda * dt).exp() { x += size; }
        s *= x.exp();
        cash *= grow;
        if kind == Kind::UpOut && alive && s >= HIGH {
            alive = false; // jumped past it
            cash += shares * s;
            shares = 0.0;
        }
    }
    let owed = if alive { (s - K).max(0.0) } else { 0.0 };
    (cash + shares * s - owed) * (-m.rate * YEAR).exp()
}

struct Risk { mean: f64, sd: f64, bad: f64 }
fn hedging(kind: Kind, jumpy: bool, n: usize, years: usize, seed: u64) -> Risk {
    let mut g = Rng::new(seed);
    let mut a = Average::default();
    let mut all: Vec<f64> = (0..years).map(|_| hedge(&mut g, kind, jumpy, n)).collect();
    all.iter().for_each(|&p| a.add(p));
    all.sort_by(f64::total_cmp);
    Risk { mean: a.mean(), sd: a.sd(), bad: all[years / 100] }
}
fn hedges(f: Out, years: usize) -> io::Result<()> {
    writeln!(f, "option,market,rebalances,price,mean,sd,worst_1pct")?;
    for (kind, name, price) in [(Kind::Call, "Ordinary call", call(MARKET, S, K, YEAR)), (Kind::UpOut, "Up-and-out call", up_and_out(MARKET, S, K, HIGH, YEAR))] {
        for (jumpy, market) in [(false, "smooth"), (true, "jumps")] {
            for n in [12, 52, 252, 1008] {
                let r = hedging(kind, jumpy, n, years, 9);
                writeln!(f, "{name},{market},{n},{price:.6},{:.6},{:.6},{:.6}", r.mean, r.sd, r.bad)?;
            }
        }
    }
    Ok(())
}

/// An importer must buy dollars in a year. A dollar costs 100 now. Compare no cover, an ordinary call,
/// and a cheaper call that dies if the dollar ever reaches 120.
fn importer(f: Out, years: usize) -> io::Result<()> {
    writeln!(f, "year,cover,premium,average_cost,bad_year_cost,cover_survives")?;
    let m = MARKET;
    let (full, cheap) = (call(m, S, K, YEAR) * m.rate.exp(), up_and_out(m, S, K, HIGH, YEAR) * m.rate.exp());
    // An ordinary year; a quiet one with a sudden 50% rise in the dollar on a random day; a quiet year.
    for (name, vol, shock) in [("normal", 0.20, false), ("devaluation", 0.05, true), ("quiet", 0.05, false)] {
        let mut g = Rng::new(21);
        let mut cost = [vec![], vec![], vec![]];
        let mut alive_count = 0.0;
        for _ in 0..years {
            let n = 252;
            let day = g.below(n);
            let (mut x, mut alive) = (0.0f64, true);
            for j in 0..n {
                x += (m.rate - vol * vol / 2.0) / n as f64 + vol / (n as f64).sqrt() * g.normal();
                if shock && j == day { x += 1.5f64.ln(); }
                alive = alive && x < (HIGH / S).ln();
            }
            let s = S * x.exp();
            let paid = (s - K).max(0.0);
            cost[0].push(s);
            cost[1].push(s - paid + full);
            cost[2].push(s - if alive { paid } else { 0.0 } + cheap);
            alive_count += alive as u8 as f64;
        }
        for (c, (cover, premium, lives)) in [("none", 0.0, 0.0), ("ordinary call", full, 1.0), ("knock-out call", cheap, alive_count / years as f64)].into_iter().enumerate() {
            let mut a = Average::default();
            cost[c].iter().for_each(|&v| a.add(v));
            cost[c].sort_by(f64::total_cmp);
            writeln!(f, "{name},{cover},{premium:.6},{:.6},{:.6},{lives:.6}", a.mean(), cost[c][years * 95 / 100])?;
        }
    }
    Ok(())
}

type Job = (&'static str, fn(Out, usize) -> io::Result<()>, usize, usize);
const JOBS: [Job; 5] = [("prices", prices, 20_000, 4_000_000), ("averages", averages, 1_000, 1_000_000), ("exercise", exercise, 0, 0), ("hedges", hedges, 100, 20_000), ("importer", importer, 500, 100_000)];

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["check"] => JOBS.iter().try_for_each(|(_, job, small, _)| job(&mut io::stdout().lock(), *small)),
        ["run", dir] => JOBS.iter().try_for_each(|(name, job, _, full)| job(&mut std::fs::File::create(format!("{dir}/{name}.csv"))?, *full)),
        _ => { eprintln!("usage: check | run DIR"); std::process::exit(1) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn near(exact: f64, e: Estimate) -> bool { (exact - e.value).abs() < 2.0 * e.error }

    #[test]
    fn normal_distribution_matches_known_values() {
        for (x, p) in [(0.0, 0.5), (1.0, 0.841344746068543), (1.96, 0.975002104851780), (-3.0, 0.001349898031630)] {
            assert!((normal_cdf(x) - p).abs() < 1e-14);
        }
    }
    #[test]
    fn formulas_match_simulation() {
        let (m, x) = (MARKET, simulate(MARKET, S, K, LOW, HIGH, YEAR, 400_000, 3));
        let exact = [call(m, S, K, 1.0), digital(m, S, K, 1.0, 10.0), down_and_out(m, S, K, LOW, 1.0), up_and_out(m, S, K, HIGH, 1.0), lookback(m, S, 1.0)];
        assert!(exact.iter().zip(x).all(|(&p, e)| near(p, e)));
    }
    #[test]
    fn more_exercise_dates_never_lower_the_price() {
        let v = [1, 2, 4, 12, 52, 0].map(|d| bermudan_put(MARKET, S, K, 1.0, d));
        assert!(v.windows(2).all(|w| w[1] > w[0]));
        assert!((v[0] - (call(MARKET, S, K, 1.0) - S + K * (-MARKET.rate).exp())).abs() < 0.002);
    }
    #[test]
    fn control_variate_is_sharper() {
        let a = asian(MARKET, S, K, 1.0, 12, 100_000, 4);
        assert!(near(a.helped.value, a.plain) && a.helped.error * 10.0 < a.plain.error);
    }
    #[test]
    fn frequent_hedging_works_in_a_smooth_market() {
        let (rough, fine) = (hedging(Kind::Call, false, 52, 4_000, 2), hedging(Kind::Call, false, 208, 4_000, 2));
        assert!((rough.sd / fine.sd - 2.0).abs() < 0.2);
        assert!(hedging(Kind::UpOut, false, 1008, 4_000, 2).mean.abs() < 0.05);
    }
}

// Prices of ordinary and exotic options when the share price moves smoothly (Black-Scholes).
#pragma once
#include "rng.hpp"
#include <algorithm>
#include <cmath>
#include <vector>

struct Market { double rate = 0.03, vol = 0.20; };

// Chance that a standard normal draw is below x (Hart's method, as given by West, 2005).
// Written out because Rust's standard library has no equivalent.
inline double normal_cdf(double x) {
    const double z = std::abs(x);
    double tail = 0;
    if (z < 37) {
        const double e = std::exp(-z * z / 2);
        if (z < 7.07106781186547) {
            double a = 3.52624965998911e-02 * z + 0.700383064443688;
            for (double c : {6.37396220353165, 33.912866078383, 112.079291497871, 221.213596169931, 220.206867912376}) a = a * z + c;
            double b = 8.83883476483184e-02 * z + 1.75566716318264;
            for (double c : {16.064177579207, 86.7807322029461, 296.564248779674, 637.333633378831, 793.826512519948, 440.413735824752}) b = b * z + c;
            tail = e * a / b;
        } else {
            double b = z + 0.65;
            for (double c : {4.0, 3.0, 2.0, 1.0}) b = z + c / b;
            tail = e / b / 2.506628274631;
        }
    }
    return x > 0 ? 1 - tail : tail;
}

inline double call(const Market& m, double s, double k, double t) {
    if (t <= 0) return std::max(s - k, 0.0);
    const double w = m.vol * std::sqrt(t), d1 = (std::log(s / k) + (m.rate + m.vol * m.vol / 2) * t) / w;
    return s * normal_cdf(d1) - k * std::exp(-m.rate * t) * normal_cdf(d1 - w);
}
inline double digital(const Market& m, double s, double k, double t, double pays) {
    const double w = m.vol * std::sqrt(t);
    return pays * std::exp(-m.rate * t) * normal_cdf((std::log(s / k) + (m.rate - m.vol * m.vol / 2) * t) / w);
}
// Dies if the price touches a barrier below (needs barrier < strike).
inline double down_and_out(const Market& m, double s, double k, double h, double t) {
    if (s <= h) return 0;
    return call(m, s, k, t) - std::pow(h / s, 2 * m.rate / (m.vol * m.vol) - 1) * call(m, h * h / s, k, t);
}
// Dies if the price touches a barrier above (needs barrier > strike). Reiner and Rubinstein (1991).
inline double up_and_out(const Market& m, double s, double k, double h, double t) {
    if (s >= h) return 0;
    if (t <= 0) return std::max(s - k, 0.0);
    const double w = m.vol * std::sqrt(t), mu = m.rate / (m.vol * m.vol) - 0.5, shift = (1 + mu) * w, df = std::exp(-m.rate * t);
    const double x1 = std::log(s / k) / w + shift, x2 = std::log(s / h) / w + shift;
    const double y1 = std::log(h * h / (s * k)) / w + shift, y2 = std::log(h / s) / w + shift;
    const double p = std::pow(h / s, 2 * mu), q = p * (h / s) * (h / s);
    const double a = s * normal_cdf(x1) - k * df * normal_cdf(x1 - w), b = s * normal_cdf(x2) - k * df * normal_cdf(x2 - w);
    const double c = s * q * normal_cdf(-y1) - k * df * p * normal_cdf(-y1 + w), d = s * q * normal_cdf(-y2) - k * df * p * normal_cdf(-y2 + w);
    return std::max(a - b + c - d, 0.0);
}
// Pays the last price minus the lowest price of the year.
inline double lookback(const Market& m, double s, double t) {
    const double w = m.vol * std::sqrt(t), q = m.vol * m.vol / (2 * m.rate), a = (m.rate + m.vol * m.vol / 2) * t / w;
    return s * normal_cdf(a) - s * q * normal_cdf(-a) - s * std::exp(-m.rate * t) * (normal_cdf(a - w) - q * normal_cdf(-a + 2 * m.rate * std::sqrt(t) / m.vol));
}
// A call on the geometric average of n evenly spaced prices.
inline double geometric_asian(const Market& m, double s, double k, double t, int n) {
    const double mean = std::log(s) + (m.rate - m.vol * m.vol / 2) * t * (n + 1) / (2.0 * n);
    const double sd = m.vol * std::sqrt(t * (n + 1) * (2.0 * n + 1) / (6.0 * n * n)), d = (mean - std::log(k)) / sd;
    return std::exp(-m.rate * t) * (std::exp(mean + sd * sd / 2) * normal_cdf(d + sd) - k * normal_cdf(d));
}
// A put that may be used on `dates` evenly spaced days. dates = 0 means any day.
inline double bermudan_put(const Market& m, double s, double k, double t, int dates) {
    const int n = 3120; // divides evenly into 1, 2, 4, 12 and 52 dates
    const double dt = t / n, u = std::exp(m.vol * std::sqrt(dt)), up = (std::exp(m.rate * dt) - 1 / u) / (u - 1 / u), df = std::exp(-m.rate * dt);
    std::vector<double> price(2 * n + 1), v(n + 1);
    for (int i = 0; i <= 2 * n; ++i) price[i] = s * std::exp((i - n) * m.vol * std::sqrt(dt));
    for (int j = 0; j <= n; ++j) v[j] = std::max(k - price[2 * j], 0.0);
    for (int i = n - 1; i >= 0; --i) {
        const bool may_use = dates == 0 || (i > 0 && i % (n / dates) == 0);
        for (int j = 0; j <= i; ++j) {
            v[j] = df * (up * v[j + 1] + (1 - up) * v[j]);
            if (may_use) v[j] = std::max(v[j], k - price[2 * j - i + n]);
        }
    }
    return v[0];
}

struct Estimate { double value, error; }; // error is half the width of a 95% range
struct Average {
    double n = 0, sum = 0, squares = 0;
    void add(double x) { ++n; sum += x; squares += x * x; }
    double mean() const { return sum / n; }
    double sd() const { return std::sqrt(std::max(squares / n - mean() * mean(), 0.0)); }
    Estimate estimate() const { return {mean(), 1.96 * sd() / std::sqrt(n)}; }
};

struct Simulated { Estimate call, digital, down_out, up_out, lookback; };

// Prices five options from the same simulated years. Between two steps, the exact odds of
// touching a barrier, and the exact spread of the minimum, are used, so few steps are enough.
inline Simulated simulate(const Market& m, double s, double k, double low, double high, double t, int paths, std::uint64_t seed) {
    const int steps = 50;
    const double dt = t / steps, var = m.vol * m.vol * dt, drift = (m.rate - m.vol * m.vol / 2) * dt, df = std::exp(-m.rate * t);
    const double lo = std::log(low / s), hi = std::log(high / s);
    Average a[5];
    Rng g(seed);
    for (int i = 0; i < paths; ++i) {
        double x = 0, least = 0, alive_low = 1, alive_high = 1;
        for (int j = 0; j < steps; ++j) {
            const double y = x + drift + std::sqrt(var) * g.normal();
            alive_low *= x > lo && y > lo ? 1 - std::exp(-2 * (x - lo) * (y - lo) / var) : 0;
            alive_high *= x < hi && y < hi ? 1 - std::exp(-2 * (hi - x) * (hi - y) / var) : 0;
            least = std::min(least, (x + y - std::sqrt((y - x) * (y - x) - 2 * var * std::log(1 - g.uniform()))) / 2);
            x = y;
        }
        const double last = s * std::exp(x), pay = df * std::max(last - k, 0.0);
        a[0].add(pay);
        a[1].add(last > k ? 10 * df : 0);
        a[2].add(pay * alive_low);
        a[3].add(pay * alive_high);
        a[4].add(df * (last - s * std::exp(least)));
    }
    return {a[0].estimate(), a[1].estimate(), a[2].estimate(), a[3].estimate(), a[4].estimate()};
}

struct Asian { Estimate plain, helped; };

// A call on the plain average of n prices, which has no exact formula. The geometric average
// does, and moves almost in step, so its known error corrects the estimate (a control variate).
inline Asian asian(const Market& m, double s, double k, double t, int n, int paths, std::uint64_t seed) {
    const double dt = t / n, drift = (m.rate - m.vol * m.vol / 2) * dt, step = m.vol * std::sqrt(dt), df = std::exp(-m.rate * t);
    const double known = geometric_asian(m, s, k, t, n);
    Average plain, helped;
    Rng g(seed);
    for (int i = 0; i < paths; ++i) {
        double x = std::log(s), sum = 0, logs = 0;
        for (int j = 0; j < n; ++j) { x += drift + step * g.normal(); sum += std::exp(x); logs += x; }
        const double pay = df * std::max(sum / n - k, 0.0), twin = df * std::max(std::exp(logs / n) - k, 0.0);
        plain.add(pay);
        helped.add(pay - twin + known);
    }
    return {plain.estimate(), helped.estimate()};
}

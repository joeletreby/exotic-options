#include "pricing.hpp"
#include <cstdio>
#include <string>

constexpr double S = 100, K = 100, LOW = 90, HIGH = 120, YEAR = 1;

static void prices(std::FILE* f, int paths) {
    const Market m;
    const Simulated x = simulate(m, S, K, LOW, HIGH, YEAR, paths, 1);
    std::fprintf(f, "option,formula,simulated,error\n");
    auto row = [&](const char* name, double exact, Estimate e) { std::fprintf(f, "%s,%.6f,%.6f,%.6f\n", name, exact, e.value, e.error); };
    row("Ordinary call", call(m, S, K, YEAR), x.call);
    row("\"Digital, pays 10\"", digital(m, S, K, YEAR, 10), x.digital);
    row("\"Down-and-out call, barrier 90\"", down_and_out(m, S, K, LOW, YEAR), x.down_out);
    row("\"Up-and-out call, barrier 120\"", up_and_out(m, S, K, HIGH, YEAR), x.up_out);
    row("Lookback", lookback(m, S, YEAR), x.lookback);
}
static void averages(std::FILE* f, int most) {
    std::fprintf(f, "paths,plain,plain_error,helped,helped_error\n");
    for (int n = 100; n <= most; n *= 10) {
        const Asian a = asian(Market{}, S, K, YEAR, 252, n, 5);
        std::fprintf(f, "%d,%.6f,%.6f,%.6f,%.6f\n", n, a.plain.value, a.plain.error, a.helped.value, a.helped.error);
    }
}
static void exercise(std::FILE* f, int) {
    std::fprintf(f, "dates,put\n");
    for (int d : {1, 2, 4, 12, 52, 0}) std::fprintf(f, "%d,%.6f\n", d, bermudan_put(Market{}, S, K, YEAR, d));
}

// A seller's year: collect the price, then hold delta shares and rebalance n times. In the smooth
// market the model is right. In the jumpy one, prices have the same total volatility, but more than half
// of the variance comes in sudden moves, about one a year.
enum Kind { CALL, UP_OUT };

static double hedge(Rng& g, Kind kind, bool jumpy, int n) {
    const Market m;
    const double dt = YEAR / n, jump_sd = 0.15, lambda = jumpy ? 1 : 0, own = jumpy ? std::sqrt(m.vol * m.vol - jump_sd * jump_sd) : m.vol;
    const double pull = lambda * (std::exp(jump_sd * jump_sd / 2) - 1); // keeps the average return the same
    auto value = [&](double s, double t) { return kind == CALL ? call(m, s, K, t) : up_and_out(m, s, K, HIGH, t); };
    const double grow = std::exp(m.rate * dt);
    double s = S, cash = value(S, YEAR), shares = 0;
    bool alive = true;
    for (int i = 0; i < n; ++i) {
        const double left = YEAR - i * dt, bump = s * 1e-4;
        const double want = alive ? (value(s + bump, left) - value(s - bump, left)) / (2 * bump) : 0;
        cash -= (want - shares) * s;
        shares = want;
        double x = (m.rate - pull - own * own / 2) * dt + own * std::sqrt(dt) * g.normal();
        const double touch = g.uniform();
        // Between two checks the price may have touched the barrier and come back.
        if (kind == UP_OUT && alive) {
            const double a = std::log(HIGH / s);
            if (x >= a || touch < std::exp(-2 * a * (a - x) / (own * own * dt))) {
                // A smooth price can be sold at the barrier itself, so close the hedge there.
                alive = false;
                cash += shares * HIGH;
                shares = 0;
            }
        }
        const double arrives = g.uniform(), size = jump_sd * g.normal();
        if (arrives < 1 - std::exp(-lambda * dt)) x += size;
        s *= std::exp(x);
        cash *= grow;
        if (kind == UP_OUT && alive && s >= HIGH) { alive = false; cash += shares * s; shares = 0; } // jumped past it
    }
    const double owed = alive ? std::max(s - K, 0.0) : 0;
    return (cash + shares * s - owed) * std::exp(-m.rate * YEAR);
}
struct Risk { double mean, sd, bad; };
static Risk hedging(Kind kind, bool jumpy, int n, int years, std::uint64_t seed) {
    Rng g(seed);
    Average a;
    std::vector<double> all;
    for (int i = 0; i < years; ++i) { const double p = hedge(g, kind, jumpy, n); a.add(p); all.push_back(p); }
    std::sort(all.begin(), all.end());
    return {a.mean(), a.sd(), all[std::size_t(years) / 100]};
}
static void hedges(std::FILE* f, int years) {
    std::fprintf(f, "option,market,rebalances,price,mean,sd,worst_1pct\n");
    for (Kind k : {CALL, UP_OUT}) for (bool jumpy : {false, true}) for (int n : {12, 52, 252, 1008}) {
        const Risk r = hedging(k, jumpy, n, years, 9);
        const double price = k == CALL ? call(Market{}, S, K, YEAR) : up_and_out(Market{}, S, K, HIGH, YEAR);
        std::fprintf(f, "%s,%s,%d,%.6f,%.6f,%.6f,%.6f\n", k == CALL ? "Ordinary call" : "Up-and-out call", jumpy ? "jumps" : "smooth", n, price, r.mean, r.sd, r.bad);
    }
}

// An importer must buy dollars in a year. A dollar costs 100 now. Compare no cover, an ordinary call,
// and a cheaper call that dies if the dollar ever reaches 120.
static void importer(std::FILE* f, int years) {
    std::fprintf(f, "year,cover,premium,average_cost,bad_year_cost,cover_survives\n");
    const Market m;
    const double full = call(m, S, K, YEAR) * std::exp(m.rate), cheap = up_and_out(m, S, K, HIGH, YEAR) * std::exp(m.rate);
    for (int kind = 0; kind < 3; ++kind) {
        Rng g(21);
        std::vector<double> cost[3];
        double alive_count = 0;
        for (int i = 0; i < years; ++i) {
            // 0: ordinary year. 1: quiet, then a sudden 50% rise in the dollar on a random day. 2: a quiet year.
            const double vol = kind == 0 ? 0.20 : 0.05;
            const int n = 252, day = int(g.below(n));
            double x = 0;
            bool alive = true;
            for (int j = 0; j < n; ++j) {
                x += (m.rate - vol * vol / 2) / n + vol / std::sqrt(double(n)) * g.normal();
                if (kind == 1 && j == day) x += std::log(1.5);
                alive = alive && x < std::log(HIGH / S);
            }
            const double s = S * std::exp(x), paid = std::max(s - K, 0.0);
            cost[0].push_back(s);
            cost[1].push_back(s - paid + full);
            cost[2].push_back(s - (alive ? paid : 0) + cheap);
            alive_count += alive;
        }
        const char* names[] = {"normal", "devaluation", "quiet"};
        const char* covers[] = {"none", "ordinary call", "knock-out call"};
        const double premium[] = {0, full, cheap};
        for (int c = 0; c < 3; ++c) {
            Average a;
            for (double v : cost[c]) a.add(v);
            std::sort(cost[c].begin(), cost[c].end());
            std::fprintf(f, "%s,%s,%.6f,%.6f,%.6f,%.6f\n", names[kind], covers[c], premium[c], a.mean(), cost[c][std::size_t(years) * 95 / 100], c == 2 ? alive_count / years : double(c));
        }
    }
}

static int test() {
    int bad = 0;
    auto check = [&](bool ok, const char* what) { std::printf("%s %s\n", ok ? "ok " : "BAD", what); bad += !ok; };
    double worst = 0;
    for (double x = -8; x <= 8; x += 0.01) worst = std::max(worst, std::abs(normal_cdf(x) - 0.5 * std::erfc(-x / std::sqrt(2.0))));
    check(worst < 1e-13, "the normal distribution matches the C++ library");
    const Market m;
    const Simulated x = simulate(m, S, K, LOW, HIGH, YEAR, 400000, 3);
    auto near = [](double exact, Estimate e) { return std::abs(exact - e.value) < 2 * e.error; };
    check(near(call(m, S, K, 1), x.call) && near(digital(m, S, K, 1, 10), x.digital), "call and digital formulas match simulation");
    check(near(down_and_out(m, S, K, LOW, 1), x.down_out) && near(up_and_out(m, S, K, HIGH, 1), x.up_out), "both barrier formulas match simulation");
    check(near(lookback(m, S, 1), x.lookback), "the lookback formula matches simulation");
    check(std::abs(up_and_out(m, S, K, 1e6, 1) - call(m, S, K, 1)) < 1e-9 && up_and_out(m, HIGH, K, HIGH, 1) == 0, "a far barrier changes nothing, and at the barrier the option is dead");
    const double put = call(m, S, K, 1) - S + K * std::exp(-m.rate);
    check(std::abs(bermudan_put(m, S, K, 1, 1) - put) < 0.002, "one exercise date is an ordinary put");
    double last = 0;
    bool rising = true;
    for (int d : {1, 2, 4, 12, 52, 0}) { const double v = bermudan_put(m, S, K, 1, d); rising &= v > last; last = v; }
    check(rising, "more exercise dates never lower the price");
    const Asian a = asian(m, S, K, 1, 12, 100000, 4);
    check(std::abs(a.plain.value - a.helped.value) < 2 * a.plain.error && a.helped.error * 10 < a.plain.error, "the control variate agrees and is over ten times sharper");
    const Risk rough = hedging(CALL, false, 52, 4000, 2), fine = hedging(CALL, false, 208, 4000, 2);
    check(std::abs(rough.sd / fine.sd - 2) < 0.2, "hedging four times as often halves the error in a smooth market");
    check(std::abs(hedging(UP_OUT, false, 1008, 4000, 2).mean) < 0.05, "in a smooth market the knock-out's price covers its hedge");
    return bad;
}

int main(int argc, char** argv) {
    const std::string cmd = argc > 1 ? argv[1] : "";
    if (cmd == "test") return test();
    struct { const char* name; void (*fn)(std::FILE*, int); int small, full; } jobs[] = {
        {"prices", prices, 20000, 4000000}, {"averages", averages, 1000, 1000000}, {"exercise", exercise, 0, 0}, {"hedges", hedges, 100, 20000}, {"importer", importer, 500, 100000}};
    if (cmd == "check") {
        for (auto& j : jobs) j.fn(stdout, j.small);
        return 0;
    }
    if (cmd == "run" && argc > 2) {
        for (auto& j : jobs) {
            std::FILE* f = std::fopen((std::string(argv[2]) + "/" + j.name + ".csv").c_str(), "w");
            if (!f) return std::puts("cannot write results"), 1;
            j.fn(f, j.full);
            std::fclose(f);
        }
        return 0;
    }
    return std::puts("usage: test | check | run DIR"), 1;
}

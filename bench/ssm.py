#!/usr/bin/env python3
"""The state-space model of what the object render costs: ssm.py <trace.csv> [--against <trace.csv>]

The trace is `lsa-bench --trace` of an object scenario built with the cargo feature `probe`: a row
a mix cycle.

The renderer is taken as a dynamic system:
  inputs   u[k]  what cycle k is fed: the program's segment (bed channels and objects that carry
                 signal, how many of the objects move, their commit period, the LFE)
  state    x[k]  what the stages work on in cycle k, as `lsa_core::probe` counts it: tiles,
                 object-tiles seen / written to a delay line / encoded / with new gains, scene
                 channels that carry signal, gain terms, forward transforms, filter pairs, inverse
                 transforms, window samples moved. The state follows the inputs with the
                 renderer's own dynamics (an object that stops is encoded on until its delay line
                 has run silent; a design that changes over renders two sets).
  outputs  y[k]  per stage, the cycles and the instructions it took.
The model: y_s[k] = c_s[k] . phi_s(x[k]) + v[k], with the coefficients c_s a random walk
(c_s[k+1] = c_s[k] + w[k]): what a unit of state costs, allowed to drift with the core's clock and
caches instead of being forced constant. It is estimated per stage and counter by least squares
(the start) and then a Kalman filter over the cycles, which also gives each cycle's innovation:
a cycle whose cost the state does not explain stands out (debugging), and a coefficient that moves
during the run shows as a drift, not as noise.

It prints: the state's trajectory per segment and how long it takes to settle after the inputs
change; per stage the coefficients (cost per unit of state) with their uncertainty and how much of
the stage's cost the model explains; the cost of chosen states split by stage; what one more unit
of each state costs in all; the cycles the model does not explain. With --against, the same for a
second trace (another build) side by side.

Every figure is per mix cycle as traced (the header says how many frames that is). The probe's
own marks (two system calls each) are inside the stage they end: the constant terms hold them,
and the totals to quote are a trace's of the build without `probe`.
"""
import csv
import math
import sys

STAGES = ["host", "encode", "turn", "input", "matrix", "fir_in", "fir_out", "output", "rest", "host_out"]
# What each stage's cost is taken to be linear in (besides a constant).
REGRESSORS = {
    "host": ["controls"],
    "encode": ["obj_seen", "obj_ring", "obj_live", "obj_moved", "obj_turned", "gathered", "controls"],
    "turn": ["tiles"],
    "input": ["inputs"],
    "matrix": ["terms"],
    "fir_in": ["forward", "window_samples"],
    "fir_out": ["pairs", "inverse"],
    "output": [],
    "rest": ["sets"],
    "host_out": [],
}
COUNTERS = ["cycles", "instructions"]


def load(path):
    rows = []
    with open(path, newline="") as f:
        for r in csv.DictReader(f):
            rows.append({k: float(v) for k, v in r.items()})
    if not rows or "encode_cycles" not in rows[0]:
        sys.exit(f"{path}: not a trace of a build with the feature `probe` (no stage columns)")
    # A cycle in which the kernel took a counter away for a while is not a measurement.
    counted = [r for r in rows if r.get("counted", 1.0)]
    return counted, len(rows)


def solve(a, b):
    """Gaussian elimination with partial pivoting: a x = b (a is n x n, b a vector)."""
    n = len(b)
    m = [row[:] + [b[i]] for i, row in enumerate(a)]
    for c in range(n):
        p = max(range(c, n), key=lambda r: abs(m[r][c]))
        if abs(m[p][c]) < 1e-12:
            return None
        m[c], m[p] = m[p], m[c]
        for r in range(c + 1, n):
            f = m[r][c] / m[c][c]
            if f:
                for k in range(c, n + 1):
                    m[r][k] -= f * m[c][k]
    x = [0.0] * n
    for c in range(n - 1, -1, -1):
        x[c] = (m[c][n] - sum(m[c][k] * x[k] for k in range(c + 1, n))) / m[c][c]
    return x


def identifiable(names, cols, n):
    """The regressors that vary and are not a combination of those before them (Gram-Schmidt)."""
    kept, basis = [], []
    for name, col in zip(names, cols):
        v = col[:]
        if name != "1":
            mean = sum(v) / n
            v = [x - mean for x in v]
        for b in basis:
            d = sum(x * y for x, y in zip(v, b))
            v = [x - d * y for x, y in zip(v, b)]
        norm = math.sqrt(sum(x * x for x in v))
        scale = math.sqrt(sum(x * x for x in col)) or 1.0
        if norm > 1e-6 * scale:
            kept.append(name)
            basis.append([x / norm for x in v])
    return kept


class Fit:
    """One stage and counter: least squares, then the Kalman filter over the cycles."""

    def __init__(self, rows, stage, counter):
        n = len(rows)
        self.stage, self.counter = stage, counter
        y = [r[f"{stage}_{counter}"] for r in rows]
        names = ["1"] + REGRESSORS[stage]
        cols = [[1.0] * n] + [[r[f"n_{name}"] for r in rows] for name in REGRESSORS[stage]]
        self.dropped = [x for x in names if x not in identifiable(names, cols, n)]
        self.names = [x for x in names if x not in self.dropped]
        phi = [[1.0 if name == "1" else r[f"n_{name}"] for name in self.names] for r in rows]
        p = len(self.names)
        # least squares
        a = [[sum(row[i] * row[j] for row in phi) for j in range(p)] for i in range(p)]
        b = [sum(row[i] * yy for row, yy in zip(phi, y)) for i in range(p)]
        theta = solve(a, b) or [0.0] * p
        res = [yy - sum(t * v for t, v in zip(theta, row)) for row, yy in zip(phi, y)]
        mean = sum(y) / n
        ss_tot = sum((yy - mean) ** 2 for yy in y)
        ss_res = sum(e * e for e in res)
        self.mean = mean
        self.r2 = 1.0 - ss_res / ss_tot if ss_tot > 0 else 1.0
        self.sigma = math.sqrt(ss_res / max(1, n - p))
        self.ols = theta
        # The Kalman filter: the coefficients a random walk. Observation noise from the least
        # squares residual; process noise small against each coefficient (it may move a
        # thousandth of itself a cycle).
        r_var = max(self.sigma ** 2, 1e-9)
        q = [(1e-3 * abs(t)) ** 2 + 1e-12 for t in theta]
        cov = [[(1e3 * (abs(theta[i]) + 1.0)) ** 2 if i == j else 0.0 for j in range(p)] for i in range(p)]
        th = theta[:]
        self.innov = []
        lo, hi = th[:], th[:]
        for row, yy in zip(phi, y):
            for i in range(p):
                cov[i][i] += q[i]
            ph = [sum(cov[i][j] * row[j] for j in range(p)) for i in range(p)]
            s = sum(row[i] * ph[i] for i in range(p)) + r_var
            e = yy - sum(t * v for t, v in zip(th, row))
            self.innov.append(e / math.sqrt(s))
            gain = [v / s for v in ph]
            th = [t + g * e for t, g in zip(th, gain)]
            cov = [[cov[i][j] - gain[i] * ph[j] for j in range(p)] for i in range(p)]
            lo = [min(a_, b_) for a_, b_ in zip(lo, th)]
            hi = [max(a_, b_) for a_, b_ in zip(hi, th)]
        self.theta = th
        self.se = [math.sqrt(max(cov[i][i], 0.0)) for i in range(p)]
        self.drift = [(h - l) for l, h in zip(lo, hi)]
        self.phi = phi

    def coef(self, name):
        return self.theta[self.names.index(name)] if name in self.names else 0.0

    def predict(self, row):
        return sum(self.coef(name) * (1.0 if name == "1" else row[f"n_{name}"]) for name in self.names)


def segments(rows):
    """[(seg index, first row, rows)] in the trace's order."""
    out = []
    for i, r in enumerate(rows):
        if not out or out[-1][0] != int(r["seg"]):
            out.append([int(r["seg"]), i, []])
        out[-1][2].append(r)
    return out


def label(r):
    return f"{int(r['bed'])} bed {int(r['obj']):2d} obj {int(r['moving']):2d} moving /{int(r['period']):4d}{' lfe' if r['lfe'] else '    '}"


def report(path):
    rows, traced = load(path)
    n = len(rows)
    frames = int(rows[0]["frames"])
    print(f"\n=== {path}: {n} cycles of {frames} frames (of {traced} traced: the others were not counted whole) ===")
    segs = segments(rows)
    states = ["tiles", "obj_seen", "obj_ring", "obj_live", "obj_moved", "obj_turned", "controls", "inputs", "terms", "forward", "pairs", "inverse", "sets", "window_samples"]

    print("\nThe state per segment (means over its cycles once settled) and how many cycles it took to settle")
    print(f"{'seg':>3} {'inputs':<34}" + "".join(f"{s[:10]:>11}" for s in states) + f"{'settles':>9}")
    for seg, _first, rs in segs:
        tail = rs[len(rs) // 2:]
        means = [sum(r[f"n_{s}"] for r in tail) / len(tail) for s in states]
        # settled: the first cycle from which every state stays within 2 % (or 1) of its settled mean
        settle = 0
        for i, r in enumerate(rs):
            if any(abs(r[f"n_{s}"] - m) > max(1.0, 0.02 * abs(m)) for s, m in zip(states, means) if s != "controls"):
                settle = i + 1
        print(f"{seg:>3} {label(rs[0]):<34}" + "".join(f"{m:>11.0f}" for m in means) + f"{settle:>9}")

    fits = {(s, c): Fit(rows, s, c) for s in STAGES for c in COUNTERS}
    print("\nWhat a unit of state costs, per stage (Kalman estimate at the trace's end, +- its standard error; drift: how far")
    print("the estimate moved during the run; explained: the share of the stage's variance the state accounts for)")
    for s in STAGES:
        fc, fi = fits[(s, "cycles")], fits[(s, "instructions")]
        if fc.mean < 1 and fi.mean < 1:
            continue
        print(f"  {s}: mean {fc.mean:,.0f} cycles, {fi.mean:,.0f} instructions a cycle; explained {100 * fc.r2:.1f} % / {100 * fi.r2:.1f} %; residual {fc.sigma:,.0f} / {fi.sigma:,.0f}")
        for name in fc.names:
            i, j = fc.names.index(name), fi.names.index(name) if name in fi.names else None
            ins = f"{fi.theta[j]:>12,.1f} +- {fi.se[j]:<9,.1f}" if j is not None else " " * 25
            print(f"      {name if name != '1' else 'constant':<16}{fc.theta[i]:>12,.1f} +- {fc.se[i]:<9,.1f} drift {fc.drift[i]:>9,.1f} cycles;{ins} instructions")
        if fc.dropped:
            print(f"      (not identifiable in this trace: {', '.join(fc.dropped)})")

    print("\nThe cost of each segment's settled state by stage, thousands of cycles a cycle (the model's; measured in brackets)")
    shown = [s for s in STAGES if fits[(s, "cycles")].mean >= 1]
    print(f"{'seg':>3} {'inputs':<34}" + "".join(f"{s:>16}" for s in shown) + f"{'all stages':>18}")
    for seg, _first, rs in segs:
        tail = rs[len(rs) // 2:]
        line, total_m, total_y = "", 0.0, 0.0
        for s in shown:
            f = fits[(s, "cycles")]
            m = sum(f.predict(r) for r in tail) / len(tail)
            y = sum(r[f"{s}_cycles"] for r in tail) / len(tail)
            total_m += m
            total_y += y
            line += f"{m / 1e3:>8.0f} ({y / 1e3:>5.0f})"
        print(f"{seg:>3} {label(rs[0]):<34}{line}{total_m / 1e3:>9.0f} ({total_y / 1e3:>6.0f})")

    print("\nThe share of each stage in all cycles of the trace, and its instructions per cycle (thousands)")
    total = sum(fits[(s, "cycles")].mean for s in STAGES)
    for s in shown:
        fc, fi = fits[(s, "cycles")], fits[(s, "instructions")]
        print(f"  {s:<10}{100 * fc.mean / total:>6.1f} %  {fc.mean / 1e3:>8.0f} cycles  {fi.mean / 1e3:>8.0f} instructions  {fc.mean / max(fi.mean, 1):>5.2f} cycles an instruction")

    print("\nCycles the state does not explain (an innovation beyond 5 standard deviations, at most 12 shown per stage)")
    any_out = False
    for s in shown:
        f = fits[(s, "cycles")]
        out = [(abs(e), i) for i, e in enumerate(f.innov) if abs(e) > 5 and i > 20]
        if out:
            any_out = True
            first_of = {first for _seg, first, _rs in segs}
            starts = sum(1 for _e, i in out if any(0 <= i - st < 3 for st in first_of))
            worst = ", ".join(f"cycle {i} ({e:.0f} sd, {label(rows[i]).strip()})" for e, i in sorted(out, reverse=True)[:3])
            print(f"  {s}: {len(out)} cycles, {starts} of them in the first three of a segment; the worst: {worst}")
    if not any_out:
        print("  none")
    return fits, rows


def main():
    args = sys.argv[1:]
    if not args:
        sys.exit(__doc__)
    against = None
    if "--against" in args:
        i = args.index("--against")
        against = args[i + 1]
        del args[i:i + 2]
    fits, rows = report(args[0])
    if against:
        fits2, rows2 = report(against)
        print(f"\n=== {args[0]} against {against}: mean cost per stage, thousands a cycle ===")
        print(f"{'stage':<10}{'cycles':>10}{'against':>10}{'ratio':>8}{'instr':>10}{'against':>10}{'ratio':>8}")
        tc = ti = tc2 = ti2 = 0.0
        for s in STAGES:
            c, i = fits[(s, "cycles")].mean, fits[(s, "instructions")].mean
            c2, i2 = fits2[(s, "cycles")].mean, fits2[(s, "instructions")].mean
            tc, ti, tc2, ti2 = tc + c, ti + i, tc2 + c2, ti2 + i2
            if c >= 1 or c2 >= 1:
                print(f"{s:<10}{c / 1e3:>10.0f}{c2 / 1e3:>10.0f}{c / max(c2, 1):>8.2f}{i / 1e3:>10.0f}{i2 / 1e3:>10.0f}{i / max(i2, 1):>8.2f}")
        print(f"{'all':<10}{tc / 1e3:>10.0f}{tc2 / 1e3:>10.0f}{tc / max(tc2, 1):>8.2f}{ti / 1e3:>10.0f}{ti2 / 1e3:>10.0f}{ti / max(ti2, 1):>8.2f}")


if __name__ == "__main__":
    main()

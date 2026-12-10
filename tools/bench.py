"""Benchmark the installed synthetic model only, without any I/O delay model."""

from statistics import median
from time import perf_counter_ns

from dualdesk.core import Simulator, transition

desk = Simulator()
samples = []
for n in range(1010):
    start = perf_counter_ns()
    r = transition(desk, ("all-mac", "all-linux")[n % 2])
    dt = perf_counter_ns() - start
    if r["status"] != "simulated-verified":
        raise RuntimeError("unverified sample")
    if n >= 10:
        samples.append(dt / 1000)
print(
    f"synthetic sequential; n={len(samples)}; median={median(samples):.1f} us; p95={sorted(samples)[949]:.1f} us"
)

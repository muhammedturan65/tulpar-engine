# Performance & Reliability Measurement Policy

## Required metrics
p50/p95/p99 latency, frame time, dropped frames, input-to-present, startup, navigation, parse, style, layout, paint, JS, memory RSS/peak, GPU memory, CPU, energy, crash/OOM and recovery time.

## Environment
Record CPU, RAM, GPU, driver, OS build, compiler, build flags, refresh rate, DPR, power mode, locale, font set, network shaping, cache state, workload version and run count.

## Rules
- Synthetic microbenchmarks are not real-site benchmarks.
- Average FPS alone is insufficient.
- Do not normalize different hardware into a single misleading score.
- Report cold/warm and headed/headless separately.
- Performance optimization must preserve conformance; speedup with semantic regressions is failure.

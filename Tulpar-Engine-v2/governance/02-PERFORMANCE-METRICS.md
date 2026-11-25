# Performans Ölçüm Politikası

Her benchmark için:
- benchmark adı/sürümü ve commit
- OS, kernel, CPU, RAM, GPU, driver
- build profile, compiler/toolchain, feature flags
- viewport, DPR, refresh rate, power mode
- cache state (cold/warm), network conditions
- run count, warmup, median, p95, p99, standard deviation
- baseline comparison and regression threshold

Ölçümler:
- startup to first window
- navigation to first contentful paint / largest contentful paint (uygun tanım ve harness ile)
- JS execution and representative SPA workloads
- layout/paint/composite time
- input-to-present latency
- frame time distribution and dropped frames
- memory per tab/process and peak memory
- energy/battery where supported

FPS ortalaması tek başına yeterli değildir. 60 FPS = 16.67 ms/frame budget; p95/p99 frame
times and dropped frames must be reported. GPU backend and CPU fallback results are separate.
No synthetic benchmark-only code paths.

# Benchmark Records

This directory stores repeatable performance test methods and results. Each record contains at least:

- the build commit and release/debug configuration
- operating system, CPU, GPU, memory and display/DPI
- model, window size, target FPS and input script
- warm-up, sample count, measurement tool and raw data location
- p50/p95/p99, error sources and conclusion

For the first single-machine draw-time diagnostic baseline of the macOS Metal overlay, see
[`macos-overlay-frame-timing-90e0aa7.md`](macos-overlay-frame-timing-90e0aa7.md)
and its raw CSV. It verifies only the bounded timer of the current preview and does not cover the release performance matrix.

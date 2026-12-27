# Checking Browserust resource use

Browserust can display a new tab without starting WebView2. Background tabs opened from shortcuts or a saved group store URLs until selected. A loaded page can also be explicitly unloaded. A sleeping page loses playback, form state and its navigation stack.

## Windows development measurements

Two short checks during the 1.1 development cycle used the same Windows machine, an optimized build, and the same small loopback HTTP document. Each phase ran for 12 seconds. The sampler waited about five seconds for each phase to settle, measured process CPU over the next five seconds, and recorded memory at the second sample.

| Phase | Processes | Private commit in MiB, run 1 | Private commit in MiB, run 2 | CPU as % of one logical core, run 1 / run 2 |
| --- | ---: | ---: | ---: | ---: |
| Start page | 1 | 127.0 | 126.9 | 0.00 / 0.00 |
| One local page | 7 | 270.7 | 268.8 | 0.93 / 0.62 |
| Same page plus 20 sleeping tabs | 7 | 270.7 | 269.5 | 0.31 / 0.00 |
| Two loaded pages | 8 | 303.4 | 292.8 | 0.31 / 0.31 |
| Start page after unloading | 1 | 119.9 | 117.2 | 3.10 / 0.00 |

The sample includes the Browserust process and its WebView2 descendants. Private commit measures private memory allocated to those processes. Physical RAM usage can differ. The CSV also records the sum of working sets, which can count shared pages multiple times. A displayed CPU value of zero means the sampled CPU time delta rounded to zero.

The runs used development builds with small changes between them. They illustrate the behavior of sleeping tabs on one machine. Real sites, video, GPU acceleration, extensions, hardware and engine versions can all affect these numbers. These checks do not establish any competitive ranking or speedup.

## Reproduce

On Windows with PowerShell 7, Rust, the MSVC build tools, OpenGL drivers and WebView2, run this from the repository root.

```powershell
./tools/measure.ps1
```

The [sampler](../tools/measure.ps1) builds the optional diagnostics, runs a temporary profile, and writes `target/measurements.csv`. The [workloads](../src/screenshots.rs) open no external sites. Re-run under comparable conditions and keep results from multiple runs. A warning about a change in process count means CPU time may be unreliable for that sample.

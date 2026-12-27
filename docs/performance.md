# Checking Browserust resource use

Browserust can display a new tab without starting WebView2. Background tabs opened from shortcuts or a saved group store URLs until selected. A loaded page can also be explicitly unloaded. A sleeping page loses playback, form state and its navigation stack.

## Windows 1.2 measurements

The following run used one Windows machine, an optimized Browserust build with the diagnostic feature enabled and a tiny page served over loopback. The process tree includes Browserust and its WebView2 children. Each phase lasted 12 seconds. The sampler took two readings five seconds apart near the end of each phase. A zero CPU result means the measured delta rounded to zero.

| Workload | Processes | Private commit (MiB) | Sum of working sets (MiB) | CPU (% of one logical core) |
| --- | ---: | ---: | ---: | ---: |
| Start page | 1 | 129.6 | 96.6 | 0.00 |
| One local page | 7 | 284.1 | 414.2 | 0.00 |
| Same page plus 20 unopened tabs | 7 | 284.2 | 414.9 | 0.00 |
| Two loaded pages | 8 | 313.4 | 445.4 | 0.93 |
| One page active, one paused | 8 | 313.4 | 448.3 | 0.00 |
| After unloading the paused page | 7 | 291.5 | 436.1 | 0.00 |
| Start page after unloading all pages | 1 | 120.4 | 103.2 | 0.00 |

The 20 deferred tabs created no additional processes. Pausing an already hidden page kept the same private commit in this run. [WebView2 suspension](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_3#trysuspend) is best effort. It allows memory reuse under pressure and preserves the page for a quick return. Explicit unloading freed 21.9 MiB of private commit here, and the sum of working sets fell by 12.2 MiB. Working sets can double-count shared pages. Private commit is a measure of allocated memory and differs from resident RAM.

### Tab wake-up

Three consecutive runs of the [offline smoke test](../src/smoke.rs) timed five wake-ups each. The fixture advances the tab's inactivity timestamp, waits for WebView2 to acknowledge suspension, selects the tab, shows its view and checks the title with a script. Median selection-to-callback time was **7.77 ms** across 15 samples, ranging from 7.45 to 8.06 ms. An unloaded tab took 109.07, 109.03 and 109.08 ms to signal page load and title readiness. The two measurements use different completion events. Neither measures pixels reaching the display, long periods of memory pressure or real-world network latency.

To repeat the wake-up check, run the release executable with `--smoke-test` and capture standard output. The resource sampler below uses the same local fixture and advances the idle timestamp in its paused phase.

## Earlier Windows development measurements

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

# Checking Browserust resource use

Browserust can display a new tab without starting WebView2. Background tabs opened from shortcuts or a saved group store URLs until selected. A loaded page can also be explicitly unloaded. A sleeping page loses playback, form state and its navigation stack.

## Active video playback on Windows

The **Reduce memory on active pages** setting under **Settings → Memory saver** is on by default. Ten seconds after each document finishes loading, the browser requests a lower [WebView2 memory target](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_19#put_memoryusagetargetlevel). The request leaves scripts and media running. Loading a new document resets the target. Browserust does not periodically force a working set trim or cap the JavaScript heap. Background suspension and unloading are separate settings.

The Windows process group includes the Rust interface, WebView2, page renderers, the GPU process and services such as audio and networking. A single tab can therefore account for several processes. Private working set counts their private resident RAM. Private commit counts the memory allocated to them, including data that can be paged out. WebView2 can reduce the first figure even if the second changes very little. Reusing paged-out data can add latency. Switch off the active-page setting if you notice slow interactions.

### Playback measurements

These are paired runs of an optimized Windows diagnostic build on one PC with the setting off and on. Both used the same desktop YouTube watch page in a signed-out, temporary profile with the built-in shield. The local test used a silent, synthetic H.264 video at 30 frames per second served over loopback. The playback checks ran in sequence. Some build and smoke checks ran during the local video tests.

| Workload and sample window | Resident MiB off → on | Private commit MiB off → on | Peak resident sample MiB off → on | Dropped frames in window off → on |
| --- | ---: | ---: | ---: | ---: |
| YouTube 240p, 62–122 s | 410.2 → 187.4 | 578 → 590 | 582.2 → 598.3 | 0 → 0 |
| Local 1080p, 30–54 s | 153.8 → 67.0 | 271 → 269 | 174.0 → 172.4 | 0 → 0 |

Resident memory fell by 54% during the measured YouTube interval. A separate pair of development runs using the same memory policy showed a 42% reduction. The allocated memory stayed similar and the initial peak could still approach 600 MiB. These results do not predict a fixed percentage on other videos or with a signed-in profile.

### Repeating the comparison

Use PowerShell 7 from the repository root. The optional diagnostic build opens the specified URL in a new temporary profile for each run. It mutes and loops the video, declines optional cookies on supported YouTube consent prompts, and reads playback and process counters every four seconds. The regular application omits this test code.

```powershell
cargo build --locked --release --features screenshots
$clip = 'https://www.youtube.com/watch?v=jNQXAC9IVRw'
./tools/measure-video.ps1 -Page $clip -Extended -Label standard -StandardMemory
./tools/measure-video.ps1 -Page $clip -Extended -Label saver
```

The [video sampler](../tools/measure-video.ps1) writes CSV measurements and frame diagnostics in `target`. The extended comparison uses the median from 62 through 122 seconds. The short check uses 30 through 54 seconds. Compare runs at the same resolution and speed and confirm frames are advancing. The sampler rejects stalled runs. Check initial peaks, dropped frames and private commit alongside the median. Signed-in accounts, other extensions, page content, window size, playback resolution and machine load can all change the results.

## Windows 2.1 compared with 2.0

One Windows desktop, temporary profiles, optimized diagnostic executables and the same loopback workload. Each pair is **2.0.0 / 2.1.0**. These samples describe a settled start page and lightweight local pages. Startup peaks, restored web pages, browser extensions, real sites, custom photos and other hardware can change the results. The two resource runs overlapped and some compilation also ran during sampling.

| Workload | Private working set (MiB) | Private commit (MiB) | Summed working set (MiB) | Processes |
| --- | ---: | ---: | ---: | ---: |
| Start page | 60.0 / 17.6 | 118.1 / 18.4 | 95.2 / 33.0 | 1 / 1 |
| Local page | 133.6 / 90.7 | 270.7 / 178.8 | 424.9 / 362.2 | 7 / 7 |
| Local page plus 20 deferred tabs | 133.7 / 90.9 | 270.8 / 178.8 | 425.1 / 362.6 | 7 / 7 |
| Two loaded pages | 147.7 / 104.1 | 299.7 / 207.4 | 459.0 / 395.2 | 8 / 8 |
| One active, one paused | 148.3 / 104.8 | 299.6 / 206.8 | 460.9 / 397.1 | 8 / 8 |
| One active after unloading the other | 142.4 / 97.7 | 281.4 / 187.0 | 449.1 / 383.7 | 7 / 7 |
| Back on start page | 61.2 / 17.9 | 118.4 / 19.0 | 102.0 / 39.4 | 1 / 1 |

The private working set counts resident memory unique to these processes. Private commit measures allocated private memory. The summed working set includes shared memory, which can count more than once. The 2.1 start page came in **under 20 MB for private resident memory**. Total working set exceeded 20 MB. The Windows interface now renders changed regions in Rust without creating an OpenGL context. It still uses WebView2 for web content. The diagnostic deliberately retains two pages for the loaded and paused phases before testing release. Waiting on the start page after the last switch also checks automatic unloading.

Start-page CPU was 0.30% / 0.00% of one logical core. Two loaded pages measured 0.00% / 1.52%. Other CPU samples varied. No GPU engine time counter was available for the 2.1 start page. The short sampling intervals do not establish lower CPU or GPU use overall.

A follow-up pair ran the two builds sequentially. Start page private working set measured 58.8 / 16.4 MiB, total working set 91.4 / 31.7 MiB, and private commit 117.9 / 17.2 MiB. One local page plus 20 deferred tabs measured 133.4 / 91.8 MiB private working set. Both runs left seven processes open for that workload.

### Switching tabs

Five alternating smoke runs of each version on this machine produced the following medians.

| Endpoint | Samples per version | 2.0 | 2.1 |
| --- | ---: | ---: | ---: |
| Paused page to live script callback | 25 | 8.18 ms | 7.67 ms |
| Unloaded page to native load and title events | 5 | 175.69 ms | 173.30 ms |

The 2.1 automatic unload fixture also returned in a median of 164.62 ms across five runs. These are local timings. A fully unloaded page reloads its address, and network time can dominate. A paused page retains more memory and resumes in place. The measurements exclude display latency. For rapid switching, pin important pages or turn off **Sleep on tab switch** and enable **Pause idle pages**. The measurements below are earlier runs on different dates.

## Windows 2.0 compared with 1.2

Each pair shows **1.2 / 2.0**. Both optimized diagnostics ran on the same Windows computer with temporary profiles and a tiny loopback page. Each workload lasted 12 seconds. The sampler took two process-tree readings five seconds apart. Memory comes from the second reading. CPU is a percentage of one logical core. GPU time sums engine running-time counters for the process family in milliseconds per second. A zero is below the measurement resolution for this interval.

| Workload | Processes in 2.0 | Private commit (MiB) | Sum of working sets (MiB) | CPU (%) | GPU (ms/s) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Start page | 1 | 126.1 / 118.7 | 91.4 / 91.3 | 0 / 0 | 0 / 0 |
| One local page | 7 | 277.5 / 274.3 | 405.7 / 407 | 0.31 / 1.23 | 0 / 0 |
| One local page and 20 sleeping tabs | 7 | 277.6 / 274.8 | 406 / 407.4 | 0 / 0 | 0 / 0 |
| Two loaded pages | 8 | 307.4 / 305.1 | 439.4 / 441.6 | 4.94 / 0.93 | 0 / 0 |
| One page active and one idle | 8 | 305.8 / 304.2 | 441.4 / 443.9 | 0 / 0 | 0 / 0 |
| One active after unloading the idle page | 7 | 287.1 / 286.3 | 429.2 / 433 | 0.62 / 0 | 0 / 0 |
| Start page after unloading | 1 | 117.1 / 119.9 | 98.5 / 99.2 | 0 / 0 | 0 / 0 |

Both versions kept the 20 unopened tabs without additional processes. Private commit measures allocated memory. Summed working sets may count shared pages more than once. These short, mostly idle samples vary across runs. They cannot establish GPU or battery savings under active use, predict performance on heavy sites, or rank browsers.

Browserust 2.0 releases hidden start-page textures after a two-second grace period, uses a smaller icon texture on standard-density displays, skips rendering a minimized window when the OS reports that state and reuses a live regular WebView2 environment when creating another ordinary page. Windows asks eligible hidden pages to pause after 12 seconds instead of 30. The paused benchmark phase advances the inactivity clock in both builds.

Across 15 returns to a paused tab in three 2.0 Windows smoke tests, the **median time from selection to a live JavaScript callback was 7.03 ms**, ranging from 6.82 to 9.20 ms. Returning to an unloaded tab took 163.55, 169.80 and 163.66 ms to receive native load and title events. These are different endpoints. The smoke fixture now includes JavaScript and CSS extensions. These local checks exclude display latency and external network delays.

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

On Windows with PowerShell 7, Rust, the MSVC build tools and WebView2, run this from the repository root.

```powershell
./tools/measure.ps1
```

The [sampler](../tools/measure.ps1) builds the optional diagnostics, runs a temporary profile, and writes `target/measurements.csv`. The [workloads](../src/screenshots.rs) open no external sites. Re-run under comparable conditions and keep results from multiple runs. A warning about a change in process count means CPU time may be unreliable for that sample.

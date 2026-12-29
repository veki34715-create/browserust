# PowerShell 7 on Windows. The fixture uses a temporary profile and loopback HTTP.
param([string]$Executable, [string]$OutputCsv = 'target/measurements.csv')
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    if (!$Executable) {
        cargo build --locked --release --features screenshots
        if ($LASTEXITCODE) {throw "Build failed"}
        $Executable='target/release/browserust.exe'
    }
    try {
        $gpu = [System.Diagnostics.PerformanceCounterCategory]::new('GPU Engine')
        $null = $gpu.ReadCategory()
    } catch { $gpu = $null }
    function Get-BrowserustSample ([int]$RootProcessId) {
        $family = [System.Collections.Generic.HashSet[int]]::new()
        $null = $family.Add($RootProcessId)
        $children = Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" -Property ParentProcessId,ProcessId
        do {
            $before = $family.Count
            foreach ($child in $children) {
                if ($family.Contains($child.ParentProcessId)) { $null = $family.Add($child.ProcessId) }
            }
        } while ($before -ne $family.Count)
        $processes = Get-Process -Id ([int[]]$family) -ErrorAction SilentlyContinue
        $resident=Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess,WorkingSetPrivate | Where-Object { $family.Contains([int]$_.IDProcess) }
        $ticks=$null
        if ($gpu) {
            try {
                $counters=$gpu.ReadCategory()['Running Time'].Values
                foreach ($entry in $counters) {
                    if ($entry.InstanceName -match '^pid_(\d+)_' -and $family.Contains([int]$Matches[1])) {
                        $ticks += $entry.RawValue
                    }
                }
            } catch { $ticks=$null }
        }
        [pscustomobject]@{
            GpuTicks=$ticks
            Count = $processes.Count
            Cpu = ($processes | Measure-Object -Property CPU -Sum).Sum
            PrivateMiB = [math]::Round(($processes | Measure-Object -Property PrivateMemorySize64 -Sum).Sum / 1MB,1)
            PrivateWorkingMiB=if($resident){[math]::Round(($resident | Measure-Object -Property WorkingSetPrivate -Sum).Sum / 1MB,1)}
            WorkingSetMiB = [math]::Round(($processes | Measure-Object -Property WorkingSet64 -Sum).Sum / 1MB,1)
            Time = [datetime]::UtcNow
        }
    }
    $path = Join-Path (Get-Location) 'target\workloads.txt'
    $test = Start-Process -FilePath $Executable -WindowStyle Hidden -ArgumentList '--resource-check' -RedirectStandardOutput $path -PassThru
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $i=0
    $results = while (!$test.WaitForExit(200)) {
        if ($watch.Elapsed.TotalSeconds -gt 120) { throw 'Workload timed out' }
        $labels = @(Get-Content -LiteralPath $path)
        if ($labels.Count -le $i) { continue }
        $label = $labels[$i]
        $i++
        if ($test.WaitForExit(4600)) {throw 'Workload exited early'}
        $first = Get-BrowserustSample $test.Id
        if ($test.WaitForExit(5000)) {throw 'Workload ended while sampling'}
        $last = Get-BrowserustSample $test.Id
        if ($last.Count -ne $first.Count) {Write-Warning "Process count changed during $label"}
        [pscustomobject]@{
            Workload = $label
            Processes = $last.Count
            PrivateMiB = $last.PrivateMiB
            PrivateWorkingMiB = $last.PrivateWorkingMiB
            SummedWorkingSetMiB = $last.WorkingSetMiB
            GpuEngineMsPerSecond = if ($null -ne $first.GpuTicks -and $null -ne $last.GpuTicks -and $last.GpuTicks -ge $first.GpuTicks -and $last.Count -eq $first.Count) {
                [math]::Round(($last.GpuTicks-$first.GpuTicks)/10000/($last.Time-$first.Time).TotalSeconds,3)
            }
            CpuPercentOneCore = [math]::Round(100*($last.Cpu-$first.Cpu)/($last.Time-$first.Time).TotalSeconds,2)
        }
    }
    if ($test.ExitCode -ne 0 -or $i -ne 7) {throw 'Measurement did not complete'}
    $results | Export-Csv -Path $OutputCsv
    $results | Format-Table -AutoSize
} finally {
    if ($test -and !$test.HasExited) { $null = $test.CloseMainWindow() }
    Pop-Location
}

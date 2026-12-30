# Windows / PowerShell 7. Build with cargo build --locked --release --features screenshots.
# Runs only on an explicit URL in a disposable profile. Use the same input for comparisons.
param(
    [Parameter(Mandatory)][uri]$Page,
    [switch]$StandardMemory,
    [switch]$Extended,
    [string]$Executable = 'target/release/browserust.exe',
    [ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$Label = 'video'
)
$ErrorActionPreference = 'Stop'
if ($Page.Scheme -notin @('http','https') -or $Page.UserInfo) { throw 'Expected an HTTP(S) URL' }
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $out = "target/$Label-frames.txt"
    $parameters = @('--temporary-profile','--video-check',$Page.AbsoluteUri)
    if ($StandardMemory) { $parameters += '--standard-memory' }
    if ($Extended) { $parameters += '--extended' }
    $test = Start-Process -FilePath $Executable -WindowStyle Hidden -PassThru -ArgumentList $parameters -RedirectStandardOutput $out -RedirectStandardError "target/$Label-err.txt"
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $i = 0
    $samples = while (!$test.WaitForExit(200)) {
        if ($watch.Elapsed.TotalSeconds -gt 150) { throw 'Video test timed out' }
        $records = @(Get-Content -LiteralPath $out | Where-Object { $_ -like '{"second"*}' })
        if ($i -ge $records.Count) { continue }
        $record = $records[$i++] | ConvertFrom-Json
        $ids = [System.Collections.Generic.HashSet[int]]::new()
        $null = $ids.Add($test.Id)
        $children = Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" -Property ParentProcessId,ProcessId
        do {
            $count = $ids.Count
            foreach ($child in $children) {
                if ($ids.Contains($child.ParentProcessId)) { $null = $ids.Add($child.ProcessId) }
            }
        } while ($ids.Count -gt $count)
        $procs = Get-Process -Id ([int[]]$ids) -ErrorAction SilentlyContinue
        $ws = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess,WorkingSetPrivate | Where-Object { $ids.Contains([int]$_.IDProcess) }
        $hostBytes = ($ws | Where-Object IDProcess -eq $test.Id).WorkingSetPrivate
        [pscustomobject]@{
            Sec = $record.second
            Count = $ws.Count
            PrivateMiB = [math]::Round(($ws | Measure-Object WorkingSetPrivate -Sum).Sum/1MB,1)
            HostMiB = [math]::Round($hostBytes/1MB,1)
            CommitMiB = [math]::Round(($procs | Measure-Object PrivateMemorySize64 -Sum).Sum/1MB,1)
            CPUSeconds = [math]::Round(($procs | Measure-Object CPU -Sum).Sum,2)
            Height = $record.video.height
            Rate = $record.video.rate
            Frames = $record.video.frames
            Lost = $record.video.dropped
            JS = $record.video.heap
            Nodes = $record.video.nodes
            Status = $record.video.status
        }
    }
    $samples | Export-Csv -LiteralPath "target/$Label.csv"
    $samples | Format-Table -AutoSize
    $minimum = if ($Extended) { 29 } else { 12 }
    if ($test.ExitCode -ne 0 -or $samples.Count -lt $minimum) {throw 'Incomplete trace'}
    $start = if ($Extended) { 62 } else { 30 }
    $steady = @($samples | Where-Object Sec -ge $start)
    if ($steady.Count -lt 6) {throw 'No steady playback window'}
    for ($j=1; $j -lt $steady.Count; $j++) {
        $point = $steady[$j]
        if (!$point.Height -or $point.Rate -ne 1 -or $point.Frames -lt $steady[$j-1].Frames + 20) {
            throw "Playback stalled or changed speed at $($point.Sec) seconds"
        }
    }
    foreach ($field in 'PrivateMiB','CommitMiB') {
        $ordered = @($steady.$field | Sort-Object)
        $median = ($ordered[[math]::Floor(($ordered.Count-1)/2)] + $ordered[[math]::Floor($ordered.Count/2)]) / 2
        "$Label median $field from $start seconds = $([math]::Round($median,1))"
    }
} finally {
    if ($test -and !$test.HasExited) { $null = $test.CloseMainWindow() }
    Pop-Location
}

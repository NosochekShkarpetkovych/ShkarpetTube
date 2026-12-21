[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [ValidateRange(1, 2147483647)]
    [int]$ProcessId,

    [Parameter(Mandatory = $true)]
    [ValidateNotNullOrEmpty()]
    [string]$Scenario,

    [ValidateRange(5, 86400)]
    [int]$Seconds = 120,

    [ValidateRange(100, 60000)]
    [int]$IntervalMs = 1000,

    [string]$OutputPath = ""
)

$ErrorActionPreference = "Stop"

try {
    $process = Get-Process -Id $ProcessId -ErrorAction Stop
}
catch {
    throw "Could not find process ID $ProcessId. Start ShkarpetTube and check its PID with: Get-Process streamtube"
}

if ([string]::IsNullOrWhiteSpace($OutputPath)) {
    $safeScenario = ($Scenario -replace '[^A-Za-z0-9_-]+', '-').Trim('-')
    $OutputPath = Join-Path (Get-Location) "shkarpettube-ram-$safeScenario-$ProcessId.csv"
}

$fullOutputPath = [System.IO.Path]::GetFullPath($OutputPath)
$outputDirectory = Split-Path -Parent $fullOutputPath
if (-not [string]::IsNullOrWhiteSpace($outputDirectory) -and -not (Test-Path $outputDirectory)) {
    New-Item -ItemType Directory -Path $outputDirectory -Force | Out-Null
}

$rows = [System.Collections.Generic.List[object]]::new()
$timer = [System.Diagnostics.Stopwatch]::StartNew()

Write-Host "Sampling $($process.ProcessName) (PID $ProcessId) for $Seconds seconds."
Write-Host "Scenario: $Scenario"
Write-Host "CSV: $fullOutputPath"
Write-Host "The sample window ends automatically after the requested duration."

while ($timer.Elapsed.TotalSeconds -lt $Seconds) {
    try {
        $process.Refresh()
        if ($process.HasExited) {
            Write-Warning "The process exited before the sample window finished."
            break
        }

        $rows.Add([pscustomobject]@{
            TimestampUtc             = [DateTime]::UtcNow.ToString("o")
            Scenario                 = $Scenario
            ProcessId                = $ProcessId
            ProcessName              = $process.ProcessName
            WorkingSetMB             = [Math]::Round($process.WorkingSet64 / 1MB, 2)
            PrivateBytesMB           = [Math]::Round($process.PrivateMemorySize64 / 1MB, 2)
            PeakWorkingSetSinceStartMB = [Math]::Round($process.PeakWorkingSet64 / 1MB, 2)
            HandleCount               = $process.HandleCount
            ThreadCount               = $process.Threads.Count
        })
    }
    catch {
        Write-Warning "Sampling stopped: $($_.Exception.Message)"
        break
    }

    Start-Sleep -Milliseconds $IntervalMs
}

if ($rows.Count -eq 0) {
    throw "No memory samples were recorded."
}

$rows | Export-Csv -Path $fullOutputPath -NoTypeInformation -Encoding UTF8

$workingSet = $rows | Measure-Object -Property WorkingSetMB -Minimum -Average -Maximum
$privateBytes = $rows | Measure-Object -Property PrivateBytesMB -Minimum -Average -Maximum
$handles = $rows | Measure-Object -Property HandleCount -Minimum -Average -Maximum
$threads = $rows | Measure-Object -Property ThreadCount -Minimum -Average -Maximum

Write-Host ""
Write-Host "Recorded $($rows.Count) samples."
Write-Host ("Working Set MB: min {0:N2}, average {1:N2}, max {2:N2}" -f $workingSet.Minimum, $workingSet.Average, $workingSet.Maximum)
Write-Host ("Private Bytes MB: min {0:N2}, average {1:N2}, max {2:N2}" -f $privateBytes.Minimum, $privateBytes.Average, $privateBytes.Maximum)
Write-Host ("Handles: min {0:N0}, average {1:N1}, max {2:N0}" -f $handles.Minimum, $handles.Average, $handles.Maximum)
Write-Host ("Threads: min {0:N0}, average {1:N1}, max {2:N0}" -f $threads.Minimum, $threads.Average, $threads.Maximum)
Write-Host "Saved: $fullOutputPath"

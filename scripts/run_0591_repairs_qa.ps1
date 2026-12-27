param(
  [Parameter(Mandatory=$true)][string]$CandidatePath,
  [Parameter(Mandatory=$true)][ValidatePattern('^[0-9A-Fa-f]{64}$')][string]$ExpectedHash,
  [string]$NodePath
)
$ErrorActionPreference='Stop'
$root=(Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$exe=(Resolve-Path -LiteralPath $CandidatePath -ErrorAction Stop).Path
if(-not (Test-Path -LiteralPath $exe -PathType Leaf)){throw "Candidate is not a file: $exe"}
$expected=$ExpectedHash.ToUpperInvariant()
$actual=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToUpperInvariant()
if($actual -ne $expected){throw "Candidate SHA-256 mismatch: actual=$actual expected=$expected"}
$id=[guid]::NewGuid().ToString('N')
$out=Join-Path $root ".tools/artifacts/0591-native/run-$id"
$data=Join-Path $out 'data'
$profile=Join-Path $out 'webview2'
New-Item -ItemType Directory -Force -Path $data,$profile | Out-Null
$listener=[System.Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Loopback,0)
try{$listener.Start();$port=$listener.LocalEndpoint.Port}finally{$listener.Stop()}
$env:OLDAYS_DATA_DIR=$data
$env:TAVERN_QA_DATA_DIR=$data
$env:WEBVIEW2_USER_DATA_FOLDER=$profile
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=$port"
$env:DSH_WEBVIEW_PORT="$port"
$env:TAVERN_QA_ARTIFACT_DIR=$out
$summary=[ordered]@{ candidate=$exe; candidateSha256=$actual; directory=$out; data=$data; webview2=$profile; cdpPort=$port; pid=$null; qaExit=$null; failure=$null; cleanup=$null }
$p=$null
try {
  $p=Start-Process -FilePath $exe -WorkingDirectory (Split-Path -Parent $exe) -PassThru -RedirectStandardOutput (Join-Path $out 'app-stdout.txt') -RedirectStandardError (Join-Path $out 'app-stderr.txt')
  $summary.pid=$p.Id
  $ready=$false
  for($i=0;$i -lt 60;$i++){
    if($p.HasExited){throw "Candidate exited before CDP ready: exit=$($p.ExitCode)"}
    try{$response=Invoke-WebRequest "http://127.0.0.1:$port/json/list" -UseBasicParsing -TimeoutSec 1;if($response.StatusCode -eq 200){$ready=$true;break}}catch{}
    Start-Sleep -Milliseconds 250
  }
  if(-not $ready){throw "Matched CDP port $port unavailable within 15 seconds"}
  $nodeExe=if($NodePath){(Resolve-Path -LiteralPath $NodePath -ErrorAction Stop).Path}else{(Get-Command node -ErrorAction Stop).Source}
  $qa=Start-Process -FilePath $nodeExe -ArgumentList (Join-Path $PSScriptRoot 'qa_0591_repairs_desktop.mjs') -WorkingDirectory $root -Wait -PassThru -RedirectStandardOutput (Join-Path $out 'qa-console.txt') -RedirectStandardError (Join-Path $out 'qa-errors.txt')
  $summary.qaExit=$qa.ExitCode
  Get-Content -LiteralPath (Join-Path $out 'qa-console.txt') -Tail 12
  Get-Content -LiteralPath (Join-Path $out 'qa-errors.txt') -Tail 12
  if($summary.qaExit -ne 0){throw "Native QA exited $($summary.qaExit); see $out"}
} catch {
  $summary.failure="$_"
  Write-Warning "Native QA failed: $_"
} finally {
  if($p -and -not $p.HasExited){Stop-Process -Id $p.Id -Force;$summary.cleanup='stopped owned native PID'}
  ($summary|ConvertTo-Json -Depth 5)|Set-Content -LiteralPath (Join-Path $out 'run.json') -Encoding UTF8
  Write-Output "RUN_SUMMARY $(($summary|ConvertTo-Json -Compress -Depth 5))"
}
if($summary.failure -or $summary.qaExit -ne 0){exit 1}

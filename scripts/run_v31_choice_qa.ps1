param([string]$FixturePath,[string]$CandidatePath,[string]$ExpectedHash)
$ErrorActionPreference='Stop'
$root=(Get-Location).Path
$id=[guid]::NewGuid().ToString('N')
$out=Join-Path $root ".tools/artifacts/v31-druid-2/choice-$id"
$data=Join-Path $out 'data'
$profile=Join-Path $out 'webview2'
New-Item -ItemType Directory -Force $data,$profile | Out-Null
$listener=[System.Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Loopback,0)
$listener.Start();$port=$listener.LocalEndpoint.Port;$listener.Stop()
$exe=if($CandidatePath){(Resolve-Path $CandidatePath).Path}else{Join-Path $root '.tools/v31-qa-target/release/classic-desktop.exe'}
$expected=if($ExpectedHash){$ExpectedHash}else{if($CandidatePath){throw 'Custom candidate requires explicit -ExpectedHash'};'9FD9637138F856D64BEF68F0691872816EE1592BC4B830ABA2C769BD87BEB35D'}
$hash=(Get-FileHash $exe -Algorithm SHA256).Hash
if($hash -ne $expected){throw "Unexpected candidate hash: $hash; expected $expected"}
$env:OLDAYS_DATA_DIR=$data
$env:TAVERN_QA_DATA_DIR=$data
$env:WEBVIEW2_USER_DATA_FOLDER=$profile
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=$port"
$env:DSH_WEBVIEW_PORT="$port"
$env:TAVERN_QA_ARTIFACT_DIR=$out
$env:TAVERN_QA_EXPECTED_VERSION=if($CandidatePath){'0.59.0'}else{'0.58.0'}
if($FixturePath){$env:TAVERN_QA_FIXTURE_PATH=(Resolve-Path $FixturePath).Path}else{Remove-Item Env:TAVERN_QA_FIXTURE_PATH -ErrorAction SilentlyContinue}
$summary=[ordered]@{directory=$out;data=$data;profile=$profile;port=$port;candidateHash=$hash;pid=$null;qaExit=$null;cleanup=$null}
$p=$null
try {
  $p=Start-Process -FilePath $exe -WorkingDirectory (Split-Path $exe) -PassThru -RedirectStandardOutput (Join-Path $out 'app-stdout.txt') -RedirectStandardError (Join-Path $out 'app-stderr.txt')
  $summary.pid=$p.Id
  $ready=$false
  for($i=0;$i -lt 60;$i++){try{$response=Invoke-WebRequest "http://127.0.0.1:$port/json/list" -UseBasicParsing -TimeoutSec 1;if($response.StatusCode -eq 200){$ready=$true;break}}catch{};Start-Sleep -Milliseconds 250}
  if(-not $ready){throw "No CDP listener at port $port within 15s; appHasExited=$($p.HasExited)"}
  $ErrorActionPreference='Continue'
  & node (Join-Path $root 'scripts/qa_v31_choice_desktop.mjs') *> (Join-Path $out 'qa-console.txt')
  $summary.qaExit=$LASTEXITCODE
  $ErrorActionPreference='Stop'
  if($LASTEXITCODE -ne 0){Get-Content (Join-Path $out 'qa-console.txt') -Tail 16;throw "QA exited $LASTEXITCODE"}
  Get-Content (Join-Path $out 'qa-console.txt') -Tail 2
} catch { $summary.failure="$_"; Write-Error "QA failed: $_" -ErrorAction Continue }
finally {
  if($p -and -not $p.HasExited){Stop-Process -Id $p.Id -Force;$summary.cleanup='stopped owned native PID'}
  ($summary|ConvertTo-Json -Depth 5)|Set-Content -Encoding UTF8 (Join-Path $out 'run.json')
  Write-Output "RUN_SUMMARY $(($summary|ConvertTo-Json -Compress -Depth 5))"
}
if($summary.qaExit -ne 0){exit 1}

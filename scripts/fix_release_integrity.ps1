param([Parameter(Mandatory=$true)][string]$Target)
$ErrorActionPreference='Stop'
# A workspace or DSH folder may carry a Low integrity label, and new files inherit it.
# A Low process cannot write Medium-level %APPDATA%, which surfaces as os error 5.
$full=[IO.Path]::GetFullPath($Target)
if(-not (Test-Path -LiteralPath $full)){throw "Target missing: $full"}
if(Test-Path -LiteralPath $full -PathType Leaf){
  & icacls $full /setintegritylevel M | Out-Null
  if($LASTEXITCODE -ne 0){throw 'File setintegritylevel failed'}
} else {
  & icacls $full /setintegritylevel '(OI)(CI)M' | Out-Null
  if($LASTEXITCODE -ne 0){throw 'Folder setintegritylevel failed'}
  Get-ChildItem -LiteralPath $full -File -Recurse | ForEach-Object {
    & icacls $_.FullName /setintegritylevel M | Out-Null
    if($LASTEXITCODE -ne 0){throw ('File setintegritylevel failed: '+$_.FullName)}
  }
}
$labels=& icacls $full | Select-String 'Mandatory'
if(-not ($labels -match 'Medium')){throw 'Integrity label is not Medium after fix'}
$labels.Line

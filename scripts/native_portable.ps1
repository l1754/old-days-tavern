$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.Encoding]::UTF8
$base="C:\Users\Public\OldDaysNative-$env:QA_NONCE"
if ($env:QA_NONCE -notmatch '^[a-f0-9]{32}$' -or $env:APPDATA -ne "$base\roaming" -or $env:LOCALAPPDATA -ne "$base\local" -or $env:WEBVIEW2_USER_DATA_FOLDER -ne "$base\state" -or $env:TEMP -ne "$base\temp"){throw 'Non-isolated environment'}
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
Add-Type -TypeDefinition (Get-Content "$PSScriptRoot\native_qa_window.cs" -Raw -Encoding UTF8)
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public class NativeQaTokenFact {
 public string status="unknown"; public int? integrityRid=null; public bool? isAppContainer=null; public int? win32Error=null; public string error=null; public string image=null; public string creationFileTime=null;
}
public static class NativeQaReadOnlyToken {
 [DllImport("kernel32.dll",SetLastError=true)] static extern IntPtr OpenProcess(uint access,bool inherit,int pid);
 [DllImport("kernel32.dll",SetLastError=true)] static extern bool CloseHandle(IntPtr handle);
 [DllImport("kernel32.dll",SetLastError=true,CharSet=CharSet.Unicode,ExactSpelling=true,EntryPoint="QueryFullProcessImageNameW")] static extern bool QueryFullProcessImageName(IntPtr handle,int flags,StringBuilder image,ref int length);
 [DllImport("kernel32.dll",SetLastError=true)] static extern bool GetProcessTimes(IntPtr handle,out long creation,out long exit,out long kernel,out long user);
 [DllImport("advapi32.dll",SetLastError=true)] static extern bool OpenProcessToken(IntPtr process,uint access,out IntPtr token);
 [DllImport("advapi32.dll",SetLastError=true)] static extern bool GetTokenInformation(IntPtr token,int info,IntPtr buffer,int bytes,out int required);
 [DllImport("advapi32.dll")] static extern IntPtr GetSidSubAuthorityCount(IntPtr sid);
 [DllImport("advapi32.dll")] static extern IntPtr GetSidSubAuthority(IntPtr sid,uint index);
 static NativeQaTokenFact Fail(NativeQaTokenFact f,string error,bool native){f.error=error;if(native)f.win32Error=Marshal.GetLastWin32Error();return f;}
 public static NativeQaTokenFact Read(int pid,string expectedImage,long expectedCreation) {
  NativeQaTokenFact f=new NativeQaTokenFact();IntPtr p=IntPtr.Zero,t=IntPtr.Zero,b=IntPtr.Zero;
  try {
   p=OpenProcess(0x1000,false,pid);if(p==IntPtr.Zero)return Fail(f,"OpenProcess QUERY_LIMITED_INFORMATION failed",true);
   StringBuilder image=new StringBuilder(32768);int size=image.Capacity;if(!QueryFullProcessImageName(p,0,image,ref size))return Fail(f,"QueryFullProcessImageName failed",true);f.image=image.ToString();
   long created,exited,kernel,user;if(!GetProcessTimes(p,out created,out exited,out kernel,out user))return Fail(f,"GetProcessTimes failed",true);f.creationFileTime=created.ToString();
   if(!String.Equals(f.image,expectedImage,StringComparison.OrdinalIgnoreCase)||expectedCreation<=0||Math.Abs(created-expectedCreation)>10)return Fail(f,"Snapshot identity changed; token not read",false);
   if(!OpenProcessToken(p,0x0008,out t))return Fail(f,"OpenProcessToken TOKEN_QUERY failed",true);
   int needed;GetTokenInformation(t,25,IntPtr.Zero,0,out needed);if(needed<=0||needed>1048576)return Fail(f,"Invalid TokenIntegrityLevel buffer",true);
   b=Marshal.AllocHGlobal(needed);if(!GetTokenInformation(t,25,b,needed,out needed))return Fail(f,"TokenIntegrityLevel failed",true);
   IntPtr sid=Marshal.ReadIntPtr(b);IntPtr countPtr=GetSidSubAuthorityCount(sid);if(countPtr==IntPtr.Zero)return Fail(f,"Integrity SID count unavailable",false);byte count=Marshal.ReadByte(countPtr);if(count==0||count>15)return Fail(f,"Invalid integrity SID count",false);IntPtr ridPtr=GetSidSubAuthority(sid,(uint)(count-1));if(ridPtr==IntPtr.Zero)return Fail(f,"Integrity RID unavailable",false);int rid=Marshal.ReadInt32(ridPtr);
   Marshal.FreeHGlobal(b);b=Marshal.AllocHGlobal(4);int containerLength;if(!GetTokenInformation(t,29,b,4,out containerLength))return Fail(f,"TokenIsAppContainer failed",true);
   f.integrityRid=rid;f.isAppContainer=Marshal.ReadInt32(b)!=0;f.status="known";return f;
  } catch(Exception e){f.error=e.GetType().Name+": "+e.Message;return f;}
  finally {if(b!=IntPtr.Zero)Marshal.FreeHGlobal(b);if(t!=IntPtr.Zero)CloseHandle(t);if(p!=IntPtr.Zero)CloseHandle(p);}
 }
}
'@
$hero=$env:QA_HERO
$pool=if($env:QA_RELEASE -eq 'naxx-6284-classes-v2'){'纳克萨玛斯'}elseif($env:QA_RELEASE -eq 'gvg-7234-classes-v1'){'地精大战侏儒'}else{'经典'}
$name='QA-'+$env:QA_NONCE.Substring(0,12)
$library="$env:APPDATA\Documents\旧日炉石\我的卡组"
function Find-Control([string]$label,[string]$kind='Button',[bool]$prefix=$false){
  $limit=[DateTime]::UtcNow.AddSeconds(18)
  $type=[Windows.Automation.ControlType]::$kind
  $condition=[Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty,$type)
  do {
    if($app.HasExited){throw "Unexpected exit $($app.ExitCode)"}
    $list=$window.FindAll([Windows.Automation.TreeScope]::Descendants,$condition)
    foreach($item in $list){
      $info=$item.get_Current()
      $text=$info.get_Name()
      if($info.get_IsEnabled() -and (($prefix -and $text.StartsWith($label)) -or $text -eq $label)){return $item}
    }
    Start-Sleep -Milliseconds 180
  } while([DateTime]::UtcNow -lt $limit)
  throw "Missing $kind $label. Available: $(($list|ForEach-Object {$_.get_Current().get_Name().Split('[')[0]}|Select-Object -First 28) -join ',')"
}
function Invoke-Control($item){
  Write-Output "invoke $($item.get_Current().get_Name())"
  $action=$null
  if($item.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern,[ref]$action)){$action.Invoke()}
  elseif($item.get_Current().get_Name() -in @('⚙ 开局设置','对局菜单')){
    $action=$item.GetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern)
    if($action.Current.ExpandCollapseState -eq 'Collapsed'){$action.Expand()}else{$action.Collapse()}
  }elseif($item.get_Current().get_Name().Contains('[CardId=')){
    $action=$item.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern)
    if($action.Current.ToggleState -ne 'Off'){throw 'Card already selected'}
    $action.Toggle()
  }else{throw 'Unsupported control'}
  Start-Sleep -Milliseconds 320
}
function Invoke-Button([string]$label){Invoke-Control (Find-Control $label)}
function Read-Board([string]$phase){
  Invoke-Button '查看己方公开状态'
  Invoke-Button '固定当前文档'
  $text=''
  $page=1
  do {
    $header=(Find-Control '公开证据分页元数据（只读）' Edit).GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern)
    if(!$header.Current.IsReadOnly){throw 'Editable evidence header'}
    $raw=$header.Current.Value
    $meta=$raw | ConvertFrom-Json
    if($page -eq 1){$documentId=$meta.document_id}
    if(!$documentId -or $documentId -ne $meta.document_id){throw 'Public document changed'}
    if($meta.page -ne $page -or $meta.pages -gt 100){throw 'Invalid evidence page'}
    $area=Find-Control '己方公开证据 JSON（只读）' Edit
    if(!$area.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).Current.IsReadOnly){throw 'Editable public evidence'}
    $text+=$area.GetCurrentPattern([Windows.Automation.TextPattern]::Pattern).DocumentRange.GetText(-1)
    if($header.Current.Value -cne $raw){throw 'Page changed during read'}
    if($page -lt $meta.pages){Invoke-Button '下一页'}
    $page++
  }while($page -le $meta.pages)
  if($text.Length -ne $meta.utf16_length){throw "Incomplete public evidence $($text.Length) vs $($meta.utf16_length)"}
  $board=($text|ConvertFrom-Json).snapshot.observation
  if($board.players[0].class -ne $env:QA_CLASS -or !$board.players[0].power_used){throw 'Wrong hero or power action missing'}
  if(!$board -or $board.release.release_id -ne $env:QA_RELEASE -or $board.viewer -ne 'One'){throw "Unexpected public state $($text.Substring(0,[Math]::Min(300,$text.Length)))"}
  $json=ConvertTo-Json -InputObject $board -Depth 50 -Compress
  if($phase -eq 'before'){$script:saved=$json}elseif($script:saved -cne $json){throw 'Observation mismatch'}
  [IO.File]::WriteAllText("$env:QA_CASE\$phase.json",$text)
  Invoke-Button '返回牌桌'
}
foreach($cold in @($false,$true)){
  $start=New-Object Diagnostics.ProcessStartInfo
  $start.FileName=$env:QA_BINARY
  $start.WorkingDirectory=Split-Path $env:QA_BINARY
  $start.UseShellExecute=$false
  $app=[Diagnostics.Process]::Start($start)
  try {
    $token=[NativeQaReadOnlyToken]::Read($app.Id,$env:QA_BINARY,$app.StartTime.ToUniversalTime().ToFileTimeUtc())
    Write-Output "pid $($app.Id) medium $($token.integrityRid) cold $cold"
    if($token.integrityRid -ne 8192){throw "Process integrity $($token.error)"}
    Start-Sleep -Milliseconds 1800
    for($i=0;$i -lt 150;$i++){
      try {$handle=[NativeQaWindow]::Find($app.Id)}catch{if($i -eq 149){throw};Start-Sleep -Milliseconds 200;continue}
      if($handle -ne [IntPtr]::Zero){break}
      Start-Sleep -Milliseconds 200
    }
    if($handle -eq [IntPtr]::Zero){throw 'Window missing'}
    $window=[Windows.Automation.AutomationElement]::FromHandle($handle)
    Invoke-Button '动效与声音'
    Invoke-Button '全部静音'
    Invoke-Button '完成'
    Invoke-Button '卡组库'
    if(!$cold){
      Invoke-Button '关闭卡组库'
      Invoke-Button $pool
      Start-Sleep -Milliseconds 450
      Invoke-Button '选择我的卡组'
      $select=Find-Control '开局职业' ComboBox
      $select.SetFocus()
      $select.GetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern).Expand()
      Start-Sleep -Milliseconds 300
      (Find-Control $hero ListItem).GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Select()
      Start-Sleep -Milliseconds 350
      Invoke-Button '新建卡组'
      (Find-Control '卡组名称' Edit).GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).SetValue($name)
      Start-Sleep -Milliseconds 350
      Invoke-Button '保存到我的卡组'
      Start-Sleep -Milliseconds 600
      Invoke-Button '卡组库'
    }
    $search=(Find-Control '搜索卡组或卡牌' Edit).GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern)
    $search.SetValue($name)
    Start-Sleep -Milliseconds 400
    $null=Find-Control "预览卡组：$name"
    $null=Find-Control '编辑'
    Write-Output "library search and preview $name"
    Invoke-Button "选择卡组：$name"
    Invoke-Button '选择我的卡组'
    Invoke-Button '编辑当前卡组'
    if((Find-Control '卡组名称' Edit).GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).Current.Value -ne $name){throw 'Wrong selected deck'}
    Invoke-Button '返回牌桌'
    Invoke-Button '完成选择'
    if(!$cold){
      Invoke-Button '首页开始对局'
      $null=Find-Control '确认换牌'
      $buttons=$window.FindAll([Windows.Automation.TreeScope]::Descendants,[Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty,[Windows.Automation.ControlType]::Button))
      $card=$buttons | Where-Object {$_.get_Current().get_Name().Contains('[CardId=') -and $_.get_Current().get_IsEnabled() -and !$_.get_Current().get_Name().StartsWith('英雄技能')} | Select-Object -First 1
      Invoke-Control $card
      Invoke-Button '确认换牌 (1)'
      Invoke-Button '结束回合'

      Invoke-Control (Find-Control '英雄技能：' Button $true)
      Start-Sleep -Milliseconds 700
      Invoke-Button '回到首页'
      $null=Find-Control '开始新对局'
      Invoke-Button '继续对局'
      Invoke-Button '点击计时暂停'
      Invoke-Button '点击计时继续'
      $null=Find-Control '点击计时暂停'
      Invoke-Button '对局菜单'
      Read-Board 'before'
      Invoke-Button '对局菜单'
      Invoke-Button '保存对局'
      Start-Sleep -Milliseconds 600
      Invoke-Button '读取存档'
      Start-Sleep -Milliseconds 800
      Read-Board 'loaded'
      Invoke-Button '对局菜单'
      Invoke-Button '导出回放'
      Start-Sleep -Milliseconds 700
    }else{

      Invoke-Button '对局菜单'
      Invoke-Button '读取存档'
      Start-Sleep -Milliseconds 900
      Invoke-Button '对局菜单'
      Invoke-Button '对局菜单'
      Read-Board 'cold'
      Invoke-Button '对局菜单'
    }
    Invoke-Button '观看回放'
    foreach($step in @('下一步','上一步','跳到结尾','返回牌桌')){Invoke-Button $step}
    if(!(Test-Path -LiteralPath "$library\library.json" -PathType Leaf) -or @(Get-ChildItem -LiteralPath "$library\$pool\$hero" -Filter "$name-*.json" -File).Count -ne 1){throw 'Missing deck files'}
  }catch{
    Write-Output "Failure $($_.Exception.Message) $($_.ScriptStackTrace)"
    throw
  }finally{
    Start-Sleep -Milliseconds 400
    if($app.HasExited -or ![NativeQaWindow]::Close($app.Id) -or !$app.WaitForExit(20000) -or $app.ExitCode -ne 0){throw 'Normal close failed'}
    Write-Output "normal close $($app.Id) exit $($app.ExitCode)"
  }
}

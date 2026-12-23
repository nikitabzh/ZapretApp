$ErrorActionPreference='Stop'
try {
 Set-Location -LiteralPath $root
 if($action -ne 'menu'){$env:NO_UPDATE_CHECK='1'}
 $images=@("$root\bin\winws2.exe","$root\bin\winws.exe")
 $key='HKLM:\SYSTEM\CurrentControlSet\Services\zapret'
 function Processes {Get-CimInstance Win32_Process -Filter "Name='winws2.exe' OR Name='winws.exe'"}
 if(!(Test-Path -LiteralPath "$root\service.bat" -PathType Leaf)){throw 'Папка недоступна'}
 $svc=Get-CimInstance Win32_Service -Filter "Name='zapret'"
 if($action -eq 'menu'){& .\service.bat admin;exit $LASTEXITCODE}
 if($svc){
  if($svc.PathName -notmatch '^\s*(?:"([^"]+)"|(\S+))' -or ($Matches[1]+$Matches[2]) -notin $images){throw 'Служба из другой папки'}
  $installed=(Get-ItemProperty -LiteralPath $key -ErrorAction Stop).'zapret-discord-youtube'
 }
 $procs=@(Processes)
 if(@($procs|Where-Object {$_.ExecutablePath -notin $images}).Count){throw 'Обнаружена другая копия Zapret'}
 if($action -in 'auto','manual'){
  if(!$svc){throw 'Служба не установлена'}
  if($action -eq 'auto'){Set-Service zapret -StartupType Automatic}else{Set-Service zapret -StartupType Manual}
  exit 0
 }
 if($action -in 'test','dpi'){
  if($svc -or $procs.Count){throw 'Перед тестом нужно остановить процесс и удалить службу'}
  $src=[IO.File]::ReadAllText("$root\utils\test zapret.ps1")
  foreach($marker in @('$rootDir = Split-Path $PSScriptRoot','$testType = Read-TestType','$mode = Read-ModeSelection','$configNum++','finally {','Stop-Zapret')){
   if(!$src.Contains($marker)){throw 'Изменилась версия теста. Используй штатное меню'}
  }
  $src=$src.Replace('$rootDir = Split-Path $PSScriptRoot','$rootDir = $root').Replace('$testType = Read-TestType','$testType = "standard"').Replace('$mode = Read-ModeSelection','$mode = "all"; $batFiles = @($batFiles | Where-Object { $_.Name -match "^general[a-zA-Z0-9 ._()-]*\.bat$" })')
  if($action -eq 'dpi'){$src=$src.Replace('$testType = "standard"','$testType = "dpi"')}
  $globalStop='Get-Process -Name "winws", "winws2" -ErrorAction SilentlyContinue | Stop-Process -Force'
  if(!$src.Contains($globalStop)){throw 'Не поддерживается этот формат остановки теста'}
  $src=$src.Replace($globalStop,'Get-Process -Name "winws", "winws2" -ErrorAction SilentlyContinue | Where-Object { $_.Path -in $images } | Stop-Process -Force')
  $src=$src.Replace('-PassThru -WindowStyle Minimized','-PassThru -WindowStyle Hidden')
  $src=$src.Replace('$configNum++', 'if(Test-Path -LiteralPath "$work\cancel"){break}; $configNum++; [IO.File]::WriteAllText("$work\progress","$configNum/$($batFiles.Count) $($file.Name)")')
  $src=$src -replace '(?m)^\s*Wait-AnyKey\b[^\r\n]*',''
  $ErrorActionPreference='Continue'
  & ([scriptblock]::Create($src))
  exit 0
 }
 if($action -in 'stop','restart','remove','install'){
  if($svc -and $svc.State -ne 'Stopped'){Stop-Service zapret -ErrorAction Stop;(Get-Service zapret).WaitForStatus('Stopped','00:00:15')}
  foreach($p in $procs){
   if($svc -and $p.ProcessId -eq $svc.ProcessId){continue}
   $live=Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue
   if($live -and $live.Path -in $images){$live.Kill();if(!$live.WaitForExit(5000)){throw 'Не удалось остановить процесс'}}
  }
  if($action -eq 'remove'){
   if(!$svc){throw 'Нет службы'}
   & "$env:SystemRoot\System32\sc.exe" delete zapret
   exit $LASTEXITCODE
  }
  if($action -eq 'stop'){exit 0}
 }
 if($action -notin 'start','install','restart' -or $name -notmatch '^general[a-z0-9 ._()-]*\.bat$'){throw 'Недопустимая команда'}
 if(@(Processes).Count){throw 'Уже запущено'}
 $label=[IO.Path]::GetFileNameWithoutExtension($name)
 if($svc -and $installed -eq $label -and $action -ne 'install'){Start-Service zapret;exit 0}
 $encoding=[Text.Encoding]::GetEncoding(28591)
 $batch=$encoding.GetString([IO.File]::ReadAllBytes("$root\$name"))
 $launch=[regex]'(?im)^([ \t]*@?start[ \t]+(?:"[^"\r\n]*"[ \t]+)?)(?:/min[ \t]+)?(?="(?:%BIN%|%~dp0bin\\)winws2?\.exe")'
 if($launch.Matches($batch).Count -ne 1){throw 'Неизвестный формат стратегии'}
 $temp=Join-Path $root ('.zapret-'+[guid]::NewGuid()+'.bat')
 $file=[IO.File]::Open($temp,'CreateNew','Write','Read')
 try{
  $bytes=$encoding.GetBytes($launch.Replace($batch,'$1/b '))
  $file.Write($bytes,0,$bytes.Length);$file.Dispose()
  & $temp
 }finally{$file.Dispose();[IO.File]::Delete($temp)}
 Start-Sleep -Milliseconds 1800
 $started=@(Processes)
 if($started.Count -ne 1 -or $started[0].ExecutablePath -notin $images){throw 'Запуск не подтверждён'}
 if($action -eq 'install'){
  $p=$started[0]
  if($p.CommandLine -notmatch '^\s*(?:"[^"]+"|\S+)\s+(.+)$'){throw 'Нет параметров процесса'}
  $argsLine=$Matches[1]
  if($argsLine -notmatch '^--chdir\b'){$argsLine='--chdir '+$argsLine}
  $cmd='"'+$p.ExecutablePath+'" '+$argsLine
  $live=Get-Process -Id $p.ProcessId
  if($live.Path -notin $images){throw 'Путь процесса изменился'}
  $live.Kill();if(!$live.WaitForExit(5000)){throw 'Процесс занят'}
  if(!$svc){New-Service -Name zapret -BinaryPathName $cmd -StartupType Automatic|Out-Null}
  else{
   $res=Invoke-CimMethod -InputObject $svc -MethodName Change -Arguments @{PathName=$cmd;StartMode='Automatic'}
   if($res.ReturnValue -ne 0){throw "Ошибка службы $($res.ReturnValue)"}
  }
  Set-ItemProperty -LiteralPath $key -Name 'zapret-discord-youtube' -Value $label
  Start-Service zapret
 }
 exit 0
}catch{[IO.File]::WriteAllText("$work\error.txt",$_.Exception.Message);exit 1}

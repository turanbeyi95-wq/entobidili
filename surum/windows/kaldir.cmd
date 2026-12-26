@echo off
rem Entobi'yi ve komut yolundaki kaydını siler. Programlarınıza dokunmaz.
chcp 65001 >nul
setlocal
set "HEDEF=%LOCALAPPDATA%\Programs\Entobi"
powershell -NoProfile -ExecutionPolicy Bypass -Command "$k=[Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment'); $p=[string]$k.GetValue('Path','','DoNotExpandEnvironmentNames'); $k.SetValue('Path', (($p -split ';' | Where-Object { $_ -ne $env:HEDEF }) -join ';'), 'ExpandString'); [Environment]::SetEnvironmentVariable('ENTOBI_KURULUM', $null, 'User')"
del "%HEDEF%\entobi.exe" 2>nul
echo Entobi kaldırıldı.
pause
rem Betik kendini siler: (goto) çalışan betiği bitirir, satırın kalanı yine koşar.
(goto) 2>nul & del "%HEDEF%\kaldir.cmd" 2>nul & rmdir "%HEDEF%" 2>nul

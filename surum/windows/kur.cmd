@echo off
rem Entobi'yi kullanıcının program klasörüne kopyalar ve komut yoluna ekler; yönetici parolası istemez. Kaldırmak için: kaldir.cmd
chcp 65001 >nul
setlocal
set "HEDEF=%LOCALAPPDATA%\Programs\Entobi"
if not exist "%~dp0entobi.exe" (
    echo entobi.exe bulunamadı. Önce zip dosyasına sağ tıklayıp "Tümünü ayıkla" deyin, sonra kur.cmd dosyasını çıkan klasörden açın.
    pause
    exit /b 1
)
if not exist "%HEDEF%" mkdir "%HEDEF%"
copy /y "%~dp0entobi.exe" "%HEDEF%\entobi.exe" >nul
if errorlevel 1 (
    echo Kopyalanamadı: açık bir Entobi penceresi varsa kapatıp yeniden deneyin.
    pause
    exit /b 1
)
copy /y "%~dp0kaldir.cmd" "%HEDEF%\kaldir.cmd" >nul
rem Yolun içindeki değişken adları açılmadan okunup yazılır; son komut açık pencerelere değişikliği duyurur.
powershell -NoProfile -ExecutionPolicy Bypass -Command "$k=[Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment'); $p=[string]$k.GetValue('Path','','DoNotExpandEnvironmentNames'); if (($p -split ';') -notcontains $env:HEDEF) { $y = if ($p -eq '') { $env:HEDEF } elseif ($p.EndsWith(';')) { $p + $env:HEDEF + ';' } else { $p + ';' + $env:HEDEF }; $k.SetValue('Path', $y, 'ExpandString') }; [Environment]::SetEnvironmentVariable('ENTOBI_KURULUM', $null, 'User')"
if errorlevel 1 (
    echo Entobi kopyalandı ama komut yoluna eklenemedi. Tam yoluyla çalıştırabilirsiniz: "%HEDEF%\entobi.exe"
    pause
    exit /b 1
)
"%HEDEF%\entobi.exe" sürüm
echo Kuruldu: %HEDEF%
echo Yeni bir Komut İstemi penceresi açıp entobi yazın.
pause

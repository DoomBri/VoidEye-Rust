@echo off
setlocal EnableExtensions DisableDelayedExpansion
set "VOID_RELEASE_SOURCE=%~dp0VoidEye.exe"
set "VOID_RELEASE_HOME=%LOCALAPPDATA%\VoidEyeRust"
set "VOID_RELEASE_TARGET=%VOID_RELEASE_HOME%\VoidEye.exe"
if not exist "%VOID_RELEASE_SOURCE%" (
    echo VoidEye.exe was not found next to this installer.
    echo Extract the full release ZIP first.
    pause
    exit /b 1
)
if not exist "%VOID_RELEASE_HOME%" mkdir "%VOID_RELEASE_HOME%"
if not exist "%VOID_RELEASE_HOME%" goto failed
if /I "%VOID_RELEASE_SOURCE%"=="%VOID_RELEASE_TARGET%" goto register
copy /Y "%VOID_RELEASE_SOURCE%" "%VOID_RELEASE_HOME%\VoidEye.new.exe" >nul
if errorlevel 1 goto failed
if exist "%VOID_RELEASE_TARGET%" start "" /wait "%VOID_RELEASE_TARGET%" --exit
for /L %%N in (1,1,10) do (
    move /Y "%VOID_RELEASE_HOME%\VoidEye.new.exe" "%VOID_RELEASE_TARGET%" >nul 2>&1
    if not errorlevel 1 goto register
    timeout /t 1 /nobreak >nul
)
goto failed

:register
start "" /wait "%VOID_RELEASE_TARGET%" --enable-autostart
if errorlevel 1 goto failed
powershell.exe -NoProfile -NonInteractive -Command "$t=Get-ScheduledTask -TaskName 'VoidEyeRust-Logon' -ErrorAction SilentlyContinue; if ($t -and ($t.Actions.Execute -contains $env:VOID_RELEASE_TARGET)) { exit 0 }; exit 1" >nul 2>&1
if errorlevel 1 (
    echo Installed with Windows startup. Task Scheduler registration was unavailable.
) else (
    echo Installed. Task Scheduler will start Void Eye when you sign in.
)
start "" "%VOID_RELEASE_TARGET%" --wallpaper
pause
exit /b 0

:failed
echo Could not install Void Eye. Close any running copy and try again.
pause
exit /b 1

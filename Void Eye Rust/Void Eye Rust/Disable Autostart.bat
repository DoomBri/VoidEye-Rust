@echo off
setlocal EnableExtensions DisableDelayedExpansion
set "VOID_RELEASE_TARGET=%LOCALAPPDATA%\VoidEyeRust\VoidEye.exe"
if not exist "%VOID_RELEASE_TARGET%" set "VOID_RELEASE_TARGET=%~dp0VoidEye.exe"
if not exist "%VOID_RELEASE_TARGET%" (
    echo Void Eye was not found.
    pause
    exit /b 1
)
start "" /wait "%VOID_RELEASE_TARGET%" --disable-autostart
if errorlevel 1 (
    echo Could not disable autostart.
    pause
    exit /b 1
)
echo Void Eye autostart disabled.
pause

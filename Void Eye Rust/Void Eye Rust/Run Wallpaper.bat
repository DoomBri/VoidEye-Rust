@echo off
setlocal EnableExtensions DisableDelayedExpansion
set "VOID_RELEASE_TARGET=%LOCALAPPDATA%\VoidEyeRust\VoidEye.exe"

if not exist "%VOID_RELEASE_TARGET%" goto install

start "" /wait "%VOID_RELEASE_TARGET%" --enable-autostart
if errorlevel 1 goto failed
start "" "%VOID_RELEASE_TARGET%" --wallpaper
exit /b %errorlevel%

:install
if not exist "%~dp0Install Wallpaper.bat" goto missing
call "%~dp0Install Wallpaper.bat"
exit /b %errorlevel%

:missing
echo Install Wallpaper.bat was not found. Extract the full release ZIP first.
pause
exit /b 1

:failed
echo Could not enable Void Eye autostart.
pause
exit /b 1

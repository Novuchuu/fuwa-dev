@echo off
rem Plain console version of the installer build, kept for troubleshooting (the normal route is tools\updater.ps1).
rem Builds the Fuwa Dev installer and runs it, so the app is installed like any other Windows program:
rem Start menu entry, Desktop shortcut, and an uninstaller under Settings > Apps > Installed apps.
rem Run it again after the code in the app folder changes to install the new version over the old one.
rem Its history and logs are kept: they live in your user profile, not in the program folder.
setlocal
set "HERE=%~dp0..\"
set "APP=%HERE%app"
set "OUT=%APP%\src-tauri\target\release\bundle\nsis"
title Fuwa Dev installer
echo.
echo   Building the Fuwa Dev installer. This takes several minutes the first time.
echo   Leave this window open. The installer opens by itself when it is ready.
echo.
if exist "%USERPROFILE%\.cargo\bin\cargo.exe" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where npm >nul 2>nul
if errorlevel 1 goto nonode
where cargo >nul 2>nul
if errorlevel 1 goto norust
taskkill /im fuwa-dev.exe /f >nul 2>nul
cd /d "%APP%"
if exist "node_modules\.bin\tauri.cmd" goto havemods
call npm ci
if errorlevel 1 goto fail
:havemods
if exist "%OUT%\*-setup.exe" del /q "%OUT%\*-setup.exe"
call npm run tauri build -- --bundles nsis
if errorlevel 1 goto fail
set "SETUP="
for %%f in ("%OUT%\*-setup.exe") do set "SETUP=%%f"
if not defined SETUP goto fail
copy /y "%SETUP%" "%HERE%Fuwa Dev Setup.exe" >nul
echo.
echo   Done. Opening the installer. A copy is saved next to this file as "Fuwa Dev Setup.exe".
start "" "%SETUP%"
exit /b 0

:nonode
echo   Node.js was not found. Install it from https://nodejs.org and run this file again.
pause
exit /b 1

:norust
echo   Rust was not found. Install it from https://rustup.rs and run this file again.
pause
exit /b 1

:fail
echo.
echo   The installer could not be built. The reason is in the text above; copy it if you want help with it.
echo.
pause
exit /b 1

@echo off
rem Rebuilds Fuwa Dev after the code in the app folder has changed and installs the new version.
rem The same thing as Settings > Updates inside the app.
start "" conhost.exe --headless powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "%~dp0tools\updater.ps1"

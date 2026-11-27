@echo off
rem Builds Fuwa Dev from the app folder and installs it, in a small window that shows the steps.
rem Run it again any time to install a newer build over the old one; your data is kept.
rem tools\install-plain.bat does the same in a console window, for troubleshooting.
start "" powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "%~dp0tools\updater.ps1"

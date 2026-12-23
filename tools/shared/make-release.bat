@echo off
rem Makes a GitHub release in one go: gets the latest code from GitHub, builds both apps (build-all.bat), and
rem publishes them as a release with the notes from CHANGELOG.md. It asks before publishing anything.
rem The release includes SHA256SUMS.txt.minisig. That signature is checked before anything is uploaded.
rem
rem   make-release.bat APPDIR           get the code, build, publish
rem   make-release.bat APPDIR nobuild   publish what's already in release\<version> (when build-all.bat just ran)
rem
rem Needs, once: Git and the GitHub CLI (winget install Git.Git GitHub.cli), and signing in (this asks).
rem See RELEASING.md.
setlocal
set "HERE=%~1"
set "MODE=%~2"
if "%HERE%"=="" (
  echo usage: make-release.bat APPDIR [nobuild]
  exit /b 2
)
if "%HERE:~-1%"=="\" set "HERE=%HERE:~0,-1%"
for /f "usebackq delims=" %%L in (`powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0read-manifest.ps1" -AppRoot "%HERE%"`) do set "MANIFEST=%%L"
for /f "tokens=1,2,3 delims=|" %%a in ("%MANIFEST%") do (
  set "SLUG=%%a"
  set "NAME=%%b"
  set "REPO=%%c"
)
if not defined SLUG (
  echo   Could not read fuwa-app.json next to this script's app folder.
  exit /b 1
)
set "REL=%HERE%\release"
title %NAME%: make a release
cd /d "%HERE%"

rem ---------- tools ----------
where git >nul 2>nul
if errorlevel 1 (
  echo   Git isn't installed. Install it and the GitHub CLI with:
  echo       winget install Git.Git GitHub.cli
  echo   then close this window and run this again.
  goto fail
)
where gh >nul 2>nul
if errorlevel 1 (
  echo   The GitHub CLI isn't installed. Install it with:
  echo       winget install GitHub.cli
  echo   then close this window and run this again.
  goto fail
)
gh auth status >nul 2>nul
if errorlevel 1 (
  echo   Sign in to GitHub first. A code appears below; your browser opens to enter it.
  echo.
  gh auth login --hostname github.com --git-protocol https --web
  if errorlevel 1 goto fail
)
gh auth setup-git >nul 2>nul

rem ---------- the code: this folder follows GitHub's main branch ----------
if not exist "%HERE%\.git" (
  echo   First time: linking this folder to GitHub. Your files, signing key and builds stay as they are.
  git init -q -b main
  git remote add origin https://github.com/%REPO%.git
)
echo   Getting the latest code from GitHub...
git fetch -q origin main
if errorlevel 1 (
  echo   Couldn't reach GitHub. Check the internet connection.
  goto fail
)
git rev-parse -q --verify HEAD >nul 2>nul
if errorlevel 1 git reset -q origin/main
set "CHANGED="
for /f "delims=" %%f in ('git status --porcelain --untracked-files=no') do set "CHANGED=1"
if defined CHANGED (
  echo.
  echo   These files here are different from GitHub:
  git status --short --untracked-files=no
  echo.
  echo   A release must be built from exactly what's on GitHub.
  choice /m "  Replace them with GitHub's version"
  if errorlevel 2 goto fail
  git reset -q --hard origin/main
) else (
  git merge -q --ff-only origin/main
  if errorlevel 1 git reset -q --hard origin/main
)
for /f "delims=" %%s in ('git rev-parse HEAD') do set "SHA=%%s"

rem ---------- the version ----------
set "VER="
for /f "delims=" %%v in ('node -p "require('./app/package.json').version"') do set "VER=%%v"
if not defined VER (
  echo   Couldn't read the version from app\package.json.
  goto fail
)
gh release view v%VER% --repo %REPO% >nul 2>nul
if not errorlevel 1 (
  echo.
  echo   Version %VER% is already released on GitHub. Bump the version first ^(RELEASING.md, step 1^).
  goto fail
)
set "REL=%HERE%\release\%VER%"
if not exist "%REL%" mkdir "%REL%"
set "NOTES=%REL%\notes.md"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0release-notes.ps1" -AppRoot "%HERE%" -Version %VER% -Out "%NOTES%"
if errorlevel 1 (
  echo   CHANGELOG.md has no section for %VER% yet. Add one first ^(RELEASING.md, step 2^).
  goto fail
)

rem ---------- build ----------
if /i not "%MODE%"=="nobuild" (
  call "%HERE%\build-all.bat" nopause
  if errorlevel 3 (
    echo   Stopped: the APK was signed with the TEST key ^(signing\ is missing^). Nothing was published.
    goto fail
  )
  if errorlevel 1 goto fail
)
for %%f in ("%SLUG%-%VER%-setup.exe" "%SLUG%-%VER%.apk" "SHA256SUMS.txt" "SHA256SUMS.txt.minisig") do (
  if not exist "%REL%\%%~f" (
    echo   %%~f is missing from release\%VER%. Run without "nobuild" to build it.
    goto fail
  )
)
call "%~dp0sign-sums.bat" "%HERE%" "%REL%" verify
if errorlevel 1 goto fail
python3 "%~dp0verify_release.py" "%HERE%" "%REL%"
if errorlevel 1 goto fail
if exist "%HERE%\apk\test-key-signing" (
  echo   The APK in release\%VER% was signed with the TEST key. Nothing was published.
  goto fail
)
findstr /c:"No release key found" "%HERE%\apk\build-log.txt" >nul 2>nul
if not errorlevel 1 (
  echo   The APK in release\%VER% was signed with the TEST key. Nothing was published.
  goto fail
)

rem ---------- publish ----------
echo.
echo   Ready: %NAME% %VER%
echo     release\%VER%\%SLUG%-%VER%-setup.exe
echo     release\%VER%\%SLUG%-%VER%.apk
echo     release\%VER%\SHA256SUMS.txt
echo     release\%VER%\SHA256SUMS.txt.minisig
echo   Notes: release\%VER%\notes.md  ^(from CHANGELOG.md^)
echo   Code: %SHA:~0,7% on main
echo.
choice /m "  Publish it on GitHub now"
if errorlevel 2 (
  echo   Not published. Run "make-release.bat nobuild" when you're ready.
  goto fail
)
gh release create v%VER% --repo %REPO% --target %SHA% --title "%NAME% %VER%" --notes-file "%NOTES%" "%REL%\%SLUG%-%VER%-setup.exe" "%REL%\%SLUG%-%VER%.apk" "%REL%\SHA256SUMS.txt" "%REL%\SHA256SUMS.txt.minisig"
if errorlevel 1 goto fail
echo.
echo   Published: https://github.com/%REPO%/releases/tag/v%VER%
echo.
pause
exit /b 0

:fail
echo.
pause
exit /b 1

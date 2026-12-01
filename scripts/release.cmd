@echo off
setlocal enabledelayedexpansion

:: ============================================================
:: LangCaret Parameterless Release Script
:: Location: scripts\release.cmd
:: Usage: Run with no arguments to increment the latest vX.Y.Z
::        tag, create & push it, and run release_watch.cmd.
:: ============================================================

set "SCRIPT_DIR=%~dp0"
set "REPO_DIR=%SCRIPT_DIR%.."

pushd "%REPO_DIR%"

for /f "usebackq tokens=*" %%t in (`powershell -NoProfile -Command "$tags = git tag -l 'v*' --sort=-v:refname; $latest = ($tags | Select-Object -First 1); if ($latest -match '^v(\d+)\.(\d+)\.(\d+)$') { 'v' + $matches[1] + '.' + $matches[2] + '.' + ([int]$matches[3] + 1) } else { 'v0.1.0' }"`) do (
    set "NEXT_TAG=%%t"
)

if not defined NEXT_TAG (
    echo [ERROR] Could not determine next release tag.
    popd
    exit /b 1
)

echo [RELEASE] Creating tag %NEXT_TAG%...
git tag "%NEXT_TAG%"
if not "%ERRORLEVEL%"=="0" (
    echo [ERROR] Failed to create tag %NEXT_TAG%.
    popd
    exit /b 1
)

echo [RELEASE] Pushing tag %NEXT_TAG%...
git push origin "%NEXT_TAG%"
if not "%ERRORLEVEL%"=="0" (
    echo [ERROR] Failed to push tag %NEXT_TAG%.
    popd
    exit /b 1
)

popd
call "%SCRIPT_DIR%release_watch.cmd" "%NEXT_TAG%"
exit /b %ERRORLEVEL%

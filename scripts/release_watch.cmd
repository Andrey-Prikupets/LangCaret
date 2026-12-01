@echo off
setlocal enabledelayedexpansion

:: ============================================================
:: LangCaret CI Run Watcher and Release Binary Downloader
:: Location: scripts\release_watch.cmd
:: Usage: scripts\release_watch.cmd [tag]
::        Waits for GitHub Actions release.yml to complete for
::        the given tag (or latest v* tag) and downloads LangCaret.exe
::        into dist\LangCaret.exe.
:: ============================================================

set "SCRIPT_DIR=%~dp0"
set "REPO_DIR=%SCRIPT_DIR%.."
set "DIST_DIR=%REPO_DIR%\dist"
set "TEMP_DL_DIR=%DIST_DIR%\temp_dl"

where gh >nul 2>&1
if not "%ERRORLEVEL%"=="0" (
    if exist "C:\Program Files\GitHub CLI\gh.exe" (
        set "PATH=C:\Program Files\GitHub CLI;%PATH%"
    )
)

pushd "%REPO_DIR%"

:: Use token from .git\credentials (if present) or repo owner's gh token locally
for /f "usebackq tokens=*" %%o in (`powershell -NoProfile -Command "$u = (git remote get-url origin); if ($u -match 'github\.com[:/]([^/]+)/') { $matches[1] }" 2^>nul`) do (
    set "REPO_OWNER=%%o"
)
if exist "%REPO_DIR%\.git\credentials" (
    for /f "usebackq tokens=*" %%k in (`powershell -NoProfile -Command "$c = Get-Content '%REPO_DIR%\.git\credentials' -ErrorAction SilentlyContinue; foreach ($l in $c) { if ($l -match 'https://[^:]+:([^@]+)@github\.com') { $matches[1]; break } }" 2^>nul`) do (
        set "GH_TOKEN=%%k"
    )
)
if not defined GH_TOKEN if defined REPO_OWNER (
    for /f "usebackq tokens=*" %%k in (`gh auth token --user "!REPO_OWNER!" 2^>nul`) do (
        set "GH_TOKEN=%%k"
    )
)

set "TAG=%~1"
if "%TAG%"=="" (
    for /f "usebackq tokens=*" %%t in (`git tag -l "v*" --sort=-v:refname 2^>nul`) do (
        if "!TAG!"=="" set "TAG=%%t"
    )
)

if "%TAG%"=="" (
    echo [ERROR] No tag specified and no v* tags found.
    popd
    exit /b 1
)

echo.
echo ============================================================
echo  LANGCARET -- RELEASE BUILD MONITOR (%TAG%)
echo ============================================================
echo [CI] Pausing 6 seconds to let GitHub Actions trigger...
timeout /t 6 /nobreak >nul 2>&1

:: Resolve commit SHA for the tag
set "COMMIT_SHA="
for /f "usebackq tokens=*" %%c in (`git rev-list -n 1 "%TAG%" 2^>nul`) do (
    set "COMMIT_SHA=%%c"
)

:: Query workflow run ID for release.yml on this tag/commit
set "RUN_ID="
for /f "usebackq tokens=*" %%i in (`gh run list --workflow "release.yml" --branch "%TAG%" --limit 1 --json databaseId -q ".[0].databaseId" 2^>nul`) do (
    set "RUN_ID=%%i"
)

if "!RUN_ID!"=="" if defined COMMIT_SHA (
    for /f "usebackq tokens=*" %%i in (`gh run list --workflow "release.yml" --commit "!COMMIT_SHA!" --limit 1 --json databaseId -q ".[0].databaseId" 2^>nul`) do (
        set "RUN_ID=%%i"
    )
)

:: Retry once after a short pause in case Actions dispatch is pending
if "!RUN_ID!"=="" (
    timeout /t 4 /nobreak >nul 2>&1
    for /f "usebackq tokens=*" %%i in (`gh run list --workflow "release.yml" --branch "%TAG%" --limit 1 --json databaseId -q ".[0].databaseId" 2^>nul`) do (
        set "RUN_ID=%%i"
    )
)

if "!RUN_ID!"=="" if defined COMMIT_SHA (
    for /f "usebackq tokens=*" %%i in (`gh run list --workflow "release.yml" --commit "!COMMIT_SHA!" --limit 1 --json databaseId -q ".[0].databaseId" 2^>nul`) do (
        set "RUN_ID=%%i"
    )
)

if "!RUN_ID!"=="" (
    echo [ERROR] No GitHub Actions run detected for %TAG%. Ensure the tag was pushed and 'gh' is authenticated.
    popd
    exit /b 1
)

echo [CI] Workflow run ID detected: %RUN_ID%
echo [CI] Watching run %RUN_ID% until completion...
gh run watch %RUN_ID% --exit-status
set "WATCH_STATUS=%ERRORLEVEL%"

if not "%WATCH_STATUS%"=="0" (
    echo.
    echo ============================================================
    echo [ERROR] Workflow run %RUN_ID% FAILED or was CANCELLED!
    echo ============================================================
    echo [CI] Fetching failure log:
    call gh run view %RUN_ID% --log-failed
    popd
    exit /b %RUN_ID%
)

echo [CI] Workflow %RUN_ID% succeeded! Downloading LangCaret.exe for %TAG%...

if exist "%TEMP_DL_DIR%" rd /s /q "%TEMP_DL_DIR%" >nul 2>&1
mkdir "%TEMP_DL_DIR%" >nul 2>&1

gh release download "%TAG%" --pattern "LangCaret.exe" --dir "%TEMP_DL_DIR%" --clobber >nul 2>&1
if not "%ERRORLEVEL%"=="0" (
    echo [CI] Release download fallback: trying Actions artifact download for run %RUN_ID%...
    gh run download %RUN_ID% --dir "%TEMP_DL_DIR%"
)
if not "%ERRORLEVEL%"=="0" (
    echo [ERROR] Binary download failed for %TAG% (run %RUN_ID%).
    if exist "%TEMP_DL_DIR%" rd /s /q "%TEMP_DL_DIR%" >nul 2>&1
    popd
    exit /b 2
)

if not exist "%DIST_DIR%" mkdir "%DIST_DIR%" >nul 2>&1
copy /y "%TEMP_DL_DIR%\LangCaret.exe" "%DIST_DIR%\LangCaret.exe" >nul
if not "%ERRORLEVEL%"=="0" (
    echo [ERROR] LangCaret.exe was not found in downloaded release assets.
    if exist "%TEMP_DL_DIR%" rd /s /q "%TEMP_DL_DIR%" >nul 2>&1
    popd
    exit /b 3
)

if exist "%TEMP_DL_DIR%" rd /s /q "%TEMP_DL_DIR%" >nul 2>&1

echo ============================================================
echo [SUCCESS] Built binary downloaded to %DIST_DIR%\LangCaret.exe
echo ============================================================

popd
exit /b 0

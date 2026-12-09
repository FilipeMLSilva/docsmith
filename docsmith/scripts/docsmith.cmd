@echo off
rem Runs the bundled Windows x64 docsmith binary; falls back to docsmith on PATH.
set "BIN=%~dp0docsmith-windows-x64.exe"
if exist "%BIN%" (
  "%BIN%" %*
  exit /b %ERRORLEVEL%
)
where docsmith >nul 2>nul
if %ERRORLEVEL%==0 (
  docsmith %*
  exit /b %ERRORLEVEL%
)
echo docsmith: no binary bundled for windows here (looked for %BIN%). 1>&2
echo Build one from the repository root with Rust installed: cargo install --path cli 1>&2
exit /b 127

@echo off
setlocal
cd /d "%~dp0"
rem Optional machine-specific setup is kept out of version control.
if exist "%~dp0build-local.cmd" (
    call "%~dp0build-local.cmd"
    if errorlevel 1 exit /b 1
)
cargo build --locked %*
exit /b %errorlevel%

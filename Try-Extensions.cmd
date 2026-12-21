@echo off
setlocal
cd /d "%~dp0"
python -B tests\extensions\demo.py %*
if errorlevel 1 (
    pause
    exit /b 1
)

@echo off
setlocal
cd /d "%~dp0"
call Try-Extensions.cmd --agent %*

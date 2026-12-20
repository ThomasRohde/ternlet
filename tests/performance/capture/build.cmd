@echo off
setlocal
set "vswhere=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not defined VSCMD_VER (
    for /f "usebackq delims=" %%i in (`"%vswhere%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do call "%%i\VC\Auxiliary\Build\vcvars64.bat" >nul
)
if /i not "%VSCMD_ARG_TGT_ARCH%"=="x64" (
    echo Use an x64 Visual Studio Developer Command Prompt with the Windows 10 SDK.
    exit /b 1
)
pushd "%~dp0..\..\.." || exit /b 1
if not exist target\performance mkdir target\performance
cl.exe /nologo /std:c++17 /EHsc /O2 /W4 /DUNICODE /D_UNICODE ^
    /Fotarget\performance\observe.obj /Fetarget\performance\observe.exe ^
    tests\performance\capture\observe.cpp d3d11.lib dxgi.lib dwmapi.lib user32.lib windowsapp.lib
set "result=%ERRORLEVEL%"
popd
exit /b %result%

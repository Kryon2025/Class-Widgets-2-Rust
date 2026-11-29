@echo off
rem 在 MSVC + Windows SDK 环境下运行 cargo
set "PATH=C:\Users\Kryon\.cargo\bin;%PATH%"
call "D:\Visual Studio Community\VC\Auxiliary\Build\vcvars64.bat" >nul 2>&1
if errorlevel 1 (
    echo [vsenv] vcvars64.bat failed
    exit /b 1
)
rem vcvars 未识别 F:\Windows Kits（SDK 装在非默认盘），手动补齐
set "SDKROOT=F:\Windows Kits\10"
set "SDKVER=10.0.26100.0"
set "LIB=%SDKROOT%\Lib\%SDKVER%\um\x64;%SDKROOT%\Lib\%SDKVER%\ucrt\x64;%LIB%"
set "INCLUDE=%SDKROOT%\Include\%SDKVER%\um;%SDKROOT%\Include\%SDKVER%\ucrt;%SDKROOT%\Include\%SDKVER%\shared;%INCLUDE%"
cd /d "%~dp0.."
cargo %*

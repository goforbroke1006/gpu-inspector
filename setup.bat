@echo off
rem Prepare a Windows machine for building gpu-inspector (windows-64).
setlocal
cd /d "%~dp0"

where rustup >nul 2>nul
if errorlevel 1 (
    echo error: rustup not found. Install it from https://rustup.rs
    exit /b 1
)

rustup target add x86_64-pc-windows-msvc || exit /b 1

where link >nul 2>nul
if errorlevel 1 (
    echo warning: MSVC linker not found in PATH. Install "Visual Studio Build Tools" with the
    echo          "Desktop development with C++" workload, or run from a Developer Command Prompt.
)

cargo generate-lockfile || exit /b 1
cargo fetch --locked || exit /b 1

echo Setup complete.
endlocal

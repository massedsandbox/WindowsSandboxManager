@echo off
setlocal
cd /d "%~dp0.."
if not exist "out\CSharp\WindowsSandboxManager.exe" (
  echo C# companion not found. Run build-csharp.cmd first.
  exit /b 1
)
if not exist "out\Rust\backend" mkdir "out\Rust\backend"
copy /y "out\CSharp\WindowsSandboxManager.exe" "out\Rust\backend\WindowsSandboxManager.exe" > nul
if errorlevel 1 exit /b 1
rustc --version
if errorlevel 1 exit /b 1
rustup target add x86_64-pc-windows-msvc
if errorlevel 1 exit /b 1
pushd Rust
rustc --edition=2021 --target x86_64-pc-windows-msvc -C opt-level=s -C panic=abort -C "link-arg=src\app.res" -o "..\out\Rust\WindowsSandboxManagerRust.exe" "src\main.rs"
if errorlevel 1 exit /b 1
popd
copy /y "ci\RUN_RUST.txt" "out\Rust\README.txt" > nul
if errorlevel 1 exit /b 1
exit /b 0

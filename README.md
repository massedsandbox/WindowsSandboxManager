# Windows Sandbox Manager

Two independent builds: Rust 3.0 preview and original C# 2.18.
GitHub Actions builds both Windows x64 executables in separate artifacts.
Rust uses Windows APIs and DISM, not PowerShell or managed backend.
CI verifies PE headers, image parser, LAB TSV and read-only WMI OS query.
Real Hyper-V VM deployment and isolation require testing on a Windows host.
See ci/RUN_RUST.txt for preview limitations.

WSM Rust 3.0 independent preview. Native Win32 + WMI COM + Virtdisk + WinHTTP.
No CSharp backend. Build ci/build-rust.cmd on Windows with Rust MSVC.
See ci/RUN_RUST.txt for limitations and runtime requirements.

Release candidate: preparation cancellation is visible on every tab; the VM profile is pinned while a worker runs. After guest setup starts, the Windows profile offers Stop VM setup (explicit emergency power-off, files preserved). Tools has read-only Hyper-V readiness and selected VM folder; Settings copies last operation and error. Physical Hyper-V setup remains unverified. No changes to C# or host disk mounting policy.

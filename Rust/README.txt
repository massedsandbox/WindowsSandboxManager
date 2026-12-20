WSM Rust 3.0 independent preview. Native Win32 + WMI COM + Virtdisk + WinHTTP.
No CSharp backend. Build ci/build-rust.cmd on Windows with Rust MSVC.
See ci/RUN_RUST.txt for limitations and runtime requirements.

Release candidate: preparation cancellation is visible on every tab; the VM profile is pinned while a worker runs. After guest setup starts, the Windows profile offers Stop VM setup (explicit emergency power-off, files preserved). Tools has read-only Hyper-V readiness and selected VM folder; Settings copies last operation and error. Physical Hyper-V setup remains unverified. No changes to C# or host disk mounting policy.

Ready-made VHDX: choose a Windows profile, Get ready-made VHDX, enter a trusted direct HTTPS URL and publisher SHA-256, then Download & prepare VM (requires explicit UAC). No built-in official VHDX URLs are verified for these profiles. Checks declared size, disk reserve, signature and SHA-256, rejects cross-publisher redirects, validates standalone VHDX metadata through Hyper-V and moves the downloaded file (no multi-GiB duplicate, no host mount). VM remains off; first launch before marking ready uses network and selected integration disabled. Verify architecture, Windows edition/build and licensing inside guest; Gen 2/UEFI x64 media and virtual TPM for Windows 11 required. Existing profiles never overwritten. Partial downloads are removed, verified downloads and incomplete profiles preserved on later failure. Hash verification can now be cancelled. Fixed and dynamic images keep their original capacity; the monitored host budget is not a hard quota.

RC3: per-button hover transitions and guaranteed final repaint after quick mouse movement; all fade states cleared on tab changes, focus loss and animation toggle. A single timer runs only while fades are active. Other VM features unchanged.

RC4: window background clips child controls; navigation animation invalidates only the previous and current sidebar accent rectangles. Tab visibility and child layout repaints are queued without synchronous per-window redraws. Regression smoke test checks the actual Win32 update region and child visibility. Other VM features unchanged.

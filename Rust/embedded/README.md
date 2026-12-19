# Compatibility observer

`Observer_CSharp_v2.18.exe` is the unchanged Windows Sandbox Manager C# 2.18
release executable from the project's own [v3.1 release](https://github.com/massedsandbox/WindowsSandboxManager/releases/tag/v3.1).
Its source is in `CSharp/`. It is embedded unchanged at compile time to preserve
the exact already-published functionality; it is not compressed, patched, signed
or executed on the host by the Rust launcher.

- Size: 458240 bytes.
- SHA-256: `e46b141c238165558143d21851e410ac254d3e9b0e7d792dd3bca062c7b08615`.
- Used only for the explicitly selected C# compatibility Sandbox LAB mode.
- A dedicated session folder containing only this binary is mapped read-only
  as C:\WSMObserver; Windows Sandbox starts it with `--guest-lab`.
- Windows code integrity and Smart App Control still govern execution. If
  Windows blocks it, use the Windows audit mode; do not weaken policy.
- C# observer requires clicking **Start watching** after the window opens.

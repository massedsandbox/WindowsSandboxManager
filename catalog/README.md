# WSM Image Catalog

This public manifest contains metadata and Microsoft ISO references, **not Windows VHDX files**. No authorized ready-made VHDX URL is configured for these editions.

In the Rust launcher, choose WSM Image Catalog and one of the three editions. Save a trusted direct HTTPS URL (no query credentials) and SHA-256 from the authorized publisher, then download and prepare a powered-off VM. A previously downloaded app-owned VHDX can be reused after rechecking its complete SHA-256. Verify Windows build and license in the guest, mark setup complete only after shutting down.

For your own backup, install Windows inside Hyper-V, complete setup, shut down, and mark ready. Export your ready standalone VHDX and SHA-256 from the catalog. This is an explicit additional file copy; it may contain guest data. Upload only where you have permission and only if the license permits the intended distribution. WSM never uploads Windows disks automatically.

The public metadata is for documentation; the launcher stores per-edition entries locally and does not poll the repository. HTTPS, digest, standalone Hyper-V metadata, free-space and isolation checks are retained; no host virtual-disk mounting.

# WSM Image Catalog

This public manifest contains metadata and Microsoft ISO references, **not Windows VHDX files**. No authorized ready-made VHDX URL is configured for these editions.

In the Rust launcher, choose WSM Image Catalog and one of the three editions. Save a trusted direct HTTPS URL (no query credentials) and SHA-256 from the authorized publisher, then download and prepare a powered-off VM. A previously downloaded app-owned VHDX can be reused after rechecking its complete SHA-256. Verify Windows build and license in the guest, mark setup complete only after shutting down.

For your own backup, install Windows inside Hyper-V, complete setup, shut down, and mark ready. Export your ready standalone VHDX and SHA-256 from the catalog. This is an explicit additional file copy; it may contain guest data. Upload only where you have permission and only if the license permits the intended distribution. WSM never uploads Windows disks automatically.

RC10 reads the public manifest **only on user request** via GitHub Pages, falling back to the same files under `main/docs/catalog` if Pages is unavailable. The launcher checks edition, x64, generation 2, exact byte count and SHA-256, rejects redirects for manifest requests, and asks before downloading/preparing a VM. An unavailable entry never starts a download. Local sources are still supported.

To publish a genuinely authorized ready VHDX, set that edition's `ready_vhdx` in `images.json` to an object containing `url` (stable direct HTTPS), `bytes` (exact file size), and `sha256` (publisher's 64-digit digest). Run `python ci/sync-catalog.py` and commit the manifest and generated `docs/catalog/*.txt` together. The site and launcher use these same tiny manifests. Do not publish personal guest files or images lacking distribution rights.

GitHub Pages publishes the main branch /docs folder. Keep the configured publishing source; no custom deployment workflow is needed. HTTPS, digest, standalone Hyper-V metadata, free-space and isolation checks are retained; no host virtual-disk mounting.

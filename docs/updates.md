# Browserust updates

**Upgrading from 2.3.0 or earlier?** Those builds contain no updater. Close Browserust and run the [new installer](https://github.com/veki34715-create/browserust/releases/latest) once. Use the same install location to keep your existing setup. The first automatic update happens when a newer signed release is available.

## What happens at startup

Regular launches check the latest stable GitHub release. **Settings → About Browserust** shows the installed version, check status, a **Check now** button and a **Check on startup** switch. Temporary and fresh sessions skip the automatic check. Offline checks leave the current version in place.

- **Windows x64** downloads the verified application executable automatically. A fast download starts the updated version immediately. If it takes longer, the browser opens normally and finishes updating in the background. Reopen Browserust after that session to run the new build. The previous executable is kept beside the application as `browserust.exe.previous`. Updating the executable leaves your local profile and installer registration alone. The Windows installed apps list can still show the last installer version.
- **macOS and Ubuntu** use system packages. When a new release is found, choose **Download update** or **Later**. Close Browserust and run the downloaded package to finish. Windows also offers its installer if automatic replacement is unavailable, for example in a read-only install directory.

Use the EXE installer, PKG or DEB for a manual installation. The Windows BIN and `browserust.update` files are for the built-in updater.

## How verification works

The updater requests `browserust.update` over HTTPS from this repository's latest release. The first 64 bytes are an Ed25519 signature over the remaining JSON. Browserust checks it against the public key embedded at build time and requires a strictly newer numeric version. It constructs download URLs from the repository, version and known filenames. Windows checks the replacement against the signed SHA-256 digest in memory and again on disk before swapping it in. If the swap fails it attempts to restore the previous executable.

The system installer fallback downloads a package through the browser. Check the SHA-256 published with the release before manual installation. The updater signature is separate from Windows publisher signing or Apple notarization.

## Publishing a stable release

1. Bump the Cargo and packaging versions. Build the exact release commit with the Desktop workflow. Check all jobs and collect the Windows EXE installer, Windows BIN payload, two Mac PKGs and Ubuntu DEB in one directory.
2. On the release machine run `node tools/sign-release.cjs <directory>` from the repository root with Node 22 or newer. The signing key lives outside the repository in `~/.browserust-releases/ed25519.pem`. Keep a secure backup offline. The script checks the public key before signing. Never put the private key in source, artifacts or a release.
3. Attach the five files, `browserust.update`, `SHA256SUMS.txt` and the optional tab export helper ZIP to a draft against the release commit. Compare uploaded digests with local files before publishing as latest. Never replace a signed executable without a version bump.
4. From the released source run `cargo test --locked updates::tests::published_feed -- --ignored` to check the live channel, including the Windows download, without installing anything.

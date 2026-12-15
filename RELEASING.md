# Releasing NoBSPdf

Releases are built in GitHub Actions ([release.yml](.github/workflows/release.yml)):
`nbpdf-<version>-windows-x64.exe` and `nbpdf-<version>-windows-arm64.exe`, plus
`SHA256SUMS.txt`. Each is built and tested natively, on `windows-latest` and on
GitHub's `windows-11-arm` runner. [ci.yml](.github/workflows/ci.yml) builds and
tests every push to `main` on both.

## PDFium

The exe carries PDFium inside it (see [build.rs](build.rs)). The pinned build,
its tag and the SHA-256 of each archive are in
[fetch-pdfium.ps1](fetch-pdfium.ps1); the script downloads only from
`github.com/bblanchon/pdfium-binaries/releases` and refuses a file whose hash
doesn't match. To move to a newer PDFium:

1. Pick a release on [bblanchon/pdfium-binaries](https://github.com/bblanchon/pdfium-binaries/releases).
2. Get the hashes: `gh api repos/bblanchon/pdfium-binaries/releases/tags/chromium/NNNN --jq '.assets[] | .name + " " + .digest'`.
3. Update `$Tag` and the two hashes in `fetch-pdfium.ps1`, and the version in
   [THIRD-PARTY.md](THIRD-PARTY.md).
4. `pwsh ./fetch-pdfium.ps1`, `cargo test --release`, and check the DLL's
   imports (below).

## No VC++ runtime

The C runtime is linked statically ([.cargo/config.toml](.cargo/config.toml)),
and pdfium.dll imports only KERNEL32, ADVAPI32, GDI32 and USER32. So the exe
needs no VC++ redistributable and the winget manifest has no `Dependencies`.
Check that it stays that way: `dumpbin /dependents` on `nbpdf.exe` and on
`vendor\pdfium-<arch>\bin\pdfium.dll` must list no `VCRUNTIME140.dll`,
`MSVCP140.dll` or `api-ms-win-crt-*`.

## Cut a release

1. Bump `version` in `Cargo.toml`, run `cargo build` so `Cargo.lock` follows, and
   commit to `main`.
2. Do either of these:
   - In GitHub: **Actions > Release > Run workflow**, on `main`, tick **publish**
     (`gh workflow run release.yml -f publish=true`).
   - Or push a tag: `git tag v0.2.0 && git push origin v0.2.0`.

A manual run without **publish** only builds, which is a safe way to test the pipeline.

## winget

- **The first version** goes in by hand: fill in `@VERSION@`, `@DATE@`,
  `@SHA256_X64@` and `@SHA256_ARM64@` in [packaging/winget](packaging/winget)
  (the hashes are in the release's `SHA256SUMS.txt`), put the three files under
  `manifests/f/floatingsidewal/NoBSPdf/<version>/` in a fork of
  [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs), and open a
  pull request. `winget validate --manifest <folder>` checks them first.
- **After that**: with the `WINGET_TOKEN` secret set (a classic GitHub token with
  the `public_repo` scope, on an account with a fork of winget-pkgs), each release
  opens the winget-pkgs pull request by itself.

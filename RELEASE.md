# Publishing an update

The tracked source lives in Source/ and the installers live at the root. The EXE, release ZIP and user configuration are local output.

1. Make your changes on a branch and run cargo test --release --locked and cargo build --release --locked in Source.
2. Open a pull request. The Windows and Linux jobs save separate archives and SHA-256 files as workflow artifacts.
3. After review, merge the pull request. From the main-branch build, download the Windows and Linux artifacts and extract them to separate folders.
4. Use gh release create vX.Y.Z path/to/Void.Eye.Rust_files.zip path/to/SHA256SUMS.txt path/to/VoidEye-Linux-x86_64.tar.gz path/to/SHA256SUMS-linux.txt --target COMMIT_SHA --title "Void Eye Rust vX.Y.Z" --draft. Supply the SHA of the build you tested.
5. Check the draft and publish it. Preserve the asset name Void.Eye.Rust_files.zip so the README's latest-download link keeps working.
6. Verify the public download URL and SHA256. A draft or prerelease does not update the latest stable download.

To package locally from PowerShell at the repository root:

    .\tools\package-release.ps1 -Exe .\Source\target\release\void-eye.exe

The build workflow prepares candidates; releases are published manually.

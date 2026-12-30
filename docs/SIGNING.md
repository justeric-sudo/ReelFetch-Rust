# Code signing policy

ReelFetch 0.9.8 is unsigned. The project has applied to the [SignPath Foundation](https://signpath.org/) for free Windows code signing through [SignPath.io](https://signpath.io/). Approval is pending. No SignPath certificate was used for this release. A Git commit signature or SHA-256 digest alone cannot establish the publisher of a Windows executable.

## Who can sign a release

[justeric-sudo](https://github.com/justeric-sudo) is the project owner, author, reviewer of outside contributions and release approver. The maintainer must review changes from outside contributors, including build scripts and workflow changes. GitHub and signing accounts must use multi-factor authentication.

Only ReelFetch-gui.exe and ReelFetch-terminal.exe built by [GitHub Actions](https://github.com/justeric-sudo/ReelFetch-Rust/actions/workflows/windows.yml) from a reviewed source revision are eligible for signing. Each signing request requires manual approval by the maintainer. Publishing an unsigned build grants no signing approval. The project does not sign yt-dlp, FFmpeg, FFprobe, Deno or other third-party programs.

See the [privacy policy](PRIVACY.md) for local storage, version checks, media requests and opt-out instructions.

## Release procedure

1. Review the exact commit, Cargo.lock, dependency notices and tracked files. Exclude personal data, downloaded tools and credentials. Build and test both programs with the commands in README.md.
2. On Windows 10 and 11 x64 check both themes at 100% and 150% scaling. Minimize from the inner and outer title bars, reopen the GUI during a transfer and confirm the top menu and progress return. Test private launch, switching folders, disabling reminders, manual setup and cancellation. Check idle exit after closing the browser. Use disposable test data.
3. For future signed releases, follow the [SignPath Foundation conditions](https://signpath.org/terms). Verify the build origin, executable names and matching product versions against the reviewed revision. Keep keys with a trusted provider. Require SHA-256 and a trusted RFC 3161 timestamp. Never sign unrelated external tools.
4. For signed releases, verify both signed files and the expected publisher before packaging. Reject invalid or missing signatures on releases labelled signed.

       signtool verify /pa /all /v /tw target/release/ReelFetch-gui.exe
       signtool verify /pa /all /v /tw target/release/ReelFetch-terminal.exe

5. In a reviewed Git checkout with Python 3.11 or later, run python scripts/package.py. The script reads tracked paths and current working files. Use --bin-dir for an alternate build folder and --notice for each additional toolchain notice. It packages the final executable bytes, writes SHA256SUMS inside the portable archive and prints both ZIP hashes. Publish the hashes alongside the exact files. Different toolchains or ZIP timestamps can change them.

## Verify a download

Compare the ZIP hash against the matching release source before extracting. In PowerShell use Get-FileHash with -Algorithm SHA256. From the extracted folder run the following commands to inspect the binaries.

    Get-FileHash .\ReelFetch-*.exe -Algorithm SHA256
    Get-AuthenticodeSignature .\ReelFetch-*.exe

Compare hashes with SHA256SUMS to detect extraction errors. Expect NotSigned for this version. If Windows blocks an unsigned copy, leave protections enabled and wait for a trusted release or review and build the source yourself.

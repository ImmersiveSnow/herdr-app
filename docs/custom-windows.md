# Custom Herdr updates on Windows

Run from the `custom/windows` branch of your Herdr App fork. The `upstream`
remote should point to `https://github.com/herdrdev/herdr-app.git`. Keep personal
changes in separate commits on this branch.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\update-custom-windows.ps1
```

The updater reads Herdr's official stable release feed, fetches the matching
source tag from `upstream`, and merges it in a temporary Git worktree. It builds
with `Cargo.lock`, initializes the pinned Ghostty submodule and runs the settings
and Windows Rust tests. A merge, build or test failure stops before installation.
After a successful build, the updater backs up the current desktop app,
fast-forwards `custom/windows` and replaces the desktop app using the Windows
installer helper.

Quit and reopen the desktop app when convenient. Herdr Core, the terminal
sessions it manages, and the app's user configuration stay in place. The update
script runs locally and never pushes to the fork.

## Build environment

Use Windows x64 with Git, Bun, Rust for `x86_64-pc-windows-msvc`, the Visual Studio
C++ build tools and Windows SDK (including `fxc.exe`), LLVM's `libclang`, and Zig.
Check the fetched release's `.github/workflows/release.yml` for its Rust and Zig
versions. Set `ZIG` and `GPUI_FXC_PATH` to full executable paths when the tools
are outside `PATH`, and set `LIBCLANG_PATH` to the directory containing
`libclang.dll` when needed.

For a machine with a separate SDK or toolchain, configure a trusted local
PowerShell file to set the build environment. Git stores this path locally.

```powershell
git config herdr-custom.buildEnvironment 'D:/project/custom-herdr/windows-build-env.ps1'
```

## Check or rebuild

- `-Check` displays the available stable version and installed version.
- `-BuildOnly` tests and builds the current official stable release with the
  custom commits. It leaves the branch and installed app untouched. The binary
  is written to `target/custom-windows/release/herdr-app.exe`.
- `-Rebuild` tests and reinstalls even when the installed and upstream versions
  match. Use it after changing custom commits at the same upstream version.
- If a merge conflicts, merge the reported upstream commit manually on
  `custom/windows`, resolve the conflict, commit, then run the updater again.
  The updater prints the merge output and cleans up its temporary worktree.

Each installation prints a backup path under
`%LOCALAPPDATA%\HerdrCursorBackup\custom`. To restore it, quit the desktop app,
rename `%LOCALAPPDATA%\Programs\herdr-app` out of the way, then copy the chosen
backup directory to `%LOCALAPPDATA%\Programs\herdr-app`. Start the desktop app
again from its usual shortcut. Core and the user configuration do not need to
be restored for this binary rollback.

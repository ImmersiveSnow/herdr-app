# Custom Herdr updates on Windows

## GitHub Actions and the desktop notification

Install `.github/workflows/custom-windows.yml` on the default branch of `ImmersiveSnow/herdr-app`. Keep the build sources and tests on `custom/windows`. GitHub schedules run on the default branch. Enable Actions and the repository option allowing Actions to create pull requests. The workflow uses the built-in token and never approves reviews.

Custom Windows runs every six hours or on manual dispatch. It checks the upstream stable feed and skips a published `custom-windows-vX.Y.Z` tag. For a new upstream commit it opens a PR from `sync/windows-vX.Y.Z` to `custom/windows`. Resolve conflicts on the sync branch by merging `custom/windows` into it, then rerun the workflow from the default branch. Check the Actions summary for the PR link. Changes to upstream workflows may require manual intervention if GitHub restricts the built-in token. When the stable tag is already included, it builds the branch directly.

The Windows job uses read-only repository access. The publish job merges the tested PR, verifies the Git tree and publishes an unsigned x64 ZIP. The manifest attached to the fork’s latest Release supplies the version and SHA-256 for download verification. Keep the latest Release designation on the newest custom Windows release. The fork and its maintainers are trusted. Check Actions for failed jobs. Restart the entire workflow after fixing a failure. A published version is never automatically replaced.

After the first release, put `scripts/custom-update/{main.js,mod.json}` and `scripts/{install-custom-release.ps1,custom-windows-common.ps1,install-windows.ps1}` together in `~/.config/herdr-app/mods/custom-update/`. Add the following entry once to the personal layout's root `floating` array.

```json
{ "id": "custom-update", "content": { "mod": "custom-update" }, "edge": "bottom", "align": "end" }
```

Use the command palette entry `检查定制版更新` to check again after dismissing a version. The button runs `install-custom-release.ps1` in a local Windows terminal. It verifies the selected version, SHA-256 and package contents, backs up the app, then swaps the desktop files. This path needs no source checkout. Reopen Herdr App to use the new files. `-Check` only queries versions and `-Reinstall` allows an explicit same-version install.

## Local build fallback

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

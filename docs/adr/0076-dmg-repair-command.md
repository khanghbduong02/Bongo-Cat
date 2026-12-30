# ADR-0076: Repair command inside the disk image

Status: Accepted (2026-09-29)
Related: ADR-0075 (Finder window layout of the disk image), ADR-0033 item 4

## Background

BongoCat is distributed as a drag-to-install disk image, without Developer ID signing and notarization (ADR-0011).
When the app bundle is dragged out of the downloaded image, the bundle carries the
`com.apple.quarantine` attribute that Gatekeeper places on downloaded items, so macOS refuses to open it — showing "is damaged and can't be opened" or "cannot verify the
developer". It reads like a broken installation, but the actual cause is the missing notarization.

There is only one fix for this failure: remove the attribute. `/Applications` needs administrator rights, so this step
must be done by the user typing their own password in Terminal. The release notes currently do not include this command, so people who hit it either search
or simply reinstall.

The reference implementation is a third-party "repair damaged" script bundled by similar software: Chinese output, colored prompts, first checking whether the app is installed, then running in order

```bash
sudo xattr -r -d com.apple.quarantine /Applications/BongoCat.app
sudo xattr -d com.apple.quarantine /Applications/BongoCat.app
```

The first command is rejected on macOS 15 and later; the second is the alternative form. It also runs
`spctl --master-disable`, `xattr -rc` and `codesign --force --deep --sign -`, and finally opens the vendor's website.

## Decision

### 1. Ship a command script inside the disk image that runs in Terminal when double-clicked

The third item in the installer window is `Fix Damaged App` (the inverted-triangle layout of ADR-0075). It is an executable command script with a shebang and no extension:

- **The name states the symptom, not the product.** A person who hits this failure reads "is damaged" in the dialog, and what they look for is "something that fixes the message I see". `Fix Damaged App` is 16 characters and fits beside `Applications` in the 660 pt window without wrapping; the noun `App` separates it from "disk damage", while the item sits on a disk image. `Repair BongoCat` is also good, but it sounds more like "repair the product" than an exit for this failure. The first line the script prints in Terminal uses the same wording, so people can confirm the item they double-clicked is the one in the window.

- **Running in Terminal is deliberate.** The `sudo` password prompt reads the terminal tty. Double-clicking to open Terminal is built into macOS, needs no authorization dialog, and does not require the product to start — while a broken product installation is exactly the premise of this tool.
- **No extension.** macOS runs it in Terminal based on the shebang and the executable bit; an extension would only take an extra line in the window's label. Finder's "hide extension" is a per-file attribute bit, and icon view ignores it (tested: the bit was set, but the label still showed the extension).
- **Open the app** as the signal that the repair worked, matching the reference script. On failure it only prints the manual commands and does not try to launch a program that will necessarily report an error.
- **Enter finishes the job**, and the script then closes its own window (see section 3). The Terminal window is this tool's only interface, and a window that cannot be closed makes it look broken.

### 2. Remove only the quarantine attribute, and do nothing else

The script does three things in order, each with a reason:

1. If the app is not installed in `/Applications`, say to install it first and exit.
2. **Read the attribute before deciding whether to ask for a password**: `xattr -p com.apple.quarantine` uses a read permission the user already has. When there is no quarantine attribute, say so and exit without showing a password prompt.
3. Try the recursive form and then the plain form; on success open the app.

The copy in item 2 comes from the first version tested in practice: it originally only said "no quarantine attribute, no repair needed". When an old, non-quarantined installation remained in `/Applications` (the exact case encountered: an old version installed months earlier), someone double-clicking the repair command saw "no repair needed", while what they actually had not done was **install from this image**.
So this branch now states both possibilities and gives the next step:

- Not installed: `BongoCat.app is not in /Applications yet.` plus "first drag `BongoCat.app` from this image into Applications".
- Installed but without the quarantine attribute: explain that "either this copy is already repaired, or it is not the copy from this image", and tell the user to drag `BongoCat.app` from the image onto Applications to replace the current copy, then run it again.

The script cannot tell these two cases apart — it has no basis to decide whether the copy in `/Applications` came from the current image, and describing one case as the other is worse than stating both.

Two things it explicitly does **not** do:

- **It does not disable Gatekeeper.** `spctl --master-disable` turns off a system-level security check for all apps, while the failure here has only one cause: the quarantine attribute. There is no need to touch system settings.
- **It does not re-sign.** `codesign --force --deep --sign -` fixes a different failure (an interrupted installation, where the signature and content no longer match). When signature verification fails, the script prints it as a **manual command** instead of silently rewriting the installed files — the less a tool changes, the more trustworthy its conclusion is.

### 3. The script closes its own window

The window is the only interface here, so when the prompt says "Press Enter to close this window", it must really close. Terminal's default behavior is to **keep** the window after the command ends (showing `[Process completed]`), while "close the window when the shell exits" is an option in the Terminal profile that is off by default. The script cannot change the reader's settings, so it closes the window itself:

- It only tries when `TERM_PROGRAM` is `Apple_Terminal`, the Terminal opened by double-clicking. When run from iTerm or another terminal, it neither closes the window nor keeps the closing promise: the prompt changes to `Press Enter when you are done...`, and it never launches Terminal to close someone else's window.
- The window is matched by **tty plus title**: the tty belongs to this shell, and the title contains this file name. When double-clicked, Terminal opens a dedicated window for this file, and the title keeps the file name prefix after the script exits; when run manually in the reader's own window, the title returns to `-zsh`, so the reader's shell window is not closed by mistake.
- The close action is sent **after a one-second delay**: Terminal shows a confirmation dialog before closing a window that still has a running process, and at that moment this script is that process. Testing showed that closing immediately raises "terminate the running process?", while a delayed close makes the window disappear with no dialog.

### 4. The script is shell logic, the only exception in this decision

The repository's requirement for its own code is Rust. The repair logic is not a product run mode but stays in the script, for specific reasons:

- It repairs the case where **the product cannot be installed**. Making a binary that may itself fail to start perform the repair is logically self-contradictory.
- It uses only the macOS built-in `sudo`, `xattr`, `open` and shell; there is no product code to reuse.
- It is a **user operation script** distributed with the installer, not build logic: `AGENTS.md` §9.2 forbids reimplementing platform detection, directory copying or bundle assembly in `Justfile`/CI/self-maintained scripts, and nothing here enters the build pipeline.

The cost is that this behavior is not covered by `just check`, so each branch is verified individually with real `xattr` and stand-ins for `sudo`/`xattr`/`open` on PATH (see "Verification").

### 4. The copy is English

The other two items in the installer window also have English names (`BongoCat.app`, `Applications`), and the third item follows them; the prompts inside the script are English as well. `LANG` plays no part: this script has no user-visible localized surface that must follow the system language, only a few lines of prompt in Terminal.

## Alternatives

- **Make it a product run mode** (`--repair-install`): the logic could be covered by `just check`, but it cannot run when the product itself is broken, and it adds a flag unrelated to the product to the product binary. Rejected.
- **Build a repair `.app` with a UI**: the icon can be drawn easily, but `sudo` needs a tty and a GUI app has none, unless it brings in an authorization elevation API or drives Terminal through AppleScript (which adds another automation authorization prompt).
- **Keep the reference script's `spctl --master-disable`**: it does "fix" things, but it lowers the security level of the whole machine and has nothing to do with the cause of the failure.
- **Only write the command in the release notes**: adds nothing to the installer, but readers still have to decide for themselves whether to run a `sudo` command.

## Consequences

- The root of the macOS disk image volume goes from two visible items to three: `BongoCat.app`, `Applications`, `Fix Damaged App` (an executable command file, about 3.1 KB). The compressed `ULMO` image size change is within measurement noise.
- New user-visible capability: when the app will not open after installation, double-click the third item, enter the password, and the app is repaired and opens automatically; the window then closes itself.
- The repair command currently uses the system shell-script icon; a custom icon is a follow-up item (see "Follow-ups").
- Windows is unaffected: the disk image is a macOS-only artifact, and the NSIS installer has no corresponding item.

## Accepted residual risks

1. **The script's behavior is not covered by `just check`**. `just check` now runs `bash -n` (which catches quoting errors in `format!`), but behavior beyond parsing can only be verified by real runs (see "Verification").
2. **It only works for the macOS quarantine attribute**. Broken signatures, missing files and damaged user data are out of scope; the script prints "signature verification failed" and the matching manual command, and nothing more.
3. **The icon is undecided**. It currently shows the system shell-script icon.
4. **`sudo` may prompt twice**: after the first command is rejected, the second asks for the password again, although `sudo`'s credential cache usually prevents a second prompt. This cannot be verified in an unattended environment.
5. **Closing the window depends on Terminal's AppleScript**: it only affects the closing action promised by the prompt. On failure the window stays where it is (the content is intact, and the reader can close it). Terminals other than Apple_Terminal are not attempted, and the prompt switches to the version that does not promise closing.

## Verification

- `just check` is fully green; `python3 -m unittest discover -s tools/tests` reports 97 passed.
- `tools/tests/test_packaging_contract.py` asserts that the third item exists, both `xattr` commands are present, there is no `spctl`, `codesign` appears only as a manual command in a prompt, the two "nothing to repair" messages each say what they should, the password is asked only on the branch that needs it, and that the window-closing conditions (`TERM_PROGRAM`, tty, title, delay) hold and `tty` is read before backgrounding.
- The `bongocat-packaging` unit tests run `bash -n` on the rendered script.
- After mounting the built image, AppleScript reads back the coordinates of the three items as `175, 110`, `485, 110` and `330, 255`; the window is 660×420, and the icon size and label size used by Finder are 96 px and 13 pt.
- Every script branch was exercised for real (with real `xattr` and stand-ins for `sudo`/`xattr`/`open`/`osascript` on PATH):

  | Scenario | Result |
  | --- | --- |
  | Not installed in `/Applications` | Prompts to install first, **calls no tool at all**, exit code 1 |
  | Installed and no quarantine attribute | States both possibilities and says "drag a new copy over it first and run again", **no password prompt**, exit code 0 |
  | Quarantine attribute present, recursive form succeeds | Removes it and opens the app; the attribute is confirmed gone |
  | Quarantine attribute present, `-r` rejected (macOS 15+) | Falls back to the plain form and succeeds; the attribute is confirmed gone |
  | Both forms fail | Prints the manual `codesign` command, **does not open the app**, exit code 1 |
  | Run from a terminal other than Apple_Terminal | Does not try to close the window; the prompt changes accordingly |

- The full window-closing path was exercised with a real double-click (image produced by `just build`, double-click `Fix Damaged App`, press Enter): the window disappears by itself within 2 seconds, **with no confirmation dialog**, and other windows with the same name and the reader's `-zsh` window are unaffected. The first version read `tty` inside a background subshell; the stand-ins could not reproduce it, and only a real double-click exposed it: bash gives background jobs `/dev/null` as stdin, so `tty` answers `not a tty` and the window never closes.

## Follow-ups

1. Provide a custom icon for `Fix Damaged App` (`Icon\r` or a bundle icon; testing showed that on APFS a regular file does not honor a resource-fork icon, while an HFS+ volume does — see the filesystem discussion in ADR-0075).
2. If the distribution strategy later changes to Developer ID signing and notarization, reassess whether this item still needs to exist.

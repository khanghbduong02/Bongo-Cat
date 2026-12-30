# ADR-0024: macOS TCC Capability Boundary

Status: Accepted (2026-09-05)

> Later revision (2026-09-23): ADR-0054 retired the project's own AccessKit/AppKit settings bridge; the Input Monitoring and Accessibility TCC boundary remains valid.

## Background

BongoCat needs to listen for keyboard and mouse edges while the application is unfocused, to drive the BongoCat overlay; at the same time, the settings window must expose its accessibility semantics to assistive technologies such as VoiceOver. The two capabilities must not be mixed into one TCC request just because macOS groups both under privacy or assistive technology.

## Decision

- Global keyboard, mouse and modifier monitoring uses Input Monitoring only. `bongocat-platform` queries state only with `CGPreflightListenEventAccess` and allows calling `CGRequestListenEventAccess` only in an explicit user-initiated settings action; startup, polling and service recovery must not show a request or repeat a request.
- Listen-only `CGEventTap`, `CGEventSourceKeyState` and `CGEventSourceButtonState` all belong to the Input Monitoring use above. Permission denial or revocation must put the input service into the anonymous `PermissionDenied` state and reliably Reset; the overlay, settings window and local configuration keep running.
- The settings window's AccessKit/AppKit adapter exposes only the accessibility tree and action channel of BongoCat's own windows. It does not read, control or automate other applications and does not call Accessibility trust/prompt APIs, so it must not request Accessibility TCC permission for this purpose.
- `NSOpenPanel`, `NSWorkspace` URL opening and the pasteboard wrapper keep their own minimal capability boundaries; they must not expand access through Input Monitoring or Accessibility state.
- Settings must show the current Input Monitoring status and the input service status separately. Status changes only update snapshot/diagnostics and do not present "authorized" as the input service having restarted; restarting the input service must still go through the explicit, controlled owner lifecycle.

## Verification

- Static checks confirm that platform input paths use only listen-event preflight/request APIs and that the AccessKit bridge does not link or call Accessibility trust APIs.
- The macOS real-machine matrix covers Input Monitoring unauthorized, denied, authorized and revoked; it confirms no Accessibility prompt appears and that overlay/settings stay usable on denial.
- Later TCC UI refresh implementations must separately test permission snapshot and service status, ensuring authorization changes are not misreported as a running event tap.

## Onboarding flow and per-run reset (2026-09-30, ADR-0078)

ADR-0078 changed the macOS onboarding action to the floating panel from `permission-flow` and runs `tccutil reset ListenEvent com.ayangweb.bongo-cat` **before each entry into the authorization flow**. This ADR's Input Monitoring boundary is therefore revised in two places:

- "Calling `CGRequestListenEventAccess` is allowed only in an explicit user-initiated settings action" still holds, and the whole onboarding flow sits after a user click, introducing no TCC request on startup or polling paths.
- However, the "do not repeat requests" semantics changed: the per-run reset actively clears existing authorization back to unauthorized, so the user must authorize again each time they enter onboarding. This is explicit product behavior, not an implementation deviation.
- In "permission denial or revocation must put the input service into the anonymous `PermissionDenied` state and reliably Reset", **the half about entering `PermissionDenied` is already covered** (tap disabled → restart → in-process `CGPreflightListenEventAccess` recheck → `PermissionDenied`), but **there is no trigger point to automatically restart the input service after re-authorization**: the reset invalidates the running tap, and after the user authorizes again, input does not recover until the application restarts. This gap is recorded in ADR-0078's "open items".
- The capability surface stays minimal: although `permission-flow` exposes 8 permission kinds, the product uses only `INPUT_MONITORING`, and its types do not leave the private adapter of `bongocat-platform`.

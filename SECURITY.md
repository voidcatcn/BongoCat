# Security Policy

## Supported versions

Security fixes are applied to the latest release on the `main` branch.

## Reporting a vulnerability

Please use GitHub's private vulnerability reporting for this repository instead
of opening a public issue. Include reproduction steps, affected versions, and
the expected impact.

## Security boundaries

BongoCat is a desktop application that:

- reads global keyboard, mouse, and gamepad input;
- optionally reads focused UI text while typing statistics are enabled;
- imports user-selected Inochi2D and Live2D model packages;
- checks GitHub releases for updates;
- stores settings and crash logs in the application data directory or beside a
  portable executable.

Custom models and model manifests are treated as untrusted input. Imported paths
must remain inside the selected model directory. ZIP extraction enforces both
declared and actual size budgets, rejects traversal paths and Windows reserved
names, and never creates links from archive entries. PNG files have byte,
dimension, pixel, and decoder-allocation limits. INP payloads are checked for
node, mesh, parameter, binding, texture-section, and vendor-section limits before
the external parser allocates memory. MOC3 count tables are preflighted before
Live2D conversion. Model imports are staged and committed with rollback so a
failed import does not destroy the previous model.

Typing statistics are disabled by default. When enabled, focused text is read
only for counting, temporary text buffers are zeroized when possible, and no
input content is persisted. Password controls reported by UI Automation are
skipped.

Update metadata may be delivered through a regional mirror, but download and
release URLs are reconstructed against the official
`github.com/voidcatcn/BongoCat` release path. The server cannot redirect the
application to an arbitrary URL.

## Release signing

Windows Authenticode signing, macOS Developer ID signing/notarization, and
installer signing require maintainer-owned certificates and credentials. The
repository cannot provide those secrets. Releases should not be represented as
signed until the corresponding CI secrets and verification steps are enabled.

## Accepted transitive advisories

`mint-core` and its pinned `moc2cmo` dependency currently require `zip` 2.x/8.x
and `quick-xml` 0.38.x. Upstream has not adopted the patched releases. BongoCat's
Live2D import path uses MOC3 parsing and in-memory conversion; it does not call
ZIP extraction APIs and does not invoke the CMO3/CAN3 XML parser. The affected
advisories are recorded in `audit.toml` with comments and must be removed as soon
as an upstream-compatible upgrade is available.

`inox2d` still uses the unmaintained `json` crate. It is monitored through
RustSec warnings and bounded by file size, image dimension, and count limits.

## Licensing note

`mint-core` uses PolyForm Noncommercial 1.0.0. Commercial distribution requires
separate authorization or replacement of the Live2D conversion dependency.

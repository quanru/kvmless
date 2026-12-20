# Third-party notices

The lan-mouse directory contains a modified copy of [LAN Mouse](https://github.com/feschber/lan-mouse) by its upstream contributors. Its Cargo metadata identifies version 0.11.0 and GPL-3.0-or-later. The exact upstream revision was not recorded. See [the upstream license](lan-mouse/LICENSE) and [project license](LICENSE).

The kvmless 1.0.0 snapshot of 2026-12-20 changes monitor tracking, input handling, discovery, pairing, sharing permissions and the GTK interface. The symbolic icons, application artwork and macOS menu template in this snapshot were drawn for kvmless. Upstream resource names are retained for compatibility.

The source distribution includes Cargo manifests and a lockfile. Cargo downloads dependencies separately. GTK, libadwaita and other system libraries are supplied by the build environment. The macOS bundling script copies linked libraries into the local app. Review each bundled library and its source and notice requirements before redistributing binaries.

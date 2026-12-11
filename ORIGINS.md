# Origin and license inventory

The [MIT license](LICENSE) covers the original DualDesk KVM code, tests, tools, fixtures, packaging, CI, documentation and [concept animation](demo/README.md), including its original HTML, artwork and the rendered media files (MP4, poster, WebP, GIF and APNG). DualDesk KVM is unofficial and is not affiliated with Logitech, Apple, Deskflow or monitor vendors. Product names identify systems or features; their trademarks are not licensed here.

- The Rust workspace is a new implementation; its only third-party crates are listed in `rust/Cargo.lock`. Existing arrival contracts informed field semantics and safety checks. Public fixtures, EDIDs, channel maps, peers and display models are synthetic. No legacy implementation, device trace, private map, installer or service configuration ships here.
- The CLI calls separately installed tools and system APIs: OpenSSH, Linux DRM/sysfs, `ddcutil`, macOS CoreGraphics and `sysctl`. Rust crates, the Rust toolchain, actionlint, shellcheck, gitleaks and the GitHub Actions named in the workflows are also separate and retain their respective licenses. This repository does not bundle them.

## Demo dependencies (not redistributed)

| Component | Source and license | Use |
|---|---|---|
| Inter | [The Inter Project Authors, SIL Open Font License 1.1](https://github.com/rsms/inter/blob/master/LICENSE.txt) | The renderer uses the font for text; no font files ship. The OFL exempts documents created using the font from its same-license requirement. |
| HyperFrames 0.9.93 | [HeyGen, Apache-2.0 at the v0.9.93 tag](https://github.com/heygen-com/hyperframes/blob/v0.9.93/LICENSE) · [npm package](https://www.npmjs.com/package/hyperframes/v/0.9.93) | Optional renderer; [`demo/render.sh`](demo/render.sh) invokes the pinned npm release. The MP4 records the renderer name and version as metadata, not as bundled code. |
| GSAP 3.14.2 | [Official npm package](https://www.npmjs.com/package/gsap/v/3.14.2) · [GSAP Standard License](https://gsap.com/standard-license/) | Separate animation runtime for the HTML source. [`demo/fetch-gsap.sh`](demo/fetch-gsap.sh) fetches the pinned upstream package and verifies its hashes. It stores the script in the Git-ignored `demo/src/vendor/`, outside the release. |

The published media are video and raster images of original 2D shapes and rendered text. They contain no source footage, screenshots, third-party logos, audio, executable renderer or animation runtime, or font files. The source distribution on GitHub includes the editable HTML and build scripts, not downloaded dependencies, compiled previews, browser caches or font binaries. Release archives do not include the demo.

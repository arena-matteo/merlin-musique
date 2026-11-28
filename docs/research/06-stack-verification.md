# 06 — Stack verification (2026-11-28)

| Component | Version found | Evidence | Notes |
| --- | --- | --- | --- |
| Tauri | 2.12 line (core); ecosystem crates updated mid-2026 | [S70] | Pin exact versions at scaffold time via `cargo add tauri@2` / `npm i @tauri-apps/cli@2`. |
| Rust (dev machine) | rustc 1.100.0 | local `rustc --version` | cpal 0.18 MSRV 1.85 [S74]. |
| Node (dev machine) | 22.23.1 | local | |
| Svelte | 5.57.3 (Oct 2026) | [S79] | Use plain Svelte 5 + Vite (no SvelteKit needed for a desktop SPA). |
| cpal | 0.18.2 | [S74] | WASAPI / CoreAudio / ALSA (PipeWire via ALSA). |
| VexFlow | 5.0.0, MIT | [S80] | Phase 3. |

## Webviews per OS [S71, S73]
- **Windows**: WebView2 (Chromium, evergreen). Preinstalled on Windows 11; on Windows 10 it is normally present but not guaranteed.
- **macOS**: WKWebView from the OS; WebKit updates only with supported macOS versions.
- **Linux**: WebKitGTK 4.1, version depends on distro.

## Microphone capture and audio latency in webviews
- **getUserMedia** in WKWebView requires app entitlement + `NSMicrophoneUsageDescription` and behaves differently from Safari; in WebKitGTK it depends on GStreamer plugins and permission handlers; WebView2 needs permission handling in host code. Three different code paths and failure modes.
- **Web Audio latency** is exposed only as `baseLatency`/`outputLatency` estimates [S77]; WebKit has historical `latencyHint` gaps and underruns under load [S78]. Main-thread JS timers are not sample-accurate.
- **Decision**: no timing-critical audio in the webview. Rust/cpal handles input (tuner, latency calibration) and output (metronome, grooves, exercise playback) with a sample-accurate scheduler in the audio callback. Output latency of the device is queried from cpal stream timestamps where supported and otherwise measured by the loopback/tap calibration.
- **macOS caveat**: cpal cannot see the TCC permission state; a denied microphone produces silence [S75]. The app performs an AVFoundation authorization check (via `objc2-av-foundation`) before opening the input stream, plus a "no signal after 2 s" heuristic. Requires `NSMicrophoneUsageDescription` in Info.plist [S76].

## Stack comparison (light, portable app)
| Option | Binary size (typical) | Audio | UI/notation | Portable single file | Verdict |
| --- | --- | --- | --- | --- | --- |
| **Tauri 2 + Rust audio** | ~8–15 MB (Win/mac); AppImage larger (bundles WebKitGTK) | Native via cpal, sample-accurate | Full web stack, VexFlow | Win exe yes (needs WebView2); mac .app; AppImage | **Chosen** |
| Electron | 90–150 MB | Web Audio (Chromium, consistent) | Full web stack | Portable exe possible | Fails < 50 MB target |
| Flutter desktop | 20–40 MB | Plugins, weaker low-latency desktop input | Custom notation needed | Folder, not single exe on Windows | Weaker audio/notation |
| Pure Rust (egui/iced/Slint) | 5–15 MB | Native | No mature notation lib; design system effort high | Single exe | Higher UI cost |
| JUCE (C++) | 10–30 MB | Best-in-class | Custom UI and notation | Single exe | GPL/commercial licence, slow UI iteration |

No alternative is materially better for this app; Tauri is retained (prompt default).

## Packaging facts relevant later
- Windows: `tauri build` produces a standalone `.exe` that runs without installer when WebView2 is present. The fixed-version WebView2 runtime is a folder (~150+ MB), incompatible with "single portable exe < 50 MB" [S73]; Tauri 2 uses `webviewInstallMode` only for installers [S72]. → Caveat + in-app detection message (D-03).
- macOS: universal target `universal-apple-darwin`, `.app` in `.dmg`; unsigned builds trigger Gatekeeper [S82]; ad-hoc signing required for Apple Silicon execution.
- Linux: AppImage needs `chmod +x` and FUSE (or `--appimage-extract-and-run`) [S81].

# 08 — Input sample rate (CR-01, "qualità dell'ingresso")

Owner change request (2026-11-29, D-18). The user can choose the sample rate of the input device, as in Audacity. By default the app uses the **highest rate the hardware supports**. For a Blue Yeti that is 48 kHz.

## Background
- The highest frequency a digital system can capture is half the sample rate (Nyquist). 44.1 kHz (CD) and 48 kHz (AES-recommended for most uses) both cover the ~20 kHz hearing range. 96 kHz and higher ease anti-aliasing filters and cost more CPU and memory [S108].
- Audacity keeps a per-project "Project Rate" (default 44.1 kHz) and lists the rates in a drop-down. It records at the project rate and lets the host resample [S106, S107]. Our variant is per device, with "Automatica (massima)" as the default entry.
- The original Blue Yeti is specified at 48 kHz / 16-bit [S109].

## Measured on the owner's machine (Fedora, ALSA via cpal 0.18.2, 2026-11-29) [S74]
| Device | Hardware entry: rates | Format | Plug entry |
| --- | --- | --- | --- |
| Yeti Stereo Microphone | 44 100, 48 000 | I16 | 4 000 – 4 294 967 295 (resampling) |
| HDA Intel PCH ALC1150 Analog | 44 100, 48 000, 96 000, 192 000 | I16, I32 | same |
| HD Webcam C615 | 16 000, 24 000, 32 000, 48 000 | I16 | same |

Every ALSA device is listed twice under the same name: once as the hardware device (discrete native rates) and once as a "plug" device (a continuous, meaningless range, converted in software). The current listing (`devices::rates`) keeps whichever entry comes first and probes only 44.1/48/88.2/96 kHz.

## What each operating system exposes (cpal 0.18.2 source, checked 2026-11-29) [S74]
The rules below are generic: they apply to whatever the OS reports for any device. The table above only supplies test fixtures. What the drop-down can offer depends on the platform:
- **Linux (ALSA host)**: hardware entries report their native discrete rates and plug entries a continuous range. The drop-down shows the real native list (e.g. Yeti 44.1/48, HDA up to 192).
- **macOS (CoreAudio)**: cpal reads the device's `AvailableNominalSampleRates`, so the native list is real. Choosing a rate changes the device's nominal rate system-wide; the UI says so.
- **Windows (WASAPI, shared mode)**: cpal tries the common rates with `IsFormatSupported`. For capture only native formats work, and in shared mode the audio engine usually accepts just the **mix format set in Windows** (Sound settings → device → Advanced → Default format). The drop-down will then often show **one rate**. In that case the app shows that rate and the hint "per cambiarla: Impostazioni audio di Windows → Proprietà del dispositivo → Formato predefinito". Exclusive mode is out of scope for v1. To verify on the Windows 10/11 VM (D-23).
- Rates above 192 kHz (cpal also probes 352.8 kHz and up, plus DSD rates) are not offered. They bring no benefit for tuning or singing and cost CPU.

## Rules (implemented in Phase 3, step CR-01)
1. Candidate rates are the standard set 8 000, 11 025, 16 000, 22 050, 32 000, 44 100, 48 000, 88 200, 96 000, 176 400 and 192 000 Hz.
2. Entries with the same device name are merged. If any entry has discrete (min = max) ranges, only those native rates are offered. A continuous range wider than 8 kHz–192 kHz counts as resampling: it contributes rates only when the device has no native list (e.g. the PipeWire/"default" device, Windows WASAPI shared mode, macOS).
3. **Default = "Automatica (massima)"**, the highest native rate (Yeti → 48 kHz, HDA → 192 kHz). For a resampling-only device, the default is the device's default config rate, because a "maximum" there does not reflect the hardware.
4. The drop-down shows every offered rate, below and above the default, with the bit depth as read-only information. Changing it reopens the input stream. If a rate is refused when the stream opens, the app falls back to Automatica, logs `audio.input_rate_fallback` and shows a notice.
5. The choice is stored per device name (`settings.audio.inputRates[device]`). Activity log: `settings.change` path `audio.inputRate`, `tuner.input_open` with `sampleRate` and `format`.
6. Pitch analysis must stay accurate at any rate. Window sizes scale with the sample rate (equal duration, not equal sample count), or the signal is decimated to ≤ 48 kHz before detection. Acceptance: tuner AC1 (±1 cent) still holds at 16, 44.1, 48, 96 and 192 kHz in the offline test.

## Implementation notes (Phase 3, S1 — 2026-11-29)
- `audio::devices::rate_set` applies rules 1–3 to the merged ranges of every entry with the same name. Only formats the capture stream can build (f32, i16, u16, i32) count. A continuous range that does not cover the whole 8–192 kHz span (e.g. 32–96 kHz) is treated as native. 24 kHz (webcam) is not offered, because it is not in the standard set.
- `audio::devices::choose_input_config` opens the chosen rate on an entry that supports it natively (ALSA hw before plug) and keeps the device's default channel count and format when it can.
- Fallback order when the input opens: chosen rate at 512 frames → chosen rate at the device buffer (`audio.buffer_fallback`) → Automatica (`audio.input_rate_fallback` + `rate_fallback` UI event, banner in Accordatore) → Automatica at the device buffer.
- Rule 6: inputs above 48 kHz are **decimated** (integer factor, Blackman-windowed sinc FIR, cutoff 0.35 × output rate) before detection: 88.2/176.4 kHz → 44.1 kHz, 96/192 kHz → 48 kHz. With scaled windows alone, 192 kHz missed AC1 (1.03 cents), because the NSDF peaks are too flat for f32 interpolation, and it cost 4× the FFT work. Below 48 kHz the windows still scale with the rate.
- YIN octave check: a lag whose CMNDF is below 0.02 (clearly periodic) is never doubled, and the comparison uses sub-sample (parabolic) minima. At 16 kHz the integer-lag difference was inflated by the upper harmonics and the check read a 100.9 Hz saw tone an octave low.
- Offline results (`cargo test pitch_rates`, sine/saw/plucked tones 30 Hz–1 kHz in semitone steps, −30 dB noise): worst error 0.18 cents at 16 kHz, 0.09 at 44.1, 0.18 at 48, 0.06 at 96 and 0.05 at 192 kHz.
- Live on the owner's machine: Yeti → 48 000 Hz i16 (Automatica), 44 100 Hz when chosen; HDA → 192 000 Hz i32 (Automatica, decimated to 48 kHz).
- Activity log: `settings.change` path `audio.inputRates.<device>` (from → to; the entry is removed when the user goes back to Automatica), `tuner.input_open {device, sampleRate, format, rateChoice}`, `audio.input_rate_fallback {device, requested, fallback, code, detail}`, UI `tuner.rate_fallback_shown`.
- **Every device, not only the Yeti.** The app code contains no device names: the Yeti, HDA and webcam appear only as test fixtures, next to synthetic CoreAudio and WASAPI shapes. The live test `cargo test --manifest-path src-tauri/Cargo.toml -- --ignored live_input_every --nocapture` opens **every** input device the OS lists, at Automatica and at every offered rate, and checks that the stream runs at the promised rate (`INPUT_ONLY=<text>` limits it to matching devices). On the owner's machine: 8 devices, 53 combinations, all PASS. It is the input-rate check to run on every new machine and OS (Windows VM, D-23; macOS).
- Found by that test: right after another stream closes, a USB device can be briefly busy (PipeWire probing it). The input now queries the device again for up to ~2 s (`audio.input_query_retry`). If it is still busy it reports `device_busy` (actionable message) and no longer a generic "no configuration". Entries whose default config cannot be read are kept, and the default is derived from their first range.

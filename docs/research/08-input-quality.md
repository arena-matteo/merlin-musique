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

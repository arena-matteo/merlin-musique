import { describe, expect, it } from 'vitest';
import type { DeviceInfo } from './devices.svelte';
import {
  AUTO_RATE,
  effectiveInput,
  formatRate,
  rateSelectOptions,
  selectedRate,
  showMacRateNote,
  showWindowsRateHint,
  withRate,
} from './inputRate';

const dev = (name: string, rates: number[], def: number | null, isDefault = false, bits = 16, float = false): DeviceInfo => ({
  name,
  isDefault,
  channels: 2,
  sampleRates: rates,
  rateOptions: rates.map((rate) => ({ rate, bits, float })),
  defaultRate: def,
  nativeRates: true,
});

// fixtures from the owner machine (research/08) and the other OS shapes
const yeti = dev('Yeti Stereo Microphone', [44100, 48000], 48000);
const hda = dev('HDA Intel PCH', [44100, 48000, 96000, 192000], 192000, true, 32);
const wasapi = dev('Microfono (USB)', [48000], 48000, true, 32, true);
const labels = { auto: (r: string) => `Automatica (massima) — ${r}`, float: 'float' };

describe('input sample rate (CR-01)', () => {
  it('formats rates per language', () => {
    expect(formatRate(44100, 'it')).toBe('44,1 kHz');
    expect(formatRate(44100, 'en')).toBe('44.1 kHz');
    expect(formatRate(48000, 'it')).toBe('48 kHz');
    expect(formatRate(11025, 'en')).toBe('11.025 kHz');
    expect(formatRate(22050, 'it')).toBe('22,05 kHz');
  });

  it('lists Automatica first, then every offered rate with its bit depth', () => {
    const o = rateSelectOptions(yeti, 'it', labels);
    expect(o.map((x) => x.value)).toEqual([AUTO_RATE, '44100', '48000']);
    expect(o[0]!.label).toBe('Automatica (massima) — 48 kHz');
    expect(o[1]!.label).toBe('44,1 kHz · 16 bit');
    expect(rateSelectOptions(wasapi, 'en', labels)[1]!.label).toBe('48 kHz · 32 bit float');
  });

  it('applies to the chosen device or the system default', () => {
    expect(effectiveInput([yeti, hda], 'Yeti Stereo Microphone')).toBe(yeti);
    expect(effectiveInput([yeti, hda], null)).toBe(hda);
    expect(effectiveInput([yeti, hda], 'unplugged')).toBe(hda);
    expect(effectiveInput([], null)).toBeNull();
  });

  it('stores the choice per device and forgets it on Automatica', () => {
    const m = withRate({}, yeti.name, '44100');
    expect(m).toEqual({ [yeti.name]: 44100 });
    expect(selectedRate(yeti, m)).toBe('44100');
    expect(selectedRate(hda, m)).toBe(AUTO_RATE);
    expect(withRate(m, yeti.name, AUTO_RATE)).toEqual({});
    // a stored rate the device no longer offers shows Automatica
    expect(selectedRate(yeti, { [yeti.name]: 96000 })).toBe(AUTO_RATE);
  });

  it('shows the Windows hint only for a single shared-mode rate', () => {
    expect(showWindowsRateHint('WASAPI', wasapi)).toBe(true);
    expect(showWindowsRateHint('WASAPI', hda)).toBe(false);
    expect(showWindowsRateHint('ALSA', wasapi)).toBe(false);
    expect(showMacRateNote('CoreAudio')).toBe(true);
    expect(showMacRateNote('ALSA')).toBe(false);
  });
});

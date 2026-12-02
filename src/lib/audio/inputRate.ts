/**
 * Input sample-rate choice (CR-01, D-18, research/08). Pure helpers used by
 * Settings → Audio; the list itself comes from what the OS reports (Rust `devices::rate_set`).
 */
import type { DeviceInfo } from './devices.svelte';

/** Select value for "Automatica (massima)". */
export const AUTO_RATE = 'auto';

export interface RateLabels {
  auto: (rate: string) => string;
  float: string;
}

/** 44100 → "44,1 kHz" (it) / "44.1 kHz" (en). */
export function formatRate(rate: number, lang: 'it' | 'en'): string {
  const s = String(Number((rate / 1000).toFixed(3)));
  return `${lang === 'it' ? s.replace('.', ',') : s} kHz`;
}

/** The device the rate applies to: the chosen one, else the system default. */
export function effectiveInput(inputs: DeviceInfo[], chosen: string | null): DeviceInfo | null {
  return (chosen ? inputs.find((d) => d.name === chosen) : undefined) ?? inputs.find((d) => d.isDefault) ?? null;
}

export function rateSelectOptions(
  device: DeviceInfo,
  lang: 'it' | 'en',
  labels: RateLabels,
): Array<{ value: string; label: string }> {
  const auto = device.defaultRate ? formatRate(device.defaultRate, lang) : '—';
  return [
    { value: AUTO_RATE, label: labels.auto(auto) },
    ...device.rateOptions.map((o) => ({
      value: String(o.rate),
      label: `${formatRate(o.rate, lang)} · ${o.bits} bit${o.float ? ` ${labels.float}` : ''}`,
    })),
  ];
}

/** Current select value: a stored rate the device still offers, else Automatica. */
export function selectedRate(device: DeviceInfo, stored: Record<string, number>): string {
  const r = stored[device.name];
  return r !== undefined && device.rateOptions.some((o) => o.rate === r) ? String(r) : AUTO_RATE;
}

/** New `inputRates` map after a choice (Automatica removes the entry). */
export function withRate(stored: Record<string, number>, device: string, value: string): Record<string, number> {
  const next = { ...stored };
  if (value === AUTO_RATE) delete next[device];
  else next[device] = Number(value);
  return next;
}

/** WASAPI shared mode usually exposes only the Windows mix format (research/08). */
export function showWindowsRateHint(host: string, device: DeviceInfo): boolean {
  return host.toLowerCase() === 'wasapi' && device.rateOptions.length === 1;
}

/** On macOS choosing a rate changes the device's nominal rate for the whole system. */
export function showMacRateNote(host: string): boolean {
  return host.toLowerCase() === 'coreaudio';
}

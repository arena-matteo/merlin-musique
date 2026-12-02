import { invoke } from '@tauri-apps/api/core';
import { track } from '../log';

export interface DeviceInfo {
  name: string;
  isDefault: boolean;
  channels: number;
  sampleRates: number[];
  /** Offered rates with bit depth (CR-01); first entries of the drop-down after Automatica. */
  rateOptions: Array<{ rate: number; bits: number; float: boolean }>;
  /** "Automatica (massima)" rate; null if the device reports nothing usable. */
  defaultRate: number | null;
  /** false = the OS only reports a resampling range */
  nativeRates: boolean;
}

export interface DeviceList {
  host: string;
  outputs: DeviceInfo[];
  inputs: DeviceInfo[];
}

class AudioDevices {
  host = $state('');
  outputs = $state<DeviceInfo[]>([]);
  inputs = $state<DeviceInfo[]>([]);
  error = $state<string | null>(null);

  async refresh(reason: string): Promise<void> {
    try {
      const list = await invoke<DeviceList>('list_audio_devices');
      this.host = list.host;
      this.outputs = list.outputs;
      this.inputs = list.inputs;
      this.error = null;
      track('audio.devices_listed', { reason, outputs: list.outputs.length, inputs: list.inputs.length }, 'debug');
    } catch (e) {
      this.error = String(e);
      track('audio.devices_error', { reason, error: this.error }, 'error');
    }
  }
}

export const audioDevices = new AudioDevices();

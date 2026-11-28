<script lang="ts">
  import House from '@lucide/svelte/icons/house';
  import Drum from '@lucide/svelte/icons/drum';
  import Ear from '@lucide/svelte/icons/ear';
  import AudioWaveform from '@lucide/svelte/icons/audio-waveform';
  import Metronome from '@lucide/svelte/icons/metronome';
  import ChartLine from '@lucide/svelte/icons/chart-line';
  import Settings from '@lucide/svelte/icons/settings';
  import type { ViewId } from './views';

  let { view, size = 18 }: { view: ViewId; size?: number } = $props();

  const icons = {
    home: House,
    ritmo: Drum,
    orecchio: Ear,
    accordatore: AudioWaveform,
    metronomo: Metronome,
    progressi: ChartLine,
    impostazioni: Settings,
  } as const;

  const Icon = $derived(icons[view]);
</script>

<Icon {size} aria-hidden="true" />

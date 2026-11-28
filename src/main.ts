import { mount } from 'svelte';
import App from './App.svelte';
import './lib/design-system/base.css';
import { applyTokens } from './lib/design-system/tokens';
import { startActivityLog } from './lib/log';

applyTokens();
startActivityLog();

const app = mount(App, { target: document.getElementById('app')! });

export default app;

import { mount } from 'svelte';
import App from './App.svelte';
import './lib/design-system/tokens.css';
import { startActivityLog } from './lib/log';

startActivityLog();

const app = mount(App, { target: document.getElementById('app')! });

export default app;

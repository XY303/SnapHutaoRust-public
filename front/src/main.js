import { createApp } from 'vue';
import App from './App.vue';
import { router } from './router/index.js';

import './styles/tokens.css';
import './styles/base.css';
import './styles/components.css';
import './styles/animations.css';
import './styles/pages.css';

createApp(App).use(router).mount('#app');

import { router } from './router.js';
import { tg, tgUser } from './tg.js';
import { createHome } from './screens/home.js';

const app = document.getElementById('app');

tg.ready();
tg.expand();
tg.setHeaderColor('#0A0A0C');
tg.setBackgroundColor('#0A0A0C');

app.appendChild(router.root());

router.push((el) => createHome(el, tgUser()), { transition: 'fade' });

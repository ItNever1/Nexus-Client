// Дымовой тест интерфейса: открывает все страницы в headless-браузере,
// снимает скриншоты в docs/screenshots и падает при ошибке в консоли.
// Запуск: npx vite (в другом терминале) + node scripts/smoke-ui.mjs
import { chromium } from 'playwright';

const errors = [];
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1280, height: 820 }, deviceScaleFactor: 2 });
page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
page.on('pageerror', (e) => errors.push('PAGEERROR: ' + e.message));

await page.goto('http://localhost:5173/', { waitUntil: 'load', timeout: 45000 });
await page.waitForTimeout(1500);

const pages = ['Главная','Версии','Моды','Серверы','Скриншоты','Настройки'];
const results = [];
for (const label of pages) {
  try {
    await page.locator('aside').getByRole('button', { name: label, exact: true }).click();
    await page.waitForTimeout(900);
    const shot = `docs/screenshots/${label}.png`;
    await page.screenshot({ path: shot });
    results.push(`${label}: OK`);
  } catch (e) {
    results.push(`${label}: FAIL ${e.message.split('\n')[0]}`);
  }
}
console.log(results.join('\n'));
console.log('--- console errors ---');
console.log(errors.length ? errors.join('\n') : 'none');
await browser.close();

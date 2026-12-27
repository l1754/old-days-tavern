import { readFile } from 'node:fs/promises';

export async function assertTarget(page) {
  const expected = JSON.parse(await readFile(new URL('../apps/desktop/package.json', import.meta.url), 'utf8')).version;
  await page.waitForFunction(() => !!window.__TAURI_INTERNALS__);
  const boot = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('bootstrap'));
  if (boot.app_version !== expected) {
    throw Error(`Expected desktop ${expected}; connected to ${boot.app_version ?? 'a legacy build'}. Close other QA instances before running this suite.`);
  }
  return boot;
}

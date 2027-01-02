import {execFileSync} from 'node:child_process';
import {mkdtemp, mkdir, rm, writeFile} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {dirname, join} from 'node:path';
import {setTimeout as sleep} from 'node:timers/promises';
import {fileURLToPath} from 'node:url';

const endpoint = process.env.CHROME_CDP ?? 'http://localhost:29229';
const demo = process.env.ONEBAR_DEMO_URL ?? 'https://d1ovoo.github.io/onebar/demo/';
const output = fileURLToPath(new URL('../public/demo-capture.mp4', import.meta.url));
const {webSocketDebuggerUrl} = await fetch(new URL('/json/version', endpoint)).then((r) => r.json());
const socket = new WebSocket(webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
  socket.addEventListener('open', resolve, {once: true});
  socket.addEventListener('error', reject, {once: true});
});

let id = 0;
let sessionId;
const pending = new Map();
socket.addEventListener('message', ({data}) => {
  const response = JSON.parse(data);
  const request = pending.get(response.id);
  if (request) {
    pending.delete(response.id);
    if (response.error) request.reject(new Error(response.error.message));
    else request.resolve(response.result);
  }
});
const send = (method, params = {}, session = sessionId) => new Promise((resolve, reject) => {
  const requestId = ++id;
  const timeout = setTimeout(() => {
    pending.delete(requestId);
    reject(new Error(`CDP timed out: ${method}`));
  }, 15000);
  pending.set(requestId, {
    resolve: (result) => { clearTimeout(timeout); resolve(result); },
    reject: (error) => { clearTimeout(timeout); reject(error); },
  });
  socket.send(JSON.stringify({id: requestId, method, params, sessionId: session ?? undefined}));
});
const evaluate = async (expression) => {
  const response = await send('Runtime.evaluate', {expression, returnByValue: true, userGesture: true});
  if (response.exceptionDetails) throw new Error(response.exceptionDetails.exception?.description ?? expression);
  return response.result.value;
};
const waitFor = async (expression) => {
  const deadline = Date.now() + 15000;
  do {
    if (await evaluate(`Boolean(${expression})`)) return;
    await sleep(75);
  } while (Date.now() < deadline);
  throw new Error(`Page did not reach: ${expression}`);
};
const get = (selector) => `document.querySelector(${JSON.stringify(selector)})`;
const click = (selector) => evaluate(`${get(selector)}.click()`);
const scroll = (selector, block = 'center') =>
  evaluate(`${get(selector)}.scrollIntoView({block: '${block}', behavior: 'instant'})`);

const directory = await mkdtemp(join(tmpdir(), 'onebar-capture-'));
let context;
let frames = 0;
const shot = async (hold = 1) => {
  const {data} = await send('Page.captureScreenshot', {format: 'png', fromSurface: true});
  const png = Buffer.from(data, 'base64');
  await Promise.all(Array.from({length: hold}, () =>
    writeFile(join(directory, `frame-${String(frames++).padStart(3, '0')}.png`), png)));
};

try {
  ({browserContextId: context} = await send('Target.createBrowserContext'));
  const {targetId} = await send('Target.createTarget', {url: 'about:blank', browserContextId: context});
  ({sessionId} = await send('Target.attachToTarget', {targetId, flatten: true}));
  await Promise.all([
    send('Page.enable'),
    send('Network.enable'),
    send('Emulation.setDeviceMetricsOverride', {width: 390, height: 844, deviceScaleFactor: 2, mobile: true}),
    send('Emulation.setTouchEmulationEnabled', {enabled: true}),
  ]);
  await send('Page.navigate', {url: demo});
  const subject = 'a[href$="maths-year-9.html"]';
  const lesson = 'a[href$="oak-further-demonstrating-of-pythagoras-theorem.html"]';
  await waitFor(get(subject));
  await click(subject);
  await waitFor(`${get(lesson)}?.innerText.includes('MB') && navigator.serviceWorker.controller`);
  await shot(36);
  console.log('Recorded lesson list with its download size.');

  const save = '#save';
  const watch = '[data-way="watch"]';
  const voice = '[data-way="voice"]';
  await click(lesson);
  await waitFor(`${get(save)} && !${get(save)}.hidden`);
  await shot(29);
  await click(voice);
  await waitFor(`${get(voice)}.classList.contains('on')`);
  await shot(26);
  await click(watch);
  await waitFor(`${get(watch)}.classList.contains('on')`);
  await scroll(save);
  await shot(12);
  await click(save);
  await waitFor(`${get('#state')}?.textContent.includes('Saved. It works without internet.')`);
  await scroll('#remove');
  await shot(18);
  console.log('Recorded switching to Voice only and saving Watch with its quiz.');

  await send('Network.emulateNetworkConditions', {offline: true, latency: 0, downloadThroughput: 0, uploadThroughput: 0});
  await send('Page.reload');
  await waitFor(`!navigator.onLine && ${get('#state')}?.textContent.includes('Saved. It works without internet.')`);
  await evaluate(`void ${get('#video')}.play()`);
  await waitFor(`${get('#video')}.currentTime > 0 && !${get('#video')}.paused`);
  await scroll('#video');
  const start = performance.now();
  for (let i = 0; i < 33; i++) {
    await sleep(Math.max(0, start + i * (1000 / 30) - performance.now()));
    await shot();
  }
  await evaluate(`${get('#video')}.pause()`);
  await click('#quiz button');
  await waitFor(`${get('#quiz')}?.querySelectorAll('button').length > 1`);
  await evaluate(`[...${get('#quiz')}.querySelectorAll('button')].find((button) => button.textContent.startsWith('After the lesson')).click()`);
  await waitFor(`!navigator.onLine && ${get('#quiz h2')}?.textContent.startsWith('After the lesson: 1 of')`);
  await scroll('#quiz', 'start');
  await shot(26);
  console.log('Verified playback and quiz after reload with Chrome offline.');

  await mkdir(dirname(output), {recursive: true});
  execFileSync(process.env.FFMPEG ?? 'ffmpeg', [
    '-hide_banner', '-loglevel', 'error', '-y', '-framerate', '30', '-i', join(directory, 'frame-%03d.png'),
    '-vf', 'scale=468:1012:flags=lanczos', '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-crf', '23',
    '-maxrate', '480k', '-bufsize', '240k', '-movflags', '+faststart', output,
  ], {stdio: 'inherit'});
  console.log(`Encoded ${frames} frames to ${output}.`);
} finally {
  try {
    if (context) await send('Target.disposeBrowserContext', {browserContextId: context}, null);
  } finally {
    socket.close();
    await rm(directory, {recursive: true, force: true});
  }
}

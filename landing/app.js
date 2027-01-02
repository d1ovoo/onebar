'use strict';

const speed = document.querySelector('#speed');
const lesson = document.querySelector('#lesson');
const saving = document.querySelector('#saving');
const transferStatus = document.querySelector('#transfer-status');
const measurements = new Map(
  [...document.querySelectorAll('[data-lesson]')].map(row => [row.dataset.lesson, row.dataset])
);
const readings = [...document.querySelectorAll('.reading')].map(row => ({
  format: row.dataset.format,
  size: row.querySelector('.reading-size'),
  time: row.querySelector('strong'),
  bar: row.querySelector('.meter span')
}));

function formatTime(mb, kbps) {
  const hundredths = Math.round(mb * 800000 / kbps);
  const hours = Math.floor(hundredths / 360000);
  const minutes = Math.floor(hundredths / 6000) % 60;
  const seconds = (hundredths % 6000 / 100).toFixed(2).replace(/\.?0+$/, '');
  return [hours && `${hours} h`, minutes && `${minutes} min`, `${seconds} s`].filter(Boolean).join(' ');
}

function updateTransfer(announce) {
  const sizes = measurements.get(lesson.value);
  const kbps = Number(speed.value);
  const valid = kbps > 0 && sizes && readings.every(({format}) => Number(sizes[format]) > 0);
  const times = readings.map(({format, size, time, bar}) => {
    const mb = valid ? Number(sizes[format]) : 0;
    size.textContent = valid ? `${sizes[format]} MB` : '—';
    time.textContent = valid ? formatTime(mb, kbps) : '—';
    bar.style.width = valid ? `${mb / Number(sizes.original) * 100}%` : '0%';
    return time.textContent;
  });
  saving.textContent = valid ? `${((1 - Number(sizes.av1) / Number(sizes.original)) * 100).toFixed(2)}% less data with AV1` : 'No estimate available';
  if (announce) {
    transferStatus.textContent = valid
      ? `Original ${times[0]}; H.264 ${times[1]}; AV1 ${times[2]}. ${saving.textContent}.`
      : saving.textContent;
  }
}

for (const input of [speed, lesson]) {
  input.disabled = false;
  input.addEventListener('change', () => updateTransfer(true));
}
updateTransfer(false);

const tablist = document.querySelector('.mode-tabs');
const tabs = [...tablist.querySelectorAll('[role="tab"]')];
const modeAmount = document.querySelector('#mode-amount');
const modeDetail = document.querySelector('#mode-detail');
const panels = tabs.map(tab => document.getElementById(tab.getAttribute('aria-controls')));

function selectMode(index) {
  tabs.forEach((tab, i) => {
    const active = i === index;
    tab.setAttribute('aria-selected', String(active));
    tab.tabIndex = active ? 0 : -1;
    panels[i].hidden = !active;
  });
  modeAmount.textContent = panels[index].dataset.amount;
  modeDetail.textContent = panels[index].dataset.detail;
}

tabs.forEach((tab, index) => {
  panels[index].tabIndex = 0;
  tab.addEventListener('click', () => selectMode(index));
  tab.addEventListener('keydown', event => {
    let next;
    if (event.key === 'ArrowRight') next = (index + 1) % tabs.length;
    else if (event.key === 'ArrowLeft') next = (index + tabs.length - 1) % tabs.length;
    else if (event.key === 'Home') next = 0;
    else if (event.key === 'End') next = tabs.length - 1;
    else return;
    event.preventDefault();
    selectMode(next);
    tabs[next].focus();
  });
});
tablist.hidden = false;

const copyStatus = document.querySelector('.copy-status');
for (const button of document.querySelectorAll('.commands button')) {
  button.hidden = false;
  button.addEventListener('click', async () => {
    const code = button.previousElementSibling;
    try {
      await navigator.clipboard.writeText(code.textContent);
      copyStatus.textContent = 'Command copied.';
    } catch {
      const selection = window.getSelection();
      if (selection) {
        const range = document.createRange();
        range.selectNodeContents(code);
        selection.removeAllRanges();
        selection.addRange(range);
      }
      copyStatus.textContent = 'Clipboard unavailable. Copy the command manually.';
    }
  });
}

const motion = matchMedia('(prefers-reduced-motion: no-preference)');
const hero = document.querySelector('.hero');
const counterStates = [...document.querySelectorAll('[data-count]')].map(element => ({
  element, value: Number(element.dataset.count), final: element.textContent,
  places: (element.dataset.count.split('.')[1] || '').length
}));

function countUp(state) {
  if (!motion.matches) return;
  const start = performance.now();
  function tick(now) {
    const progress = Math.max(0, Math.min(1, (now - start) / 950));
    if (!motion.matches || progress === 1) {
      state.element.textContent = state.final;
      return;
    }
    state.element.textContent = (state.value * (1 - (1 - progress) ** 3)).toFixed(state.places);
    requestAnimationFrame(tick);
  }
  requestAnimationFrame(tick);
}

if ('IntersectionObserver' in window) {
  const observer = new IntersectionObserver(entries => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      if (motion.matches) {
        if (entry.target.hasAttribute('data-reveal')) entry.target.classList.add('revealed');
        const state = counterStates.find(counter => counter.element === entry.target);
        if (state) countUp(state);
      }
      observer.unobserve(entry.target);
    }
  }, {threshold: 0.2});
  document.querySelectorAll('[data-reveal]').forEach(section => observer.observe(section));
  counterStates.forEach(({element}) => observer.observe(element));
}

let scrollFrame;
function updateHeroProgress() {
  scrollFrame = undefined;
  if (!motion.matches) return;
  const bounds = hero.getBoundingClientRect();
  if (bounds.bottom <= 0) return;
  const progress = Math.max(0, Math.min(1, -bounds.top / bounds.height));
  hero.style.setProperty('--p', progress.toFixed(3));
}

window.addEventListener('scroll', () => {
  if (motion.matches && scrollFrame === undefined) scrollFrame = requestAnimationFrame(updateHeroProgress);
}, {passive: true});

const canvas = document.querySelector('.relay-pulse');
const relay = canvas.parentElement;
const replay = document.querySelector('.relay-replay');
const context = canvas.getContext('2d');

if (context) {
  const duration = 4300;
  const lanes = [41, 65, 89, 114, 145, 176, 201, 225, 249];
  let start;
  let frame;
  function paint(elapsed) {
    const width = canvas.width / 1000;
    const height = canvas.height / 290;
    context.setTransform(width, 0, 0, height, 0, 0);
    context.clearRect(0, 0, 1000, 290);
    const envelope = Math.min(1, elapsed / 420, (duration - elapsed) / 480);
    const moving = motion.matches && envelope > 0;
    for (let i = 0; i < 45; i++) {
      const x = 42 + (i * 137 % 915);
      const y = 25 + (i * 67 % 237);
      context.fillStyle = i % 7 === 0 ? '#e4ccff99' : '#b793ff58';
      context.beginPath();
      context.arc(x, y, i % 7 === 0 ? 1.8 : .85, 0, Math.PI * 2);
      context.fill();
    }
    if (!moving) return;
    context.save();
    context.globalAlpha = envelope;
    context.shadowColor = '#ac7dff';
    context.shadowBlur = 10 * width;
    for (let i = 0; i < 30; i++) {
      const t = (elapsed / (1400 + i % 4 * 215) + i * .197) % 1;
      const x = 43 + 485 * t;
      const y = 145 + (lanes[i % lanes.length] - 145) * (1 - t * t * (3 - 2 * t));
      context.fillStyle = i % 3 === 0 ? '#f8dcff' : '#c69aff';
      context.fillRect(x, y, i % 3 === 0 ? 12 : 4, i % 3 === 0 ? 2 : 1.5);
    }
    for (let i = 0; i < 4; i++) {
      const t = (elapsed / 1500 + i * .24) % 1;
      const x = 535 + 415 * t;
      context.fillStyle = i === 0 ? '#fff2ff' : '#cf9dff';
      context.fillRect(x, 144, i === 0 ? 24 : 9, 2.3);
    }
    context.restore();
  }

  function step(now) {
    frame = undefined;
    const elapsed = motion.matches ? Math.min(duration, now - start) : duration;
    paint(elapsed);
    if (elapsed < duration) frame = requestAnimationFrame(step);
  }

  function fitCanvas() {
    const ratio = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = Math.round(canvas.clientWidth * ratio);
    canvas.height = Math.round(canvas.clientHeight * ratio);
    paint(frame === undefined ? duration : Math.min(duration, performance.now() - start));
  }

  function animateRelay() {
    if (!motion.matches) return;
    start = performance.now();
    if (frame === undefined) frame = requestAnimationFrame(step);
  }

  replay.hidden = false;
  replay.addEventListener('click', animateRelay);
  if ('ResizeObserver' in window) new ResizeObserver(fitCanvas).observe(relay);
  else window.addEventListener('resize', fitCanvas);
  fitCanvas();
  animateRelay();
}

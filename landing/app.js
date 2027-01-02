'use strict';

const speeds = [...document.querySelectorAll('#speed button')];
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

function formatTime(hundredths) {
  const hours = Math.floor(hundredths / 360000);
  const minutes = Math.floor(hundredths / 6000) % 60;
  const seconds = (hundredths % 6000 / 100).toFixed(2).replace(/\.?0+$/, '');
  return [hours && `${hours} h`, minutes && `${minutes} min`, `${seconds} s`].filter(Boolean).join(' ');
}

function updateTransfer(announce) {
  const sizes = measurements.get(lesson.value);
  const kbps = Number(speeds.find(button => button.getAttribute('aria-pressed') === 'true')?.value);
  const valid = kbps > 0 && sizes && readings.every(({format}) => Number(sizes[format]) > 0);
  const times = readings.map(({format, size, time, bar}) => {
    const mb = valid ? Number(sizes[format]) : 0;
    size.textContent = valid ? `${sizes[format]} MB` : '—';
    time.textContent = valid ? formatTime(Math.round(mb * 800000 / kbps)) : '—';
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

for (const button of speeds) {
  button.disabled = false;
  button.addEventListener('click', () => {
    selectSpeed(speeds, button);
    updateTransfer(true);
  });
}
lesson.disabled = false;
lesson.addEventListener('change', () => updateTransfer(true));
updateTransfer(false);

function selectSpeed(buttons, selected) {
  for (const button of buttons) button.setAttribute('aria-pressed', String(button === selected));
}

const showcase = document.querySelector('.stage');
const showcaseSpeeds = [...showcase.querySelectorAll('[data-kbps]')];
const showcaseTimes = [...showcase.querySelectorAll('[data-mb]')];
const showcaseStatus = document.querySelector('#showcase-status');
const standard = showcase.querySelector('.standard');
const standardMeter = standard.querySelector('.stage-meter span');
const standardResult = standard.querySelector('.lesson-result');

for (const button of showcaseSpeeds) {
  button.disabled = false;
  button.addEventListener('click', () => {
    selectSpeed(showcaseSpeeds, button);
    const kbps = Number(button.dataset.kbps);
    const times = showcaseTimes.map(time => {
      const seconds = Math.round(Number(time.dataset.mb) * 8000 / kbps);
      const minutes = Math.floor(seconds / 60);
      time.textContent = minutes ? `${minutes}m ${seconds % 60}s` : `${seconds}s`;
      return formatTime(seconds * 100);
    });
    const transferredMb = Number(showcase.dataset.elapsed) * kbps / 8000;
    const progress = Math.min(100, transferredMb / Number(showcaseTimes[0].dataset.mb) * 100);
    const complete = progress === 100;
    standard.toggleAttribute('data-incomplete', !complete);
    standardMeter.style.width = `${progress.toFixed(2)}%`;
    const speed = button.firstElementChild.textContent;
    standardResult.textContent = complete ? `Loaded on ${speed}` : `Downloading on ${speed} · ${Math.round(progress)}%`;
    showcaseStatus.textContent = `Estimated full downloads: standard video ${times[0]}; onebar ${times[1]}. Standard video in the illustration: ${standardResult.textContent}.`;
  });
}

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
  let reset;
  button.hidden = false;
  button.addEventListener('click', async () => {
    const code = button.previousElementSibling;
    try {
      await navigator.clipboard.writeText(code.textContent);
      clearTimeout(reset);
      button.textContent = 'Copied';
      reset = setTimeout(() => { button.textContent = 'Copy'; }, 1800);
      copyStatus.textContent = `Copied: ${code.textContent}`;
    } catch {
      clearTimeout(reset);
      button.textContent = 'Copy';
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
function countUp(state, start) {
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

if ('IntersectionObserver' in window && motion.matches) {
  const counters = new Map();
  const observer = new IntersectionObserver(entries => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      if (motion.matches) {
        if (entry.target.hasAttribute('data-reveal')) entry.target.classList.add('revealed');
        const state = counters.get(entry.target);
        if (state) countUp(state, entry.time);
      }
      observer.unobserve(entry.target);
    }
  }, {threshold: 0.2});
  document.querySelectorAll('[data-reveal]').forEach(section => observer.observe(section));
  for (const element of document.querySelectorAll('[data-count]')) {
    if (element.getBoundingClientRect().top < window.innerHeight) continue;
    const places = (element.dataset.count.split('.')[1] || '').length;
    counters.set(element, { element, value: Number(element.dataset.count), final: element.textContent, places });
    element.textContent = (0).toFixed(places);
    observer.observe(element);
  }
  motion.addEventListener('change', () => {
    if (motion.matches) return;
    for (const [element, state] of counters) {
      observer.unobserve(element);
      element.textContent = state.final;
    }
  });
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

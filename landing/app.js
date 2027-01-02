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

if ('IntersectionObserver' in window && matchMedia('(prefers-reduced-motion: no-preference)').matches) {
  const observer = new IntersectionObserver(entries => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      entry.target.classList.add('revealed');
      observer.unobserve(entry.target);
    }
  }, {threshold: 0.2});
  document.querySelectorAll('[data-reveal]').forEach(section => observer.observe(section));
}

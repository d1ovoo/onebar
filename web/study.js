// Ways to study with less data, captions, speed and jumps. Without this script the links open the files.
window.study = function (video, plays, use) {
  'use strict';
  var doc = document, wanted = 0, tools = doc.getElementById('tools');
  function each(list, f) { for (var i = 0; i < list.length; i++) f(list[i]); }
  function keep(name, value) { try { localStorage.setItem(name, value); } catch (e) {} }
  function kept(name) { try { return localStorage.getItem(name); } catch (e) { return null; } }
  function add(parent, tag, text) {
    var e = doc.createElement(tag);
    e.textContent = text;
    parent.appendChild(e);
    return e;
  }

  // Captions are on unless the student turned them off. They use data only once the lesson plays.
  var track = video.textTracks && video.textTracks[0];
  if (track) video.addEventListener('play', function start() {
    video.removeEventListener('play', start);
    if (kept('captions') !== 'off') track.mode = 'showing';
    if (video.textTracks.addEventListener) setTimeout(function () {
      video.textTracks.addEventListener('change', function () {
        keep('captions', track.mode === 'showing' ? 'on' : 'off');
      });
    }, 500);
  });

  each([-10, 10], function (by) {
    var b = add(tools, 'button', by < 0 ? 'Back 10 s' : 'Forward 10 s');
    b.className = 'plain';
    b.onclick = function () {
      if (video.readyState > 0) video.currentTime = Math.max(0, Math.min(video.currentTime + by, video.duration || 1e9));
    };
  });
  if ('playbackRate' in video) {
    var speed = add(add(tools, 'label', 'Speed '), 'select', '');
    each(['0.75', '1', '1.25', '1.5', '2'], function (v) {
      add(speed, 'option', v === '1' ? 'Normal' : v + '\u00d7').value = v;
    });
    speed.value = kept('speed') || '1';
    if (speed.selectedIndex < 0) speed.value = '1';
    speed.onchange = function () {
      keep('speed', speed.value);
      // Loading another file sets the speed back to the default one.
      video.defaultPlaybackRate = video.playbackRate = +speed.value;
    };
    speed.onchange();
  }
  tools.hidden = false;

  // All ways use the same player, so the place in the lesson, the speed and the captions stay.
  video.addEventListener('timeupdate', function () { if (video.readyState > 0 && video.currentTime > 0) wanted = video.currentTime; });
  video.addEventListener('loadedmetadata', function () { if (wanted > 0 && video.currentTime < 1) video.currentTime = wanted; });
  var ways = [], files = [];
  function choose(way) {
    var playing = !video.paused, other = doc.getElementById('other'), sources = video.getElementsByTagName('source');
    each(ways, function (w) { w.className = w === way ? 'on' : ''; });
    video.className = way.getAttribute('data-way');
    if (other) other.hidden = video.className !== 'watch' || way.file.src === sources[sources.length - 1].src;
    var data = doc.getElementById('data'), state = doc.getElementById('state');
    data.textContent = data.textContent.replace(/[\d.]+/, mb(way.file));
    if (state) state.textContent = '';
    video.src = way.file.src;
    use(way.file);
    if (playing) video.play();
  }
  function mb(file) {
    var bytes = +file.getAttribute('data-bytes');
    return (bytes / 1e6).toFixed(bytes < 9.95e6 ? 1 : 0);
  }
  // For update.js: the file that gets a new version becomes the chosen one.
  window.study.choose = function (src) {
    each(ways, function (w) { if (w.file.src === src && w.className !== 'on') choose(w); });
  };
  each(doc.querySelectorAll('[data-way]'), function (way) {
    var small = plays(way.getAttribute('data-type')), file = doc.createElement('source');
    // Only newer phones play the slides.
    if (way.hidden && !small) return;
    way.hidden = false;
    ways.push(way);
    file.src = small ? way.href.replace(/[^\/]*$/, way.getAttribute('data-file')) : way.href;
    file.setAttribute('data-bytes', way.getAttribute(small ? 'data-few' : 'data-many'));
    // The same element as in app.js, which knows that the videos belong together.
    each(video.getElementsByTagName('source'), function (s) { if (s.src === file.src) file = s; });
    way.file = file;
    files.push(file.src);
    way.getElementsByTagName('span')[0].textContent = mb(file) + ' MB';
    way.onclick = function () { choose(way); return false; };
    // Whoever needs the older video gets it again after listening.
    var other = doc.getElementById('other'), sources = video.getElementsByTagName('source');
    if (other && way.getAttribute('data-way') === 'watch') other.getElementsByTagName('button')[0].addEventListener('click', function () {
      way.file = sources[sources.length - 1];
      way.getElementsByTagName('span')[0].textContent = mb(way.file) + ' MB';
    });
    if (location.hash === '#' + way.getAttribute('data-way')) choose(way);
  });

  // Open what is on this phone, so that it is not fetched in another form.
  if (window.caches && window.Promise) caches.open('saved').then(function (c) {
    return Promise.all(files.map(function (f) { return c.match(f); }));
  }).then(function (found) {
    for (var i = 0; i < found.length; i++) if (found[i]) return i && video.paused && !video.className && choose(ways[i]);
  }).catch(function () {});
};

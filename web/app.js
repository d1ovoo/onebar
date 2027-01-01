// Old phones run this too, so it uses only old JavaScript. Without it, everything except saving
// inside the browser still works.
(function () {
  'use strict';
  var doc = document, root = doc.documentElement.getAttribute('data-root');
  var PIECE = 262144, saving;
  function id(name) { return doc.getElementById(name); }
  function mb(bytes) { return (bytes / 1e6).toFixed(bytes < 9.95e6 ? 1 : 0); }
  function plays(type) { var v = doc.createElement('video'); return !!(v.canPlayType && v.canPlayType(type)); }

  // Sizes are written for phones that need the larger file. Show the smaller one if it will play.
  if (plays('video/mp4; codecs="av01.0.05M.08, opus"')) {
    var sizes = doc.querySelectorAll('[data-small]');
    for (var i = 0; i < sizes.length; i++) sizes[i].textContent = sizes[i].getAttribute('data-small');
  }

  // A pack (SD card, USB stick, Kiwix) is already on the device, so there is nothing to save.
  var offline = !doc.documentElement.hasAttribute('data-pack') &&
    'serviceWorker' in navigator && window.caches && window.fetch && window.Promise;
  if (offline) navigator.serviceWorker.register(root + 'sw.js').catch(function () {});

  var video = id('video');
  if (video) lesson();
  if (id('saved')) savedList();
  practice();
  if (offline) units();

  // The quiz script costs nothing until somebody opens a quiz or comes back to one.
  function practice() {
    var quiz = id('quiz'), started;
    try { started = localStorage.getItem('onebar-who'); } catch (e) { return; }
    function load() {
      var s = doc.createElement('script');
      s.src = root + 'quiz.js';
      s.onerror = function () { if (quiz) quiz.getElementsByTagName('button')[0].disabled = false; };
      doc.body.appendChild(s);
    }
    if (quiz) {
      quiz.hidden = false;
      quiz.getElementsByTagName('button')[0].onclick = function () { this.disabled = true; load(); };
    }
    if (started && (id('review') || (quiz && location.hash === '#review'))) load();
  }

  // The first file that plays here, or the last one, which plays everywhere.
  function choose(sources) {
    for (var i = 0; i < sources.length; i++) if (plays(sources[i].getAttribute('type'))) return sources[i];
    return sources[sources.length - 1];
  }
  function size(source) { return +source.getAttribute('data-bytes'); }
  function wait(ms) { return new Promise(function (go) { setTimeout(go, ms); }); }
  function problem(e) {
    return e.name === 'QuotaExceededError'
      ? 'There is not enough free space on this phone. Remove a saved lesson or delete some files, then continue.'
      : e.message === 'changed' ? 'This lesson has changed. Open this page again, then continue.'
      : 'The connection stopped. What was already saved is kept.';
  }

  // What this phone has of one lesson.
  function copy(cache, page, src, total) {
    function bytes() {
      return cache.keys().then(function (keys) {
        var n = keys.filter(function (k) { return k.url.indexOf(src + '?piece=') === 0; }).length;
        return Math.min(total, n * PIECE);
      });
    }
    // Deletes the pieces, or everything that belongs to this lesson.
    function drop(onlyPieces) {
      var folder = src.replace(/[^\/]*$/, '');
      return cache.keys().then(function (keys) {
        return Promise.all(keys.map(function (k) {
          var mine = k.url === page || k.url.indexOf(folder) === 0;
          if (mine && (!onlyPieces || k.url.indexOf('?piece=') > 0)) return cache.delete(k);
        }));
      });
    }
    return { cache: cache, page: page, src: src, total: total, bytes: bytes, drop: drop };
  }

  function lesson() {
    var sources = video.getElementsByTagName('source'), file = choose(sources);
    var standard = sources[sources.length - 1], other = id('other');
    if (file !== standard) {
      other.hidden = false;
      other.getElementsByTagName('button')[0].onclick = function () {
        var at = video.currentTime;
        file = standard;
        video.src = standard.src;
        video.onloadedmetadata = function () { video.currentTime = at; };
        video.play();
        other.hidden = true;
        id('data').textContent = 'Uses ' + mb(size(file)) + ' MB';
        refresh();
      };
    }

    var save = id('save'), remove = id('remove'), share = id('share'), state = id('state');
    var page = location.href.split(/[?#]/)[0], cache, working = false, saved = false;
    function refresh() {}
    if (share && navigator.share) {
      share.hidden = false;
      share.onclick = function () {
        if (!saved || !sendsFiles()) return navigator.share({ title: doc.title, url: page }).catch(function () {});
        // Quick Share, Bluetooth and AirDrop need no internet.
        cache.match(file.src).then(function (r) { return r.blob(); }).then(function (b) {
          return navigator.share({ title: doc.title, files: [new File([b], doc.title.replace(/[^A-Za-z0-9]+/g, '-') + '.mp4', { type: 'video/mp4' })] });
        }).catch(function (e) {
          if (e.name !== 'AbortError') state.textContent = 'This phone cannot send it. Download the video file below and send that.';
        });
      };
    }
    if (!offline) return;

    // Chrome refuses more than 50 MB.
    function sendsFiles() {
      return navigator.canShare && size(file) < 50e6 &&
        navigator.canShare({ files: [new File(['x'], 'x.mp4', { type: 'video/mp4' })] });
    }
    function mine() { return copy(cache, page, file.src, size(file)); }
    refresh = function () {
      if (working || !cache) return;
      Promise.all([cache.match(page), mine().bytes()]).then(function (found) {
        var done = found[1];
        saved = !!found[0];
        save.hidden = saved;
        save.disabled = false;
        remove.hidden = !saved && !done;
        remove.textContent = saved ? 'Remove from this phone' : 'Delete the saved part';
        save.textContent = done ? 'Continue saving' : 'Save to this phone (' + mb(size(file)) + ' MB)';
        share.textContent = saved && sendsFiles() ? 'Send the video to another phone' : 'Share';
        if (saved) state.textContent = 'Saved. You can watch it without internet.';
        else if (done) state.textContent = mb(done) + ' of ' + mb(size(file)) + ' MB are on this phone.';
      });
    };
    save.onclick = function () {
      working = true;
      save.disabled = true;
      save.textContent = 'Saving';
      remove.hidden = true;
      saver().then(function (s) {
        return s.save(mine(), doc, function (done) { state.textContent = mb(done) + ' of ' + mb(size(file)) + ' MB'; });
      }).then(function () {
        working = false;
        refresh();
      }).catch(function (e) {
        working = false;
        refresh();
        wait(50).then(function () { state.textContent = problem(e); });
      });
    };
    remove.onclick = function () {
      mine().drop(false).then(function () { state.textContent = 'Removed from this phone.'; refresh(); });
    };
    caches.open('saved').then(function (c) { cache = c; refresh(); }).catch(function () {});
  }

  // Saving needs more script. It is loaded when somebody saves, or has saved before.
  function saver() {
    return saving = saving || new Promise(function (done, fail) {
      var s = doc.createElement('script');
      s.src = root + 'save.js';
      s.onload = function () { done(window.onebarSave({ PIECE: PIECE, copy: copy, choose: choose, size: size, mb: mb, problem: problem, wait: wait })); };
      s.onerror = function (e) { saving = null; fail(e); };
      doc.body.appendChild(s);
    });
  }

  function units() {
    [].forEach.call(doc.querySelectorAll('.unit'), function (box) {
      var button = box.firstChild;
      function ready() { return saver().then(function (s) { return s.unit(box); }); }
      box.hidden = false;
      button.onclick = function () {
        button.disabled = true;
        ready().then(function () { button.onclick(); }, function (e) { button.disabled = false; box.lastChild.textContent = problem(e); });
      };
      caches.has('saved').then(function (yes) { if (yes) return ready(); }).catch(function () {});
    });
  }

  function savedList() {
    var list = id('saved'), empty = id('empty');
    if (/offline/.test(location.search)) id('offline').hidden = false;
    if (!offline) { empty.textContent = 'This browser cannot keep lessons. Use the download links on a lesson page instead.'; return; }
    caches.open('saved').then(function (cache) {
      return cache.keys().then(function (keys) {
        return Promise.all(keys.filter(function (k) { return /\/l\/[^\/]+\.html$/.test(k.url); }).map(function (k) {
          return cache.match(k).then(function (r) { return r.text(); }).then(function (html) {
            var item = doc.createElement('li'), link = doc.createElement('a'), name = doc.createElement('span');
            var saved = new DOMParser().parseFromString(html, 'text/html');
            name.textContent = saved.querySelector('h1').textContent;
            link.href = k.url;
            link.appendChild(name);
            item.appendChild(link);
            return item;
          });
        }));
      });
    }).then(function (items) {
      empty.hidden = items.length > 0;
      items.forEach(function (i) { list.appendChild(i); });
    });
  }
})();

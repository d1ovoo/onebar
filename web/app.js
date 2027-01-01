// Old phones run this too, so it uses only old JavaScript. Without it, everything except saving
// inside the browser still works.
(function () {
  'use strict';
  var doc = document, root = doc.documentElement.getAttribute('data-root');
  function id(name) { return doc.getElementById(name); }
  function mb(bytes) { return (bytes / 1e6).toFixed(bytes < 9.95e6 ? 1 : 0); }
  function plays(type) { var v = doc.createElement('video'); return !!(v.canPlayType && v.canPlayType(type)); }

  // Sizes are written for phones that need the larger file. Show the smaller one if it will play.
  if (plays('video/mp4; codecs="av01.0.05M.08, opus"')) {
    var sizes = doc.querySelectorAll('[data-small]');
    for (var i = 0; i < sizes.length; i++) sizes[i].textContent = sizes[i].getAttribute('data-small');
  }

  var offline = 'serviceWorker' in navigator && window.caches && window.fetch && window.Promise;
  if (offline) navigator.serviceWorker.register(root + 'sw.js').catch(function () {});

  var video = id('video');
  if (video) lesson();
  if (id('saved')) savedList();
  practice();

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

  function lesson() {
    var sources = video.getElementsByTagName('source'), file = sources[sources.length - 1];
    for (var i = 0; i < sources.length; i++) if (plays(sources[i].type)) { file = sources[i]; break; }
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
      // Only offered, not loaded: the other file costs the student data.
      watch(function () { return file !== standard; }, function () { other.open = true; });
    }

    function size(source) { return +source.getAttribute('data-bytes'); }
    var save = id('save'), remove = id('remove'), state = id('state');
    function refresh() {}
    if (!offline) return;

    // The file is fetched in pieces, and finished pieces are kept. A broken connection costs at most
    // one piece, not everything that was already paid for.
    var PIECE = 262144, page = location.href.split(/[?#]/)[0], cache, working = false;
    var extras = [root + 'style.css', root + 'app.js'];
    var track = video.getElementsByTagName('track')[0];
    if (track) extras.push(track.src);
    var quiz = id('quiz');
    if (quiz) {
      var media = quiz.getAttribute('data-media'), version = '?' + quiz.getAttribute('data-version');
      extras.push(root + 'quiz.js', media + 'questions.js' + version);
      for (var q = 1; q <= +quiz.getAttribute('data-pictures'); q++) extras.push(media + 'q' + q + '.webp' + version);
    }

    function pieces() {
      return cache.keys().then(function (keys) {
        return keys.filter(function (k) { return k.url.indexOf(file.src + '?piece=') === 0; }).length;
      });
    }
    refresh = function () {
      if (working) return;
      Promise.all([cache.match(page), pieces()]).then(function (found) {
        var done = Math.min(size(file), found[1] * PIECE);
        save.hidden = !!found[0];
        save.disabled = false;
        remove.hidden = !found[0] && !done;
        remove.textContent = found[0] ? 'Remove from this phone' : 'Delete the saved part';
        save.textContent = done ? 'Continue saving' : 'Save to this phone (' + mb(size(file)) + ' MB)';
        if (found[0]) state.textContent = 'Saved. You can watch it without internet.';
        else if (done) state.textContent = mb(done) + ' of ' + mb(size(file)) + ' MB are on this phone.';
      });
    };
    function wait(ms) { return new Promise(function (go) { setTimeout(go, ms); }); }

    function piece(n, tries) {
      var total = size(file), from = n * PIECE, to = Math.min(total, from + PIECE) - 1;
      var key = file.src + '?piece=' + n;
      return cache.match(key).then(function (have) {
        if (have) return;
        return fetch(file.src, { headers: { Range: 'bytes=' + from + '-' + to }, cache: 'no-store' }).then(function (r) {
          if (r.status !== 206 && r.status !== 200) throw new Error('status ' + r.status);
          return r.blob();
        }).then(function (b) {
          // A server without partial downloads sends the whole file each time: take our part.
          if (b.size === total) b = b.slice(from, to + 1);
          if (b.size !== to - from + 1) throw new Error('cut off');
          return cache.put(key, new Response(b));
        });
      }).catch(function (e) {
        if (tries > 0 && e.name !== 'QuotaExceededError') {
          return wait(2000).then(function () { return piece(n, tries - 1); });
        }
        throw e;
      });
    }

    save.onclick = function () {
      var total = size(file), count = Math.ceil(total / PIECE);
      working = true;
      save.disabled = true;
      save.textContent = 'Saving';
      remove.hidden = true;
      if (navigator.storage && navigator.storage.persist) navigator.storage.persist();
      function next(n) {
        state.textContent = mb(Math.min(total, n * PIECE)) + ' of ' + mb(total) + ' MB';
        return n < count ? piece(n, 3).then(function () { return next(n + 1); }) : null;
      }
      next(0).then(function () {
        var all = [];
        for (var n = 0; n < count; n++) all.push(cache.match(file.src + '?piece=' + n).then(function (r) { return r.blob(); }));
        return Promise.all(all);
      }).then(function (parts) {
        var whole = new Blob(parts, { type: 'video/mp4' });
        if (whole.size !== total) throw new Error('incomplete');
        return cache.put(file.src, new Response(whole, { headers: { 'Content-Type': 'video/mp4', 'Content-Length': total } }));
      }).then(function () {
        return fetch(page);
      }).then(function (r) {
        if (r.status !== 200) throw new Error('status ' + r.status);
        return r.clone().text().then(function (html) {
          // This tab can be older than the page, and then knows other quiz files.
          var now = /data-version="(\w+)"/.exec(html);
          if ((now ? now[1] : null) !== (quiz ? quiz.getAttribute('data-version') : null)) throw new Error('changed');
          return cache.addAll(extras);
        }).then(function () {
          return cache.put(page, r); // last: a saved page means that everything is there
        });
      }).then(function () { return drop(true); }).then(function () {
        working = false;
        refresh();
      }).catch(function (e) {
        working = false;
        refresh();
        wait(50).then(function () {
          state.textContent = e.name === 'QuotaExceededError'
            ? 'There is not enough free space on this phone. Remove a saved lesson or delete some files, then continue.'
            : e.message === 'changed' ? 'This lesson has changed. Open this page again, then continue.'
            : 'The connection stopped. What was already saved is kept.';
        });
      });
    };

    // Deletes the pieces, or everything that belongs to this lesson.
    function drop(onlyPieces) {
      var folder = file.src.replace(/[^\/]*$/, '');
      return cache.keys().then(function (keys) {
        return Promise.all(keys.map(function (k) {
          var mine = k.url === page || k.url.indexOf(folder) === 0;
          if (mine && (!onlyPieces || k.url.indexOf('?piece=') > 0)) return cache.delete(k);
        }));
      });
    }
    remove.onclick = function () {
      drop(false).then(function () { state.textContent = 'Removed from this phone.'; refresh(); });
    };
    caches.open('saved').then(function (c) { cache = c; refresh(); }).catch(function () {});
  }

  // Calls slow() once if the phone cannot keep up: in two checks in a row it dropped over a fifth of the
  // pictures, or played less than 80% of the time that passed although enough data was there.
  function watch(wanted, slow) {
    // readyState also falls when the decoder is too slow, so it cannot tell a slow phone from slow internet.
    function loaded() {
      for (var i = 0, b = video.buffered; i < b.length; i++) {
        if (b.start(i) <= video.currentTime && b.end(i) >= Math.min(video.duration, video.currentTime + 2)) return true;
      }
      return false;
    }
    var last, bad = 0, timer = setInterval(function () {
      if (!wanted()) { clearInterval(timer); return; }
      var q = video.getVideoPlaybackQuality ? video.getVideoPlaybackQuality() : { totalVideoFrames: 0, droppedVideoFrames: 0 };
      var now = { wall: Date.now(), at: video.currentTime, all: q.totalVideoFrames, lost: q.droppedVideoFrames };
      var usable = !video.paused && !video.seeking && !doc.hidden && loaded();
      if (last && usable) {
        var all = now.all - last.all, lost = now.lost - last.lost;
        var speed = (now.at - last.at) / video.playbackRate / ((now.wall - last.wall) / 1000);
        bad = (all >= 10 && lost > all * 0.2) || (speed >= 0 && speed < 0.8) ? bad + 1 : 0;
        if (bad === 2) { clearInterval(timer); slow(); }
      }
      last = usable ? now : null;
    }, 5000);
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

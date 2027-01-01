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

  var video = id('video'), quiz = id('quiz'), open = quiz && quiz.getElementsByTagName('button')[0], webp = '.webp';
  if (video) lesson();
  if (id('saved')) savedList();
  practice();
  if (offline && navigator.onLine && (video || id('review'))) {
    // Only phones that keep something fetch the script that keeps it up to date.
    Promise.all([caches.has('quiz'), caches.open('saved').then(function (c) { return c.keys(); })]).then(function (found) {
      if (found[0] || found[1].some(function (k) { return /\.html$/.test(k.url); })) script('update.js');
    }).catch(function () {});
  }

  function script(name, failed) {
    var s = doc.createElement('script');
    s.src = root + name;
    s.onerror = failed;
    doc.body.appendChild(s);
  }

  // The quiz script costs nothing until somebody opens a quiz or comes back to one.
  function practice() {
    var started, test = new Image(), kb = quiz && quiz.getAttribute('data-jpeg');
    test.onerror = function () { webp = '.jpg'; open.textContent = open.textContent.replace(/\d+ KB/, kb + ' KB'); };
    if (kb) test.src = 'data:image/webp;base64,UklGRhoAAABXRUJQVlA4TA4AAAAvAAAAAAcQEf0PRET/Aw==';
    try { started = localStorage.getItem('onebar-who'); } catch (e) { return; }
    function load() {
      script('quiz.js', function () { if (quiz) open.disabled = false; });
    }
    if (quiz) {
      quiz.hidden = false;
      open.onclick = function () { this.disabled = true; load(); };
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
    if (quiz) {
      var media = quiz.getAttribute('data-media'), version = '?' + quiz.getAttribute('data-version');
      extras.push(root + 'quiz.js', media + 'questions.js' + version);
      for (var q = 1; q <= +quiz.getAttribute('data-pictures'); q++) extras.push(media + 'q' + q + '.webp' + version);
    }

    // Pieces of another version of the video must not be mixed with these.
    function key(n, of) { return of.src + '?piece=' + n + '&of=' + size(of); }
    function pieces() {
      return cache.keys().then(function (keys) {
        var of = key('', file).split('&')[1];
        return keys.filter(function (k) { return k.url.indexOf(file.src + '?piece=') === 0 && k.url.split('&')[1] === of; }).length;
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

    function piece(n, of, tries) {
      var total = size(of), from = n * PIECE, to = Math.min(total, from + PIECE) - 1;
      return cache.match(key(n, of)).then(function (have) {
        if (have) return;
        return fetch(of.src, { headers: { Range: 'bytes=' + from + '-' + to }, cache: 'no-store' }).then(function (r) {
          if (r.status !== 206 && r.status !== 200) throw new Error('status ' + r.status);
          var range = /\/(\d+)$/.exec(r.headers.get('Content-Range'));
          if (range && +range[1] !== total) throw new Error('changed');
          return r.blob();
        }).then(function (b) {
          // A server without partial downloads sends the whole file each time: take our part.
          if (b.size === total) b = b.slice(from, to + 1);
          if (b.size !== to - from + 1) throw new Error('cut off');
          return cache.put(key(n, of), new Response(b));
        });
      }).catch(function (e) {
        if (tries > 0 && e.name !== 'QuotaExceededError' && e.message !== 'changed') {
          return wait(2000).then(function () { return piece(n, of, tries - 1); });
        }
        throw e;
      });
    }

    // Fetches the video, then does the rest.
    function keep(rest, done) {
      // The student can switch to the other video in the meantime.
      var of = file, total = size(of), count = Math.ceil(total / PIECE);
      working = true;
      save.disabled = true;
      save.textContent = 'Saving';
      remove.hidden = true;
      if (navigator.storage && navigator.storage.persist) navigator.storage.persist();
      function next(n) {
        state.textContent = mb(Math.min(total, n * PIECE)) + ' of ' + mb(total) + ' MB';
        return n < count ? piece(n, of, 3).then(function () { return next(n + 1); }) : null;
      }
      next(0).then(function () {
        var all = [];
        for (var n = 0; n < count; n++) all.push(cache.match(key(n, of)).then(function (r) { return r.blob(); }));
        return Promise.all(all);
      }).then(function (parts) {
        var whole = new Blob(parts, { type: 'video/mp4' });
        if (whole.size !== total) throw new Error('incomplete');
        return cache.put(of.src, new Response(whole, { headers: { 'Content-Type': 'video/mp4', 'Content-Length': total } }));
      }).then(rest).then(function () { return drop(true); }).then(function () {
        working = false;
        refresh();
        done(true);
      }).catch(function (e) {
        working = false;
        refresh();
        wait(50).then(function () {
          state.textContent = e.name === 'QuotaExceededError'
            ? 'There is not enough free space on this phone. Remove a saved lesson or delete some files, then continue.'
            : e.message === 'changed' ? 'This lesson has changed. Open this page again, then continue.'
            : 'The connection stopped. What was already saved is kept.';
          done(false);
        });
      });
    }
    // This tab can be older than the page, and then knows other small files.
    function versions(html) { return String(html.match(/data-version="\w+|captions\.vtt\?\w+/g)); }
    save.onclick = function () {
      keep(function () {
        return fetch(page, { cache: 'no-cache' }).then(function (r) {
          if (r.status !== 200) throw new Error('status ' + r.status);
          return r.clone().text().then(function (html) {
            if (versions(html) !== versions(doc.body.innerHTML)) throw new Error('changed');
            return cache.addAll(extras.map(function (f) { return f.replace('.webp', webp); }));
          }).then(function () {
            return cache.put(page, r); // last: a saved page means that everything is there
          });
        });
      }, function () {});
    };
    // For update.js, when the student wants the new version of a saved video.
    window.onebarUpdate = function (src, bytes, done) {
      for (var i = 0; i < sources.length; i++) if (sources[i].src === src) file = sources[i];
      file.setAttribute('data-bytes', bytes);
      keep(function () {}, done);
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

  // Calls slow() once if the phone dropped over a fifth of the pictures in two checks in a row. A clock that
  // falls behind is no sign of it: slow internet does that too, and `buffered` is only a guess here.
  // Without internet there is no other file to offer, except in a copy of the site on an SD card.
  function watch(wanted, slow) {
    if (!video.getVideoPlaybackQuality) return;
    var last, bad = 0, timer = setInterval(function () {
      if (!wanted()) { clearInterval(timer); return; }
      var q = video.getVideoPlaybackQuality(), now = null;
      if (!video.paused && !video.seeking && !doc.hidden && (navigator.onLine !== false || location.protocol === 'file:')) now = { all: q.totalVideoFrames, lost: q.droppedVideoFrames };
      if (last && now) {
        var all = now.all - last.all, lost = now.lost - last.lost;
        bad = all >= 10 && lost > all * 0.2 ? bad + 1 : 0;
        if (bad === 2) { clearInterval(timer); slow(); }
      }
      if (!now) bad = 0;
      last = now;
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

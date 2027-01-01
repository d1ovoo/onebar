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

  var video = id('video'), quiz = id('quiz'), open = quiz && quiz.getElementsByTagName('button')[0];
  if (video) lesson();
  if (id('saved')) savedList();
  practice();
  if (offline) units();
  if (offline && navigator.onLine && (video || id('review'))) {
    // Only phones that keep something fetch the script that keeps it up to date.
    Promise.all([caches.has('quiz'), kept()]).then(function (found) {
      if (found[0] || found[1].some(function (k) { return /\.html$/.test(k.url); })) script('update.js');
    }).catch(function () {});
  }

  function kept() { return caches.open('saved').then(function (c) { return c.keys(); }); }
  function script(name, failed, loaded) {
    var s = doc.createElement('script');
    s.src = root + name;
    s.onload = loaded;
    s.onerror = failed;
    doc.body.appendChild(s);
  }

  // The quiz script costs nothing until somebody opens a quiz or comes back to one.
  function practice() {
    var started, test = new Image(), kb = quiz && quiz.getAttribute('data-jpeg');
    test.onerror = function () { open.textContent = open.textContent.replace(/\d+ KB/, kb + ' KB'); };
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
    // Pieces of another version of the video must not be mixed with these.
    function key(n) { return src + '?piece=' + n + '&of=' + total; }
    function bytes() {
      return cache.keys().then(function (keys) {
        var n = keys.filter(function (k) { return k.url.indexOf(src + '?piece=') === 0 && k.url.split('&of=')[1] === '' + total; }).length;
        return Math.min(total, n * PIECE);
      });
    }
    // Deletes the pieces of this file, or everything that belongs to this lesson.
    function drop(onlyPieces) {
      var folder = src.replace(/[^\/]*$/, '');
      return cache.keys().then(function (keys) {
        return Promise.all(keys.map(function (k) {
          if (onlyPieces ? k.url.indexOf(src + '?piece=') === 0 : k.url === page || k.url.indexOf(folder) === 0) return cache.delete(k);
        }));
      });
    }
    return { cache: cache, page: page, src: src, total: total, key: key, bytes: bytes, drop: drop };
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
      // Only offered, not loaded: the other file costs the student data.
      watch(function () { return file !== standard; }, function () { other.open = true; });
    }

    var save = id('save'), remove = id('remove'), share = id('share'), state = id('state');
    var page = location.href.split(/[?#]/)[0], cache, working = false, part, own; // own: the video that is saved
    function refresh() {}
    if (share && navigator.share) {
      share.hidden = false;
      share.onclick = function () {
        if (!sendsFiles()) return navigator.share({ title: doc.title, url: page }).catch(function () {});
        // Quick Share, Bluetooth and AirDrop need no internet.
        cache.match(own.src).then(function (r) { return r.blob(); }).then(function (b) {
          return navigator.share({ title: doc.title, files: [new File([b], doc.title.replace(/[^A-Za-z0-9]+/g, '-') + '.mp4', { type: 'video/mp4' })] });
        }).catch(function (e) {
          if (e.name !== 'AbortError') state.textContent = 'This phone cannot send it. Download the video file below and send that.';
        });
      };
    }
    if (window.study) window.study(video, plays, function (chosen) { file = chosen; refresh(); });
    if (!offline) return;

    // Chrome refuses more than 50 MB.
    function sendsFiles() {
      return own && navigator.canShare && size(own) < 50e6 &&
        navigator.canShare({ files: [new File(['x'], 'x.mp4', { type: 'video/mp4' })] });
    }
    function mine() { return copy(cache, page, file.src, size(file)); }
    refresh = function () {
      if (working || !cache) return;
      // The videos show the same. Slides and voice are other files, and each can be saved.
      var same = [].slice.call(sources);
      if (same.indexOf(file) < 0) same = [file];
      Promise.all([cache.match(page), mine().bytes()].concat(same.map(function (s) { return cache.match(s.src); }))).then(function (found) {
        var done = found[1], saved;
        own = found[0] && same.filter(function (s, i) { return found[i + 2]; })[0];
        saved = !!own;
        part = found[0] && !saved; // another way to study is saved, and stays
        save.hidden = saved;
        save.disabled = false;
        remove.hidden = !saved && !done;
        remove.textContent = saved ? 'Remove from this phone' : 'Delete the saved part';
        save.textContent = done ? 'Continue saving' : 'Save to this phone (' + mb(size(file)) + ' MB)';
        if (share) share.textContent = sendsFiles() ? 'Send the lesson to another phone' : 'Share';
        if (saved) state.textContent = 'Saved. It works without internet.';
        else if (done) state.textContent = mb(done) + ' of ' + mb(size(file)) + ' MB are on this phone.';
      });
    };
    // Fetches the video of this lesson, and with `all` everything else that it needs.
    function keep(all, done) {
      // The student can switch to the other video in the meantime.
      var of = mine();
      working = true;
      save.disabled = true;
      save.textContent = 'Saving';
      remove.hidden = true;
      saver().then(function (s) {
        return s[all ? 'save' : 'video'](of, function (have) { state.textContent = mb(have) + ' of ' + mb(of.total) + ' MB'; }, doc);
      }).then(function () {
        working = false;
        refresh();
        done(true);
      }).catch(function (e) {
        working = false;
        refresh();
        wait(50).then(function () { state.textContent = problem(e); done(false); });
      });
    }
    save.onclick = function () { keep(true, function () {}); };
    // For update.js, when the student wants the new version of a saved video.
    window.onebarUpdate = function (src, bytes, done) {
      for (var i = 0; i < sources.length; i++) if (sources[i].src === src) file = sources[i];
      file.setAttribute('data-bytes', bytes);
      keep(false, done);
    };
    remove.onclick = function () {
      mine().drop(part).then(function () { state.textContent = 'Removed from this phone.'; refresh(); });
    };
    caches.open('saved').then(function (c) { cache = c; refresh(); }).catch(function () {});
  }

  // Saving needs more script. It is loaded when somebody saves, or has saved before.
  function saver() {
    return saving = saving || new Promise(function (done, fail) {
      script('save.js', function (e) { saving = null; fail(e); }, function () {
        done(window.onebarSave({ PIECE: PIECE, copy: copy, choose: choose, size: size, mb: mb, problem: problem, wait: wait }));
      });
    });
  }

  function units() {
    [].forEach.call(doc.querySelectorAll('.unit'), function (box) {
      var button = box.firstChild;
      function ready() { return saver().then(function (s) { return s.unit(box); }); }
      box.hidden = false;
      var ways = box.querySelector('select');
      if (ways) ways.onchange = ready;
      button.onclick = function () {
        button.disabled = true;
        ready().then(function () { button.onclick(); }, function (e) { button.disabled = false; box.lastChild.textContent = problem(e); });
      };
      kept().then(function (keys) { if (keys.length) return ready(); }).catch(function () {});
    });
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

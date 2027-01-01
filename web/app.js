// Old phones run this too, so it uses only old JavaScript. Without it, everything except saving
// inside the browser still works.
(function () {
  'use strict';
  var doc = document, root = doc.documentElement.getAttribute('data-root');
  var PIECE = 262144;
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
  if (offline) units();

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
      : 'The connection stopped. What was already saved is kept.';
  }

  // Saves one lesson. The file is fetched in pieces, and finished pieces are kept. A broken connection
  // costs at most one piece, not everything that was already paid for.
  function keep(cache, page, src, total, track) {
    function bytes() {
      return cache.keys().then(function (keys) {
        var n = keys.filter(function (k) { return k.url.indexOf(src + '?piece=') === 0; }).length;
        return Math.min(total, n * PIECE);
      });
    }
    function piece(n, tries) {
      var from = n * PIECE, to = Math.min(total, from + PIECE) - 1, key = src + '?piece=' + n;
      return cache.match(key).then(function (have) {
        if (have) return;
        return fetch(src, { headers: { Range: 'bytes=' + from + '-' + to }, cache: 'no-store' }).then(function (r) {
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
    // `progress` is called with the bytes that are here, and stops everything by throwing.
    function save(progress) {
      var count = Math.ceil(total / PIECE);
      if (navigator.storage && navigator.storage.persist) navigator.storage.persist();
      function next(n) {
        progress(Math.min(total, n * PIECE));
        return n < count ? piece(n, 3).then(function () { return next(n + 1); }) : null;
      }
      return Promise.resolve(0).then(next).then(function () {
        var all = [];
        for (var n = 0; n < count; n++) all.push(cache.match(src + '?piece=' + n).then(function (r) { return r.blob(); }));
        return Promise.all(all);
      }).then(function (parts) {
        var whole = new Blob(parts, { type: 'video/mp4' });
        if (whole.size !== total) throw new Error('incomplete');
        return cache.put(src, new Response(whole, { headers: { 'Content-Type': 'video/mp4', 'Content-Length': total } }));
      }).then(function () {
        return cache.addAll([root + 'style.css', root + 'app.js'].concat(track || []));
      }).then(function () {
        return cache.add(page); // last: a saved page means that everything is there
      }).then(function () { return drop(true); });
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
    return { bytes: bytes, save: save, drop: drop };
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
    function copy() {
      var track = video.getElementsByTagName('track')[0];
      return keep(cache, page, file.src, size(file), track && track.src);
    }
    refresh = function () {
      if (working || !cache) return;
      Promise.all([cache.match(page), copy().bytes()]).then(function (found) {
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
      copy().save(function (done) {
        state.textContent = mb(done) + ' of ' + mb(size(file)) + ' MB';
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
      copy().drop(false).then(function () { state.textContent = 'Removed from this phone.'; refresh(); });
    };
    caches.open('saved').then(function (c) { cache = c; refresh(); }).catch(function () {});
  }

  // One button for every list of lessons, made here to keep the pages small.
  function units() {
    var lists = doc.querySelectorAll('ul.rows');
    caches.open('saved').then(function (cache) {
      for (var i = 0; i < lists.length; i++) {
        var links = lists[i].querySelectorAll('a[href*="/l/"]');
        if (links.length > 1) unit(cache, lists[i], links);
      }
    }).catch(function () {});
  }

  function unit(cache, list, links) {
    var box = doc.createElement('p'), button = doc.createElement('button'), state = doc.createElement('span');
    var working = false, paused = false;
    button.className = 'plain';
    state.setAttribute('role', 'status');
    box.appendChild(button);
    box.appendChild(state);
    list.parentNode.insertBefore(box, list);
    links = [].slice.call(links);

    function missing() {
      return Promise.all(links.map(function (a) { return cache.match(a.href); })).then(function (found) {
        return links.filter(function (a, i) { return !found[i]; });
      });
    }
    function refresh() {
      return missing().then(function (todo) {
        var left = todo.reduce(function (sum, a) { return sum + parseFloat(a.querySelector('.size').textContent); }, 0);
        button.hidden = !todo.length;
        button.disabled = false;
        button.textContent = (todo.length < links.length ? 'Save the other ' + todo.length : 'Save all ' + links.length) +
          ' lessons (' + mb(left * 1e6) + ' MB)';
        state.textContent = todo.length ? '' : 'All ' + links.length + ' lessons are saved on this phone.';
      });
    }
    function one(a, n) {
      return fetch(a.href).then(function (r) {
        if (!r.ok) throw new Error('status ' + r.status);
        return r.text();
      }).then(function (html) {
        var lesson = new DOMParser().parseFromString(html, 'text/html');
        var file = choose(lesson.getElementsByTagName('source')), track = lesson.querySelector('track');
        function full(source) { return new URL(source.getAttribute('src'), a.href).href; }
        return keep(cache, a.href, full(file), size(file), track && full(track)).save(function (done) {
          if (paused) throw new Error('paused');
          state.textContent = 'Lesson ' + n + ' of ' + links.length + ': ' + mb(done) + ' of ' + mb(size(file)) + ' MB';
        });
      });
    }
    button.onclick = function () {
      if (working) { paused = button.disabled = true; return; }
      working = true;
      paused = false;
      button.textContent = 'Pause';
      missing().then(function (todo) {
        return todo.reduce(function (before, a) {
          return before.then(function () { return one(a, links.indexOf(a) + 1); });
        }, Promise.resolve());
      }).then(function () { return ''; }, function (e) {
        return paused ? 'Paused. What was already saved is kept.' : problem(e);
      }).then(function (text) {
        working = false;
        return refresh().then(function () { if (text) state.textContent = text; });
      });
    };
    refresh();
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

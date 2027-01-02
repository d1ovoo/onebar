// Saves lessons on this phone. Loaded by app.js when somebody saves, or has saved before.
window.onebarSave = function (app) {
  'use strict';
  var PIECE = app.PIECE, root = document.documentElement.getAttribute('data-root');
  // Browsers without WebP get the copies of the quiz pictures that they can show.
  var jpeg, tested = new Promise(function (go) {
    var test = new Image();
    test.onload = go;
    test.onerror = function () { jpeg = true; go(); };
    test.src = 'data:image/webp;base64,UklGRhoAAABXRUJQVlA4TA4AAAAvAAAAAAcQEf0PRET/Aw==';
  });

  // The file is fetched in pieces, and finished pieces are kept. A broken connection costs at most one
  // piece, not everything that was already paid for. `progress` is called with the bytes that are here,
  // and stops everything by throwing. The pieces stay until `rest` is done too.
  function video(copy, progress, rest) {
    var cache = copy.cache, src = copy.src, total = copy.total, count = Math.ceil(total / PIECE);
    // What the student has just watched is not paid for twice. But the browser, or an earlier save, may
    // have another version of the file: then everything comes from the website.
    var reuse = true, tag;
    function piece(n, tries) {
      var from = n * PIECE, to = Math.min(total, from + PIECE) - 1;
      return cache.match(copy.key(n)).then(function (have) {
        if (have) return;
        return fetch(src, { headers: { Range: 'bytes=' + from + '-' + to }, cache: reuse && tries > 2 ? 'default' : 'no-store' }).then(function (r) {
          if (r.status !== 206 && r.status !== 200) throw new Error('status ' + r.status);
          var range = /\/(\d+)$/.exec(r.headers.get('Content-Range'));
          if (range && +range[1] !== total) throw new Error('changed');
          var now = r.headers.get('ETag') || r.headers.get('Last-Modified');
          if (reuse && tag && now !== tag) throw new Error('mixed');
          tag = now;
          return r.blob();
        }).then(function (b) {
          // A server without partial downloads sends the whole file each time: take our part.
          if (b.size === total) b = b.slice(from, to + 1);
          if (b.size !== to - from + 1) throw new Error('cut off');
          return cache.put(copy.key(n), new Response(b));
        });
      }).catch(function (e) {
        if (tries > 0 && e.name !== 'QuotaExceededError' && e.message !== 'changed' && e.message !== 'mixed') {
          return app.wait(2000).then(function () { return piece(n, tries - 1); });
        }
        throw e;
      });
    }

    if (navigator.storage && navigator.storage.persist) navigator.storage.persist();
    function next(n) {
      progress(Math.min(total, n * PIECE));
      return n < count ? piece(n, 3).then(function () { return next(n + 1); }) : null;
    }
    return Promise.resolve(0).then(next).catch(function (e) {
      if (!reuse || e.message !== 'changed' && e.message !== 'mixed') throw e;
      reuse = false;
      var old = [];
      if (e.message === 'mixed') for (var n = 0; n < count; n++) old.push(cache.delete(copy.key(n)));
      return Promise.all(old).then(function () { return next(0); });
    }).then(function () {
      var all = [];
      for (var n = 0; n < count; n++) all.push(cache.match(copy.key(n)).then(function (r) { return r.blob(); }));
      return Promise.all(all);
    }).then(function (parts) {
      var whole = new Blob(parts, { type: 'video/mp4' });
      if (whole.size !== total) throw new Error('incomplete');
      return cache.put(src, new Response(whole, { headers: { 'Content-Type': 'video/mp4', 'Content-Length': total } }));
    }).then(rest).then(function () { return copy.drop(true); });
  }

  // `seen` is the lesson's page. It can be older than the website, and then knows other small files.
  function versions(html) { return String(html.match(/data-version="\w+|(captions\.vtt|text\.html)\?\w+/g)); }
  function save(copy, progress, seen) {
    var cache = copy.cache, page = copy.page, quiz = seen.getElementById('quiz');
    function extras() {
      var track = seen.getElementsByTagName('track')[0], read = seen.getElementById('read');
      var all = [root + 'style.css', root + 'app.js', root + 'study.js'];
      function add(path) { all.push(new URL(path, page).href); }
      if (track) add(track.getAttribute('src'));
      if (read) add(read.getAttribute('href'));
      if (quiz) {
        var media = quiz.getAttribute('data-media'), version = '?' + quiz.getAttribute('data-version');
        var end = jpeg && quiz.getAttribute('data-jpeg') ? '.jpg' : '.webp';
        all.push(root + 'quiz.js');
        add(media + 'questions.js' + version);
        for (var q = 1; q <= +quiz.getAttribute('data-pictures'); q++) add(media + 'q' + q + end + version);
      }
      return all;
    }
    return video(copy, progress, function () {
      return tested.then(function () { return fetch(page, { cache: 'no-cache' }); }).then(function (r) {
        if (r.status !== 200) throw new Error('status ' + r.status);
        return r.clone().text().then(function (html) {
          if (versions(html) !== versions(seen.body.innerHTML)) throw new Error('changed');
          return cache.addAll(extras());
        }).then(function () {
          return cache.put(page, r); // last: a saved page means that everything is there
        });
      });
    });
  }

  // All lessons of a list, one after the other. Those that left the website are not in the way of the others.
  function unit(cache, box) {
    var button = box.firstChild, state = box.lastChild, ways = box.querySelector('select');
    var opus = document.createElement('video').canPlayType('audio/mp4; codecs="opus"') ? 0 : 1;
    var links = [].slice.call(box.nextSibling.getElementsByTagName('a'));
    var working = false, paused = false, gone = 0;
    function missing() {
      return Promise.all(links.map(function (a) {
        return cache.match(a.href).then(function (r) {
          // Everything that can be saved has the voice, but not everything has the video.
          return r && (ways && ways.value || r.text().then(function (html) {
            var videos = [].slice.call(new DOMParser().parseFromString(html, 'text/html').querySelectorAll('#video source'));
            return Promise.all(videos.map(function (v) { return cache.match(new URL(v.getAttribute('src'), a.href).href); }));
          }).then(function (have) { return have.some(Boolean); }));
        });
      })).then(function (found) {
        return links.filter(function (a, i) { return !found[i]; });
      });
    }
    // In millions of bytes.
    function size(a) {
      return ways && ways.value ? a.getAttribute('data-voice').split(' ')[opus] / 1e6 : parseFloat(a.querySelector('.size').textContent);
    }
    function refresh() {
      return missing().then(function (todo) {
        button.hidden = !todo.length;
        button.disabled = false;
        if (ways) { ways.hidden = !todo.length && !ways.value; ways.disabled = false; }
        var left = todo.reduce(function (sum, a) { return sum + size(a); }, 0);
        button.textContent = (todo.length < links.length ? 'Save the other ' : 'Save all ') + todo.length +
          (todo.length === 1 ? ' lesson (' : ' lessons (') + app.mb(left * 1e6) + ' MB)';
        state.textContent = (gone ? gone + (gone === 1 ? ' lesson is' : ' lessons are') + ' no longer on the website. ' : '') +
          (todo.length || !links.length ? '' : links.length === 1 ? 'The other lesson is saved on this phone.' : 'All ' + (gone ? 'others' : links.length + ' lessons') + ' are saved on this phone.');
      });
    }
    function one(a, n) {
      return fetch(a.href, { cache: 'no-cache' }).then(function (r) {
        if (r.status === 404 || r.status === 410) { links.splice(links.indexOf(a), 1); gone++; return; }
        if (r.status !== 200) throw new Error('status ' + r.status);
        return r.text();
      }).then(function (html) {
        if (!html) return;
        var lesson = new DOMParser().parseFromString(html, 'text/html');
        var file = app.choose(lesson.getElementsByTagName('source')), src = file.getAttribute('src'), total = app.size(file);
        var voice = ways && ways.value && lesson.querySelector('[data-way=voice]');
        if (voice) {
          src = voice.getAttribute('href');
          if (!opus) src = src.replace(/[^\/]*$/, voice.getAttribute('data-file'));
          total = +voice.getAttribute(opus ? 'data-many' : 'data-few');
        }
        return save(app.copy(cache, a.href, new URL(src, a.href).href, total), function (done) {
          if (paused) throw new Error('paused');
          state.textContent = 'Lesson ' + n + ' of ' + links.length + ': ' + app.mb(done) + ' of ' + app.mb(total) + ' MB';
        }, lesson);
      });
    }
    button.onclick = function () {
      if (working) { paused = button.disabled = true; return; }
      working = true;
      paused = false;
      button.disabled = false;
      button.textContent = 'Pause';
      if (ways) ways.disabled = true;
      missing().then(function (todo) {
        return todo.reduce(function (before, a) {
          return before.then(function () { return one(a, links.indexOf(a) + 1); });
        }, Promise.resolve());
      }).then(function () { return ''; }, function (e) {
        return paused ? 'Paused. What was already saved is kept.' : app.problem(e);
      }).then(function (text) {
        working = false;
        return refresh().then(function () { if (text) state.textContent = text; });
      });
    };
    if (ways) ways.onchange = refresh;
    return refresh();
  }

  return {
    save: save,
    video: video,
    unit: function (box) { return caches.open('saved').then(function (cache) { return unit(cache, box); }); }
  };
};

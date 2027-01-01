// Keeps saved lessons as new as the website, and deletes what nothing needs any more. Loaded only on
// phones that have something saved or have opened a quiz.
(function () {
  'use strict';
  var doc = document, player = new URL('quiz.js', doc.currentScript.src).href, study = player.replace(/quiz\.js$/, 'study.js'), here = location.href.split(/[?#]/)[0], DAY = 864e5, CHECKED = 'onebar-checked', saved, jpeg;

  function parse(html) { return new DOMParser().parseFromString(html, 'text/html'); }
  function all(list, job) { return Promise.all(Array.prototype.map.call(list, job)); }
  // All videos and sound files of a lesson page.
  function sources(page) {
    var list = [];
    all(page.querySelectorAll('#video source'), function (s) { list.push({ src: s.getAttribute('src'), bytes: +s.getAttribute('data-bytes') }); });
    all(page.querySelectorAll('.ways [data-way]'), function (way) {
      var standard = way.getAttribute('href'), small = standard.replace(/[^\/]*$/, way.getAttribute('data-file'));
      if (way.getAttribute('data-way') === 'watch') return;
      list.push({ src: standard, bytes: +way.getAttribute('data-many') });
      if (small !== standard) list.push({ src: small, bytes: +way.getAttribute('data-few') });
    });
    return list;
  }
  // Everything small that a lesson page needs. A changed file has a new address there.
  // What may stay on the phone includes the pictures in the other format, from before it learned WebP.
  function files(page, url, stay) {
    var list = [], track = page.querySelector('track'), read = page.getElementById('read'), quiz = page.getElementById('quiz');
    function add(path) { list.push(new URL(path, url).href); }
    if (track) add(track.getAttribute('src'));
    if (read) add(read.getAttribute('href'));
    if (quiz) {
      var media = quiz.getAttribute('data-media'), version = '?' + quiz.getAttribute('data-version');
      add(media + 'questions.js' + version);
      var copy = jpeg && quiz.getAttribute('data-jpeg');
      for (var q = 1; q <= +quiz.getAttribute('data-pictures'); q++) {
        if (stay || !copy) add(media + 'q' + q + '.webp' + version);
        if (stay || copy) add(media + 'q' + q + '.jpg' + version);
      }
    }
    return list;
  }
  function open() { return files(doc, here, true); } // this tab may still show an older page
  function length(response) { return +response.headers.get('Content-Length'); }

  // Gives the page as it is on the website now, or nothing if that is not known.
  function update(url) {
    return saved.match(url).then(function (old) {
      // A page that is not saved has just come from the website.
      if (!old) { if (url === here) pause(url, !doc.getElementById('quiz')); return; }
      var ask = {}, tag = old.headers.get('ETag'), date = old.headers.get('Last-Modified');
      if (tag) ask['If-None-Match'] = tag; else if (date) ask['If-Modified-Since'] = date;
      return fetch(url, { headers: ask, cache: 'no-store' }).then(function (r) {
        if (r.status === 404 || r.status === 410) return old.text().then(function (html) { return withdraw(url, html); });
        if (r.status === 304) return old.text().then(parse);
        if (r.status !== 200 || r.redirected) return;
        return r.clone().text().then(function (html) { return swap(url, r, parse(html)); });
      }).then(function (page) {
        if (page) pause(url, !page.getElementById('quiz'));
        return page && tidy(url, page).then(function () { return page; });
      });
    });
  }

  // Reviews of a lesson that lost its quiz cannot be done. They are hidden, not deleted: it may return.
  function pause(url, off) {
    var lesson = /([^\/]+)\.html$/.exec(url)[1];
    // A bad connection would bring back the old page, and the quiz with it.
    if (off) caches.open('quiz').then(function (c) { return c.delete(url); }).catch(function () {});
    for (var i = 0; i < localStorage.length; i++) {
      var name = localStorage.key(i), all = name.indexOf('onebar-cards-') === 0 && JSON.parse(localStorage.getItem(name));
      if (!all || !all[lesson] || !!all[lesson].off === off) continue;
      if (off) all[lesson].off = 1; else delete all[lesson].off;
      localStorage.setItem(name, JSON.stringify(all));
    }
  }

  // The new files lie next to the old ones until the page, which names them, is replaced in one step.
  function swap(url, response, page) {
    return all(sources(page), function (s) { return saved.match(new URL(s.src, url).href); }).then(function (videos) {
      // Not a lesson, or one whose video is not on this phone.
      if (!videos.some(Boolean)) return;
      return all(files(page, url), function (file) {
        return saved.match(file).then(function (have) {
          return have || fetch(file, { cache: 'no-store' }).then(function (r) {
            if (r.status !== 200 || (!/\.html\?/.test(file) && /html/.test(r.headers.get('Content-Type')))) throw new Error('missing');
            return saved.put(file, r);
          });
        });
      }).then(function () {
        // A lesson saved before has neither the script for a new quiz nor the one for new ways to study.
        return all([page.getElementById('quiz') && player, page.querySelector('.ways') && study], function (script) {
          return script && fetch(script, { cache: 'no-store' }).then(function (r) {
            if (r.status !== 200) throw new Error('missing');
            return saved.put(script, r);
          });
        });
      }).then(function () { return saved.match(url); }).then(function (still) {
        // The student may have removed the lesson in the meantime.
        return still ? saved.put(url, response).then(function () { return page; }) : tidy(url, page, true);
      });
    });
  }

  // The note is written into the saved page, so it is there without internet and goes when the lesson returns.
  function withdraw(url, html) {
    var page = parse(html);
    if (url === here) mark(doc);
    if (page.getElementById('withdrawn')) return;
    mark(page);
    return saved.match(url).then(function (still) {
      if (still) return saved.put(url, new Response('<!DOCTYPE html>\n' + page.documentElement.outerHTML, { headers: { 'Content-Type': 'text/html; charset=utf-8' } }));
    }).then(function () {});
  }
  function mark(page) {
    if (page.getElementById('withdrawn')) return;
    var note = page.createElement('p'), video = page.getElementById('video'), link = page.querySelector('a[download]'), share = page.getElementById('share');
    note.id = 'withdrawn';
    note.className = 'note';
    note.textContent = 'This lesson is no longer on the website. Your copy still works, but please do not pass it on.';
    video.parentNode.insertBefore(note, video);
    while (link && link.nodeName !== 'DETAILS') link = link.parentNode;
    if (link) link.parentNode.removeChild(link);
    if (share) share.parentNode.removeChild(share);
  }

  // Deletes the small files of a saved lesson that its page does not name, or all of them.
  function tidy(url, page, removed) {
    var keep = removed ? [] : files(page, url, true).concat(open());
    var folder = new URL('.', new URL(sources(page)[0].src, url)).href;
    return saved.keys().then(function (keys) {
      return all(keys, function (k) {
        if (k.url.indexOf(folder) === 0 && !/\.mp4(\?|$)/.test(k.url) && keep.indexOf(k.url) < 0) return saved.delete(k);
      });
    });
  }

  function recent(response) { return Math.abs(Date.now() - Date.parse(response.headers.get('Date'))) < 7 * DAY; }
  // Quizzes that were opened but not saved stay while a learner has reviews in them, or for a week.
  function tidyQuizzes() {
    var practised = {};
    for (var i = 0; i < localStorage.length; i++) {
      var name = localStorage.key(i);
      if (name.indexOf('onebar-cards-') === 0) for (var lesson in JSON.parse(localStorage.getItem(name))) practised[lesson] = 1;
    }
    return caches.open('quiz').then(function (quiz) {
      return quiz.keys().then(function (keys) {
        var keep = open();
        return all(keys, function (k) {
          var page = /([^\/]+)\.html$/.exec(k.url);
          return page && Promise.all([quiz.match(k), saved.match(k.url)]).then(function (found) {
            if (!found[0]) return;
            if (found[1] || !(practised[page[1]] || recent(found[0]))) return quiz.delete(k);
            return found[0].text().then(function (html) { keep = keep.concat(files(parse(html), k.url, true)); });
          });
        }).then(function () {
          return all(keys, function (k) {
            return !/\.html$/.test(k.url) && keep.indexOf(k.url) < 0 && Promise.all([quiz.match(k), saved.match(k.url)]).then(function (found) {
              if (found[0] && (found[1] || !recent(found[0]))) return quiz.delete(k);
            });
          });
        });
      });
    });
  }

  // Never fetches a video by itself: that is the student's data.
  function offer(page) {
    all(sources(page), function (s) {
      var src = new URL(s.src, here).href, bytes = s.bytes;
      return saved.match(src).then(function (have) {
        if (!have || length(have) === bytes) return;
        // The page and the video can reach the website at different times.
        return fetch(src, { method: 'HEAD', cache: 'no-store' }).then(function (r) {
          if (r.status === 200 && length(r) === bytes) ask(src, bytes);
        });
      });
    }).catch(function () {});
  }
  function ask(src, bytes) {
    var box = doc.createElement('p'), button = doc.createElement('button'), state = doc.getElementById('state');
    box.className = 'note';
    box.appendChild(doc.createTextNode('A better version of this lesson is available (' + (bytes / 1e6).toFixed(bytes < 9.95e6 ? 1 : 0) + ' MB). Update? '));
    button.textContent = 'Yes, update';
    box.appendChild(button);
    state.parentNode.insertBefore(box, state);
    button.onclick = function () {
      button.disabled = true;
      if (window.study) window.study.choose(src);
      window.onebarUpdate(src, bytes, function (done) {
        button.disabled = false;
        if (!done) return;
        box.parentNode.removeChild(box);
        // The player must not continue the old file with parts of the new one.
        var video = doc.getElementById('video'), at = video.currentTime, playing = !video.paused;
        if (at) video.onloadedmetadata = function () { video.onloadedmetadata = null; video.currentTime = at; };
        video.load();
        if (playing) video.play();
      });
    };
  }

  // One after the other, so that they do not get in the way of what the student does.
  function updateAll() {
    var last = +localStorage.getItem(CHECKED), failed = false;
    if (Math.abs(Date.now() - last) < DAY) return;
    return saved.keys().then(function (keys) {
      return keys.filter(function (k) { return /\.html$/.test(k.url); }).reduce(function (before, k) {
        return before.then(function () { return update(k.url); }).catch(function () { failed = true; });
      }, Promise.resolve());
    }).then(function () { if (!failed) localStorage.setItem(CHECKED, Date.now()); });
  }

  new Promise(function (go) {
    var test = new Image();
    test.onload = go;
    test.onerror = function () { jpeg = true; go(); };
    test.src = 'data:image/webp;base64,UklGRhoAAABXRUJQVlA4TA4AAAAvAAAAAAcQEf0PRET/Aw==';
  }).then(function () { return caches.open('saved'); }).then(function (cache) {
    saved = cache;
    if (!doc.getElementById('video')) return updateAll();
    return update(here).then(function (page) { if (page) offer(page); });
  }).catch(function () {}).then(tidyQuizzes).catch(function () {});
})();

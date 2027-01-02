// Makes saved lessons work without internet.
var CORE = 'core-VERSION', SAVED = 'saved';

self.addEventListener('install', function (e) {
  e.waitUntil(caches.open(CORE).then(function (c) {
    // A first visitor has just fetched most of these. An update must not take the browser's old copies.
    var cache = self.registration.active ? 'no-cache' : 'default';
    return c.addAll(['index.html', 'saved.html', 'style.css', 'app.js'].map(function (f) { return new Request(f, { cache: cache }); }));
  }).then(function () { return self.skipWaiting(); }));
});

self.addEventListener('activate', function (e) {
  e.waitUntil(caches.keys().then(function (names) {
    return Promise.all(names.map(function (n) {
      if (n.indexOf('core-') === 0 && n !== CORE) return caches.delete(n);
    }));
  }).then(function () { return self.clients.claim(); }));
});

self.addEventListener('fetch', function (e) {
  var url = new URL(e.request.url);
  if (e.request.method !== 'GET' || url.origin !== location.origin) return;
  // The page asks what is on the website now.
  if (e.request.cache === 'no-store' && e.request.mode !== 'navigate') return;
  e.respondWith(/\.mp4$/.test(url.pathname) ? video(e.request, url) : page(e.request, url));
});

function page(request, url) {
  var plain = url.origin + url.pathname.replace(/\/$/, '/index.html');
  if (/\/(quiz|save|questions|update|study)\.js$|\/q\d+\.(webp|jpg)$|\/s\/[^\/]+$/.test(plain)) return kept(request, plain).catch(offline);
  if (/\.vtt$|\/text\.html$/.test(plain)) plain += url.search; // the version
  // The newest version first, then the copy that came with a saved lesson.
  return caches.open(CORE).then(function (c) { return c.match(plain); }).then(function (hit) {
    return hit || caches.open(SAVED).then(function (c) { return c.match(plain); });
  }).then(function (hit) {
    return hit || fetch(request).catch(function (error) {
      return caches.match(plain).then(function (kept) { if (kept) return kept; throw error; });
    }).catch(offline);
  });
  function offline(error) {
    if (request.mode !== 'navigate') throw error;
    return Response.redirect(self.registration.scope + 'saved.html?offline');
  }
}

// What a student has seen of a quiz is kept, so that reviews need no internet. The scripts,
// and the lists of lessons that were opened, are replaced together with the rest of the site. Questions
// and pictures have their version in the address, so they are not fetched twice and a corrected quiz is
// fetched. The old one stays for tabs and kept pages that still ask for it.
function kept(request, plain) {
  var core = /\/(quiz|save|update|study)\.js$|\/s\/[^\/]+$/.test(plain), key = core ? plain : request.url;
  function old() { return caches.match(key); }
  return (core ? caches.open(CORE).then(function (c) { return c.match(plain); }) : old()).then(function (hit) {
    return hit || fetch(core ? new Request(request.url, { cache: 'no-cache', redirect: request.redirect }) : request).then(function (r) {
      var copy = r.clone();
      if (r.status === 200) caches.open(core ? CORE : 'quiz').then(function (c) { return c.put(key, copy); }).catch(function () {});
      return r;
    }).catch(function (error) {
      return old().then(function (copy) { if (copy) return copy; throw error; });
    });
  });
}

// Players ask for parts of a video, so a saved video has to be cut to what they ask for.
function video(request, url) {
  return caches.open(SAVED).then(function (c) { return c.match(url.origin + url.pathname); }).then(function (hit) {
    if (!hit) return fetch(request);
    var range = /bytes=(\d*)-(\d*)/.exec(request.headers.get('range') || '');
    if (!range) return hit;
    return hit.blob().then(function (b) {
      var last = b.size - 1, from = +range[1], to = range[2] ? Math.min(+range[2], last) : last;
      if (!range[1]) { from = Math.max(0, b.size - range[2]); to = last; }
      if (from > last) return new Response('', { status: 416, headers: { 'Content-Range': 'bytes */' + b.size } });
      return new Response(b.slice(from, to + 1), { status: 206, headers: {
        'Content-Type': 'video/mp4', 'Accept-Ranges': 'bytes', 'Content-Length': to - from + 1,
        'Content-Range': 'bytes ' + from + '-' + to + '/' + b.size
      } });
    });
  });
}

// Makes saved lessons work without internet.
var CORE = 'core-VERSION', SAVED = 'saved';

self.addEventListener('install', function (e) {
  e.waitUntil(caches.open(CORE).then(function (c) {
    return c.addAll(['index.html', 'saved.html', 'style.css', 'app.js']);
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
  e.respondWith(/\.mp4$/.test(url.pathname) ? video(e.request, url) : page(e.request, url));
});

function page(request, url) {
  var plain = url.origin + url.pathname.replace(/\/$/, '/index.html');
  // The newest version first, then the copy that came with a saved lesson.
  return caches.open(CORE).then(function (c) { return c.match(plain); }).then(function (hit) {
    return hit || caches.open(SAVED).then(function (c) { return c.match(plain); });
  }).then(function (hit) {
    return hit || fetch(request).catch(function (error) {
      if (request.mode !== 'navigate') throw error;
      return Response.redirect(self.registration.scope + 'saved.html?offline');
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

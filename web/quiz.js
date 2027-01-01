// The quiz and the review list. Loaded only when a student opens a quiz or has started one before,
// so nobody else pays for it. Everything a learner does stays in this browser.
(function () {
  'use strict';
  var doc = document, root = doc.documentElement.getAttribute('data-root');
  var GAPS = [1, 3, 7, 16, 35]; // days until the next review, for each Leitner box
  var WHO = 'onebar-who';

  function today() { var d = new Date(); return Math.floor((d.getTime() / 6e4 - d.getTimezoneOffset()) / 1440); }
  // A date too far away comes from a phone whose clock was wrong.
  function due(card, day) { return card[1] <= day || card[1] > day + 35; }
  // Cards are [box, day of the next review].
  function move(card, right, day) {
    if (!right) return [0, day + 1];
    if (!card) return [1, day + GAPS[1]];
    if (!due(card, day)) return card; // practising early does not count as remembering
    var box = Math.min(card[0] + 1, 4);
    return [box, day + GAPS[box]];
  }

  function plain(text) {
    return text.toLowerCase().replace(/[\u2018\u2019\u2032]/g, "'").replace(/[\u201c\u201d]/g, '"')
      .replace(/[\u2212\u2013]/g, '-').replace(/[\u00d7*]/g, 'x').replace(/\u00f7/g, '/')
      .replace(/\u00b2/g, '^2').replace(/\u00b3/g, '^3').replace(/\u00b0/g, '')
      .replace(/(\d)[, ](?=\d{3}(\D|$))/g, '$1').replace(/\s*([-+=\/x^<>:,()])\s*/g, '$1')
      .replace(/\s+/g, ' ').replace(/^ | $|[.!?]+ ?$/g, '');
  }
  function number(text) { return /^-?(\d+\.?\d*|\.\d+)$/.test(text) ? +text : NaN; }
  // 2: right, 1: probably a spelling mistake, 0: wrong.
  function same(given, accepted) {
    var g = plain(given), best = 0;
    for (var i = 0; i < accepted.length; i++) {
      var a = plain(accepted[i]);
      if (g === a || number(g) === number(a)) return 2;
      if (a.length > 4 && !/\d/.test(a + g) && near(g, a)) best = 1;
    }
    return best;
  }
  // One letter missing, added, different or swapped with its neighbour.
  function near(a, b) {
    var i = 0, j = a.length, k = b.length;
    while (i < j && i < k && a.charAt(i) === b.charAt(i)) i++;
    while (j > i && k > i && a.charAt(j - 1) === b.charAt(k - 1)) { j--; k--; }
    a = a.slice(i, j); b = b.slice(i, k);
    return (a.length < 2 && b.length < 2) || (a.length === 2 && b === a.charAt(1) + a.charAt(0));
  }
  // Names a question by its content, so that progress survives when other questions change.
  // So pictures count by size, description and bytes, not by their place in the list.
  function name(q, pictures) {
    function look(n) { return pictures[n].slice(1, 5); }
    var c = q.c && q.c.map(function (o) { return typeof o === 'string' ? o : [look(o[0]), o[1]]; });
    var s = q.q + JSON.stringify([c || q.s || q.m || q.o, q.r, q.i === undefined ? 0 : look(q.i)]), h = 5381;
    for (var i = 0; i < s.length; i++) h = (h * 33 ^ s.charCodeAt(i)) >>> 0;
    return h.toString(36);
  }

  function read(key) { try { return JSON.parse(localStorage.getItem(key)); } catch (e) { return null; } }
  function write(key, value) {
    try { localStorage.setItem(key, JSON.stringify(value)); return true; } catch (e) { return false; }
  }

  // Learners are only names on this phone. Each has an own list of cards.
  var who = read(WHO) || { now: 0, next: 1, all: [[0, 'Learner 1']] };
  function cardsKey() { return 'onebar-cards-' + who.now; }
  function cards() { return read(cardsKey()) || {}; }

  function el(tag, html, cls) {
    var e = doc.createElement(tag);
    if (html) e.innerHTML = html;
    if (cls) e.className = cls;
    return e;
  }
  function put(parent) { for (var i = 1; i < arguments.length; i++) parent.appendChild(arguments[i]); return parent; }
  function text(tag, words, cls) { var e = el(tag, '', cls); e.textContent = words; return e; }
  function button(words, act, cls) { var b = text('button', words, cls); b.type = 'button'; b.onclick = act; return b; }
  function many(n, word) { return n + ' ' + word + (n === 1 ? '' : 's'); }
  function shuffled(list) {
    var out = list.slice();
    for (var i = out.length - 1; i > 0; i--) { var j = Math.floor(Math.random() * (i + 1)), t = out[i]; out[i] = out[j]; out[j] = t; }
    return out;
  }

  function learners(changed) {
    var box = el('details'), title = el('summary'), name = el('input');
    who.all.forEach(function (w) {
      if (w[0] === who.now) title.textContent = 'Learner: ' + w[1];
      else put(box, button(w[1], function () { latest(); who.now = w[0]; save(); }, 'plain'));
    });
    // Another tab may have added or removed learners.
    function latest() { who = read(WHO) || who; }
    function save() { write(WHO, who); changed(); }
    name.setAttribute('aria-label', 'Name of a new learner');
    name.maxLength = 30;
    put(box, text('p', 'More than one person can learn on this phone. Names and results stay on this phone, and everyone who uses it can see them.'),
      name, button('Add learner', function () {
        var n = name.value.replace(/^\s+|\s+$/g, '');
        if (!n) return;
        latest();
        // The first name belongs to whoever has practised so far.
        if (who.all.length === 1 && who.all[0][1] === 'Learner 1' && !read(cardsKey())) who.all[0][1] = n;
        else { who.all.push([who.next, n]); who.now = who.next++; }
        save();
      }));
    if (who.all.length > 1) put(box, button('Remove this learner', function () {
      if (!confirm('Delete this learner and all results?')) return;
      var gone = who.now;
      try { localStorage.removeItem(cardsKey()); } catch (e) {}
      latest();
      who.all = who.all.filter(function (w) { return w[0] !== gone; });
      if (!who.all.length) who.all = [[who.next++, 'Learner 1']];
      who.now = who.all[0][0];
      save();
    }, 'plain'));
    box.insertBefore(title, box.firstChild);
    return box;
  }

  var style = el('style');
  style.appendChild(doc.createTextNode(
    '.f{display:inline-block;vertical-align:middle;text-align:center;line-height:1.2;margin:0 2px}.f span{display:block;padding:0 3px}' +
    '.f i{position:absolute;left:-999em}.f span:first-child{border-bottom:1px solid}.v span:first-child{border:0}.r{border-top:1px solid}' +
    '#quiz{border-top:5px solid #14286e;margin-top:24px}#quiz img{display:block;max-width:100%;height:auto}' +
    '.o{display:block;border:1px solid #9db0d8;border-radius:6px;margin:8px 0;padding:12px;cursor:pointer}' +
    '.yes{border:3px solid #1b6b3a}.no{border:3px solid #b3261e}.now{background:#eef2fb}' +
    '#quiz input[type=text],#review input{font-size:17px;padding:11px;width:100%;max-width:20em;margin:4px 8px 6px 0;border:2px solid #14286e;border-radius:6px}'));
  doc.getElementsByTagName('head')[0].appendChild(style);

  var panel = doc.getElementById('quiz'), review = doc.getElementById('review');
  var media = panel && panel.getAttribute('data-media'), version = panel && '?' + panel.getAttribute('data-version');

  function home() {
    var all = cards(), day = today(), lessons = [], total = 0, next = Infinity, n = 0;
    Object.keys(all).forEach(function (key) {
      if (all[key].off) return; // update.js: the lesson has no quiz now
      var c = all[key].c, count = 0;
      for (var q in c) { n++; if (due(c[q], day)) count++; else next = Math.min(next, c[q][1]); }
      if (count) { lessons.push([count, key, all[key].t]); total += count; }
    });
    lessons.sort(function (a, b) { return b[0] - a[0]; });
    review.innerHTML = '';
    put(review, text('h2', 'Review due'));
    if (!total) {
      put(review, text('p', n ? 'Nothing to review today. Next review in ' + many(next - day, 'day') + '.' : 'Open a lesson and try its quiz. The questions come back here.'));
    } else {
      put(review, text('p', many(total, 'question') + ' to answer again. A short review now helps you remember them for longer.'));
      var list = el('ul', '', 'rows');
      lessons.slice(0, 5).forEach(function (l) {
        var a = el('a');
        a.href = 'l/' + l[1] + '.html#review';
        put(list, put(el('li'), put(a, text('span', l[2]), text('span', many(l[0], 'question'), 'size'))));
      });
      put(review, list);
      if (lessons.length > 5) put(review, text('p', 'And ' + many(lessons.length - 5, 'more lesson') + ' after these.'));
    }
    put(review, learners(home));
  }

  function lesson(data) {
    var key = location.pathname.replace(/^.*\//, '').replace(/\.html$/, '');
    var heading = doc.getElementsByTagName('h1')[0].textContent;
    var every = data.s.concat(data.e), known = {};
    every.forEach(function (q) { q.id = name(q, data.i); known[q.id] = 1; });
    forget();
    if (location.hash === '#review' && waiting().length) run(waiting(), 'Review'); else menu();

    // Questions the source has changed or removed would stay due for ever.
    function forget() {
      var all = cards(), c = all[key] && all[key].c, gone = false;
      for (var q in c) if (!known[q]) { delete c[q]; gone = true; }
      if (gone) write(cardsKey(), all);
    }
    function waiting() {
      var c = (cards()[key] || {}).c || {}, day = today();
      return every.filter(function (q) { return c[q.id] && due(c[q.id], day); });
    }
    function keep(q, right) {
      var all = cards(), mine = all[key] || (all[key] = { t: heading, c: {} });
      mine.t = heading;
      mine.c[q.id] = move(mine.c[q.id], right, today());
      return !!(read(WHO) || write(WHO, who)) && write(cardsKey(), all);
    }

    function clear(title) { panel.innerHTML = ''; var h = text('h2', title); h.tabIndex = -1; put(panel, h); return h; }
    function menu() {
      clear('Quiz');
      var d = waiting();
      if (d.length) put(panel, button('Review (' + d.length + ' due)', function () { run(d, 'Review'); }));
      if (data.s.length) put(panel, button('Before the lesson (' + data.s.length + ')', function () { run(data.s, 'Before the lesson'); }, 'plain'));
      if (data.e.length) put(panel, button('After the lesson (' + data.e.length + ')', function () { run(data.e, 'After the lesson'); }, d.length ? 'plain' : ''));
      forget();
      put(panel, learners(menu), text('p', 'Questions from the original lesson, changed to work on this page.', 'size'));
    }

    function picture(n) {
      var i = data.i[n], box = el('div'), img = el('img'), frame = el('picture'), webp = el('source'), file = media + i[0] + version, jpg = file.replace('.webp', '.jpg');
      img.width = i[1]; img.height = i[2]; img.alt = i[3] || 'Picture without a description';
      webp.type = 'image/webp';
      webp.srcset = file;
      if (data.j) {
        put(frame, webp);
        // A phone that learned WebP after the quiz was kept has only the JPEG.
        img.onerror = function () { img.onerror = null; frame.removeChild(webp); img.src = jpg; };
      }
      put(box, put(frame, img));
      // Last, because outside the frame the browser would fetch the JPEG at once.
      img.src = data.j ? jpg : file;
      if (i[5]) put(box, text('small', i[5]));
      return box;
    }
    function note(n) {
      var t = data.n[n];
      return t[1] !== undefined ? '<b>A common mistake:</b> ' + t[0] + (t[1] ? '<br><b>What helps:</b> ' + t[1] : '') : '<b>Remember:</b> ' + t[0];
    }

    function run(list, title) {
      var at = 0, good = 0, missed = [], unsaved = false;
      ask();

      function ask() {
        var q = list[at], h = clear(title + ': ' + (at + 1) + ' of ' + list.length);
        put(panel, el('p', q.q));
        if (q.i !== undefined) put(panel, picture(q.i));
        var body = el('div'), say = el('div'), check = button('Check', function () { part.check(); });
        say.setAttribute('role', 'status');
        var part = (q.c ? choose : q.s ? type : sort)(q, body, check, say, done);
        put(panel, body, check, say);
        h.focus();

        function done(right, answer) {
          check.hidden = true;
          say.innerHTML = '';
          put(say, el('p', '<b>' + (right ? 'Right.' : 'Not right yet.') + '</b>' + (answer ? ' The answer is: ' + answer : '')));
          if (!right && q.n !== undefined) put(say, el('p', note(q.n), 'note'));
          unsaved = !keep(q, right) || unsaved;
          if (right) good++; else missed.push(q);
          if (!right && q.s) {
            var mine = button('My answer means the same', function () {
              var all = cards();
              missed.pop(); good++;
              // Undo the wrong answer first, so that it counts like any right one.
              if (before) all[key].c[q.id] = before; else delete all[key].c[q.id];
              write(cardsKey(), all);
              keep(q, true);
              mine.hidden = true;
            }, 'plain');
            put(say, mine);
          }
          put(say, button(at + 1 < list.length ? 'Next question' : 'Finish', function () { at++; if (at < list.length) ask(); else end(); }));
        }
        var before = ((cards()[key] || {}).c || {})[q.id];
      }

      function end() {
        clear(good + ' of ' + list.length + ' right');
        if (unsaved) put(panel, text('p', 'This browser cannot remember your results, so there will be no review.', 'note'));
        else put(panel, text('p', 'The questions come back on the first page when it is time to review them: missed ones tomorrow, the others later.'));
        if (data.n.length) {
          var all = el('ul');
          data.n.forEach(function (x, n) { put(all, el('li', note(n).replace('<b>Remember:</b> ', ''))); });
          put(panel, text('h3', 'Remember from this lesson'), all);
        }
        if (missed.length) put(panel, button('Try the missed ones again', function () { run(missed, 'Again'); }));
        put(panel, button('All quizzes', menu, 'plain'));
      }
    }

    function choose(q, body, check, say, done) {
      var several = q.r.length > 1, rows = [];
      if (several) put(body, text('p', 'Choose ' + q.r.length + ' answers.'));
      q.c.forEach(function (c) {
        var row = el('label', '', 'o'), input = el('input');
        input.type = several ? 'checkbox' : 'radio';
        input.name = 'answer';
        put(row, input, el('span', ' ' + (c.pop ? c[1] : c)));
        if (c.pop) put(row, picture(c[0]));
        rows.push([row, input]);
        put(body, row);
      });
      return { check: function () {
        var n = 0, right = true;
        rows.forEach(function (r, i) {
          if (r[1].checked) n++;
          if (r[1].checked !== q.r.indexOf(i) >= 0) right = false;
        });
        if (!n || (several && n !== q.r.length)) { say.textContent = several ? 'Choose ' + q.r.length + ' answers.' : 'Choose an answer first.'; return; }
        rows.forEach(function (r, i) {
          var yes = q.r.indexOf(i) >= 0;
          r[1].disabled = true;
          if (yes || r[1].checked) {
            r[0].className = 'o ' + (yes ? 'yes' : 'no');
            put(r[0], text('b', yes ? ' (right answer)' : ' (your answer)'));
          }
        });
        done(right);
      } };
    }

    function type(q, body, check, say, done) {
      var input = el('input'), warned = false;
      input.type = 'text';
      input.setAttribute('aria-label', 'Your answer');
      input.setAttribute('autocomplete', 'off');
      input.setAttribute('autocapitalize', 'off');
      input.setAttribute('spellcheck', 'false');
      input.onkeydown = function (e) { if (e.keyCode === 13 && !check.hidden) check.onclick(); };
      put(body, input);
      return { check: function () {
        if (!/\S/.test(input.value)) { say.textContent = 'Write an answer first.'; return; }
        var r = same(input.value, q.s);
        if (r === 1 && !warned) { warned = true; say.textContent = 'Nearly. Check your spelling and try again.'; return; }
        input.disabled = true;
        done(r === 2, r === 2 ? '' : text('i', q.s[0]).innerHTML);
      } };
    }

    // Matching and ordering are the same task: put each answer in its place.
    function sort(q, body, check, say, done) {
      var left = q.m ? q.m.map(function (m) { return m[0]; }) : q.o.map(function (o, i) { return 'Number ' + (i + 1); });
      var right = q.m ? q.m.map(function (m) { return m[1]; }) : q.o;
      var pool = shuffled(right), given = [], now = 0;
      if (pool.join() === right.join()) pool.push(pool.shift());
      draw();
      function draw() {
        body.innerHTML = '';
        put(body, text('p', 'Tap the answer that belongs to the marked line. Tap a line to change it.'));
        left.forEach(function (l, i) {
          var row = el('button', l + ': ' + (given[i] === undefined ? '...' : '<b>' + given[i] + '</b>'), 'plain' + (i === now ? ' now' : ''));
          row.type = 'button';
          row.style.display = 'block';
          row.onclick = function () {
            if (given[i] !== undefined) { pool.push(given[i]); given[i] = undefined; }
            now = i;
            draw();
          };
          put(body, row);
        });
        put(body, el('hr'));
        pool.forEach(function (p, n) {
          var b = el('button', p);
          b.type = 'button';
          b.onclick = function () {
            given[now] = p;
            pool.splice(n, 1);
            for (now = 0; now < left.length && given[now] !== undefined; now++);
            draw();
          };
          put(body, b);
        });
        check.disabled = pool.length > 0;
      }
      return { check: function () {
        var all = true;
        body.innerHTML = '';
        left.forEach(function (l, i) {
          // Equal answers are interchangeable.
          var ok = given[i] === right[i];
          all = all && ok;
          put(body, el('div', l + ': <b>' + given[i] + '</b>' + (ok ? '' : '<br>Right answer: <b>' + right[i] + '</b>'), 'o ' + (ok ? 'yes' : 'no')));
        });
        done(all);
      } };
    }
  }

  window.onebarQuiz = { data: lesson, same: same, move: move, due: due, name: name };
  if (review) home();
  if (panel) {
    var questions = el('script');
    questions.src = media + 'questions.js' + version;
    // The page itself is kept together with its questions, so that a review works without internet.
    var page = location.href.split(/[?#]/)[0];
    if (window.caches) Promise.all([caches.match(questions.src), caches.match(page)]).then(function (have) {
      if (!have[0] || !have[1]) return fetch(page).then(function (r) {
        return r.clone().text().then(function (html) {
          // Not if this tab is older than the page: that one asks for other questions.
          if (r.status === 200 && html.indexOf('data-version="' + version.slice(1) + '"') > 0) {
            return caches.open('quiz').then(function (c) { return c.put(page, r); });
          }
        });
      });
    }).catch(function () {});
    questions.onerror = function () { panel.innerHTML = ''; put(panel, text('p', 'The quiz did not load. Check the connection and open this page again.', 'note')); };
    doc.body.appendChild(questions);
  }
})();

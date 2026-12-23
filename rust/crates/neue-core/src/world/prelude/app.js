
(function (g) {
  function own(o, k) { return Object.prototype.hasOwnProperty.call(o, k); }
  function node(kind, props, children) {
    var o = {};
    if (props !== null && typeof props === 'object') for (var k in props) if (own(props, k)) o[k] = props[k];
    o.ui = kind;
    if (children !== undefined) o.children = children;
    return o;
  }
  function box(kind) {
    return function (props, children) {
      if (Array.isArray(props)) { children = props; props = {}; }
      return node(kind, props || {}, children || []);
    };
  }
  function leaf(kind) { return function (props) { return node(kind, props || {}); }; }
  function words(kind, key) {
    return function (text, props) {
      if (text !== null && typeof text === 'object' && !Array.isArray(text)) return node(kind, text);
      var o = node(kind, props || {}); o[key] = text === undefined || text === null ? '' : String(text); return o;
    };
  }
  var ui = {
    col: box('col'), row: box('row'), grid: box('grid'),
    section: function (title, children) {
      if (title !== null && typeof title === 'object' && !Array.isArray(title)) return node('section', title, children || []);
      return node('section', { title: String(title) }, children || []);
    },
    divider: leaf('divider'), space: leaf('space'),
    text: words('text', 'text'), note: words('note', 'text'), markdown: words('markdown', 'text'), empty: words('empty', 'text'),
    kv: function (rows, props) { var o = node('kv', props || {}); o.rows = rows; return o; },
    stat: leaf('stat'), button: leaf('button'), input: leaf('input'), stepper: leaf('stepper'), slider: leaf('slider'),
    select: leaf('select'), segmented: leaf('segmented'), toggle: leaf('toggle'), checks: leaf('checks'),
    cardPicker: leaf('cardPicker'), deckPicker: leaf('deckPicker'),
    table: leaf('table'), cards: leaf('cards'), card: words('card', 'card'), progress: leaf('progress'),
    board: function (kind, body, props) { var o = node('board', props || {}); o.kind = String(kind); o.body = body; return o; }
  };
  g.ui = ui;
  g.__mathFor = function (seed) {
    var m = Object.create(Math), r = g.ygo.rng(seed);
    m.random = function () { return r.next(); };
    return m;
  };
})(this);

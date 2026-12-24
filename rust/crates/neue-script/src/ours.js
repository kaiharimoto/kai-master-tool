// What this engine needs beside Kotlin's prelude, run after it and before a script.
(function (g) {
  // Guards. One search for a very long word in a very long text is done in one go, which the engine does not look up from.
  ['indexOf', 'lastIndexOf', 'includes', 'split', 'replace', 'replaceAll'].forEach(function (name) {
    var f = String.prototype[name];
    String.prototype[name] = function (what) {
      if (typeof what === 'string' && what.length > 1000 && what.length * String(this).length > 4e10) {
        throw new RangeError(name + ' would compare more than 40,000,000,000 characters');
      }
      return f.apply(this, arguments);
    };
  });

  // What scripts written for the app's older engine may lean on, and this one has not.
  function hidden(o, name, value) {
    if (!(name in o)) Object.defineProperty(o, name, { value: value, writable: true, configurable: true, enumerable: false });
  }
  // Array.map(list, f), as the older engine had beside list.map(f).
  ['concat', 'every', 'filter', 'find', 'findIndex', 'forEach', 'indexOf', 'join', 'lastIndexOf', 'map', 'pop', 'push', 'reduce',
    'reduceRight', 'reverse', 'shift', 'slice', 'some', 'sort', 'splice', 'unshift'].forEach(function (name) {
    var f = Array.prototype[name];
    hidden(Array, name, function (list) { return f.apply(list, Array.prototype.slice.call(arguments, 1)); });
  });
  // Where an error was made: e.lineNumber and e.fileName, read off its stack.
  function where(i) {
    return function () {
      var rows = String(this.stack).split('\n');
      for (var n = 0; n < rows.length; n++) {
        var m = /([^\s(]+):(\d+):\d+\)?$/.exec(rows[n]);
        if (m && m[1] !== 'ygo') return i === 1 ? m[1] : Number(m[2]);
      }
      return undefined;
    };
  }
  function place(name, i) {
    Object.defineProperty(Error.prototype, name, {
      get: where(i), configurable: true, enumerable: false,
      set: function (v) { Object.defineProperty(this, name, { value: v, writable: true, configurable: true }); }
    });
  }
  place('fileName', 1);
  place('lineNumber', 2);

  // Words in the order a person reads them: signs, figures, letters; an accent or a capital only between words else alike.
  // The engine's own goes by the letters' numbers, which puts every capital before every small letter.
  function plain(s) {
    return (/[^\x00-\x7f]/.test(s) ? s.normalize('NFD').replace(/[\u0300-\u036f]/g, '') : s).toLowerCase();
  }
  function rank(c) { return c > 47 && c < 58 ? 70000 + c : c > 96 && c < 123 || c > 127 ? 140000 + c : c; }
  function by(a, b, of) {
    var n = Math.min(a.length, b.length);
    for (var i = 0; i < n; i++) {
      var d = of(a.charCodeAt(i)) - of(b.charCodeAt(i));
      if (d) return d < 0 ? -1 : 1;
    }
    return a.length === b.length ? 0 : a.length < b.length ? -1 : 1;
  }
  String.prototype.localeCompare = function (other) {
    var a = String(this), b = String(other);
    if (a === b) return 0;
    return by(plain(a), plain(b), rank) || by(a.toLowerCase(), b.toLowerCase(), Number) || -by(a, b, Number);
  };
})(this);

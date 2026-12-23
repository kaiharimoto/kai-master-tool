fx.card(900000034, {
  effects: [
    fx.activation('e1', { label: 'Wall', from: 'spell_zone', targets: [ fx.pick({ from: 'their monsters', bind: 't' }) ],
      does: [ fx.destroy({ ref: 't' }) ] }),
  ],
})

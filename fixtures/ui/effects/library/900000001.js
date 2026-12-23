fx.card(900000001, {
  effects: [
    fx.ignition('e1', { label: 'Draw', from: 'monsters', opt: fx.opt.perCopy(), does: [ fx.draw(1) ] }),
  ],
})

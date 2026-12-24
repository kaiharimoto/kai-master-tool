fx.card(900000001, {
  effects: [
    fx.trigger('e1', { label: 'Search', on: fx.on.normalSummoned(), opt: fx.opt.byName(),
      does: [ fx.add({ from: 'your deck', where: fx.name(900000034) }) ] }),
  ],
})

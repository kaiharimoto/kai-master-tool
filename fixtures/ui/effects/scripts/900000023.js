fx.card(900000023, {
  effects: [
    fx.activation('e1', { label: 'Call', opt: fx.opt.byName(),
      does: [ fx.specialSummon({ from: 'your deck', where: fx.monster() }) ] }),
  ],
})

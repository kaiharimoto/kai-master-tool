fx.card(900000002, {
  effects: [
    fx.ignition('e1', { label: 'Mill', from: 'monsters', does: [ fx.send({ from: 'your deck', where: fx.monster() }) ] }),
  ],
})

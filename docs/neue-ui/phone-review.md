# Builder review

## Card size and navigation

The phone opens in Overview. Fit every enabled section together in the space above the dock. Use ten Main
cards per row and fifteen per row in Extra and Side. Fitted and Separate may choose a different Main width.
Keep the group colours, with the names in Groups and the enlarged views. Split gives the deck at least 55%
of the space between the bars. This keeps the full deck visible when a search header needs several lines.

View offers three enlarged grids for precise editing. At 360 dp the 328 dp between margins fit five Compact,
four Standard or three Large cards. Desktop zoom is independent. Overview uses the Compact limit for the pool
so that the results stay large enough for a finger.

The old dock offered an empty drag strip. Its 48 dp selector now names each stop. The Cards and Details tabs
also have full-height touch targets. View keeps the size choices and section names together on narrow phones.

## Dragging

The old preview fed newly packed positions back into hit testing. A stationary finger could therefore indicate a
different card on each pass. The builder now uses the pickup geometry throughout a gesture. A scroll changes
the origin. A narrow strip around a card edge keeps the previous target through small movements.

In As is, the marker describes one copy. In Fitted and Separate it describes a whole set in the same group.
Release commits the indicated order. The packer leaves a hole when filling it would break that order. On narrow
screens an oversized group can use separate rows. A deck change during the carry cancels the edit.

## Regression checks

- Open a full deck at 320, 360, 390 and 412 dp. Check all 70 cards in Split and Deck with groups on and off.
  Repeat with 60 Main cards. Check the three enlarged sizes, a pinch in each direction, the return to a scrolled
  section and all three dock stops. Reopen the deck and check the selected size.
- On a phone and desktop, drag slowly past a card in each arrangement. Hold over the edge and reverse direction.
  Check the marker, destination words and released order. Undo once.
- Drag across a triple, a vertical pair, a different group and the gap after it. The refusal must survive the gap.
  Scroll under a stationary carried card. Cancel mid-drag and confirm the original order.
- Use `PhoneDeckTest` and `DeckAspectTest` for grid geometry. Use `DragStabilityTest`, `BuilderDragTest` and
  `CarryCancelTest` for target selection, commit and cancellation. Run `GroupBandsMemoTest` for packer parity.

#!/usr/bin/env python3
"""The Neue UI boards: real screens drawn to NEUE-UI.md, as HTML for Chromium to photograph.

    python3 docs/neue-ui/boards/src/fetch_cards.py     # the card art, once (into src/cards/, not committed)
    python3 docs/neue-ui/boards/src/boards.py          # writes src/out/*.html
    node docs/neue-ui/boards/src/render.mjs            # photographs them into boards/*.png at 2x

Everything here is placed on the grid of NEUE-UI.md §2 (desk: margins 24, modules of 104 with gutters of 16, lines of
24; phone: 6 columns, margins 16, gutters 8). Nothing is a box, line or border but what §11 and §12 name as content:
cards, group markers, Ai's face, and the four things kai chose by name, drawn as they are until kai answers (§12).
"""
import html
import re

import avatar
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, 'out')
DECK = json.load(open(os.path.join(HERE, 'cards', 'deck.json')))
EXTRA = json.load(open(os.path.join(HERE, 'cards', 'extra.json')))
INFO = DECK['info']

PRISM = ['#FF4D6A', '#FFB020', '#2CE08B', '#35E0FF', '#8A7CFF', '#FF5FD2']

# Card ids, by name, from lab.ydkx.
ARIAS, BACKJACK, ARIANNA, FUWALOS, PURULIA = '73602965', '60990740', '1225009', '42141493', '84192580'
CHANDRA, STOVIE, COOCLOCK, ROLLBACK, LADY, LOVELY = '37629703', '74018812', '2511', '6351147', '81497285', '2347656'
SIMUL, DARUMA, DOGMATIKA, TRAPTRICK, BIGWELCOME, WELCOME, DOMINUS = (
    '25096909', '30748475', '82956214', '80101899', '92714517', '5380979', '40366667')

GROUPS = [  # (name, colour index, cards in order)
    ('Labrynth engine', 2, [ARIAS] * 3 + [ARIANNA] * 2 + [CHANDRA] * 3 + [STOVIE] * 3 + [COOCLOCK, LADY, LOVELY]
     + [BIGWELCOME] * 3 + [WELCOME] * 2 + [TRAPTRICK] * 3),
    ('Handtraps', 3, [FUWALOS] * 3 + [PURULIA] * 3),
    ('Rollback', 5, [BACKJACK] * 3 + [ROLLBACK]),
    ('Breakers', 4, [DOGMATIKA] * 2 + [DARUMA] * 2 + [SIMUL] * 2 + [DOMINUS] * 2),
]


def esc(s):
    return html.escape(s, quote=True)


def img(cid, kind='small'):
    return f'../cards/{kind}/{cid}.jpg'


def card(x, y, w, cid, kind='small', extra=''):
    h = round(w * 1185 / 813, 1)
    return f'<div class="card" style="left:{x}px;top:{y}px;width:{w}px;height:{h}px;background-image:url({img(cid, kind)});{extra}"></div>'


def square(cid, size, extra=''):
    return f'<span class="sq" style="width:{size}px;height:{size}px;background-image:url({img(cid, "crop")});{extra}"></span>'


def at(x, y, inner, w=None, cls='', style=''):
    ws = f'width:{w}px;' if w is not None else ''
    return f'<div class="abs {cls}" style="left:{x}px;top:{y}px;{ws}{style}">{inner}</div>'


def line(x, y, w, inner, cls=''):
    """One line of 24 at (x, y): words centred on it."""
    return at(x, y, inner, w, 'line ' + cls)


def words(*parts, gap=16):
    """Words in a row: each part is (text, cls)."""
    out = []
    for p in parts:
        if isinstance(p, str):
            out.append(f'<span class="nowrap">{esc(p)}</span>')
        else:
            t, c = p
            out.append(f'<span class="nowrap {c}">{esc(t)}</span>')
    return f'<span class="row gap{gap}">' + ''.join(out) + '</span>'


def page(name, theme, w, h, body):
    os.makedirs(OUT, exist_ok=True)
    doc = (f'<!doctype html><html data-theme="{theme}"><head><meta charset="utf-8">'
           f'<link rel="stylesheet" href="../neue_ui.css"><style>body{{width:{w}px;height:{h}px}}</style></head>'
           f'<body>{body}</body></html>')
    open(os.path.join(OUT, f'{name}-{theme}.html'), 'w').write(doc)


def ai_face(x, y, size, theme):
    """Ai's face, from the app's own traced geometry (avatar.py): content (NEUE-UI §11), the same in both looks."""
    return at(x, y, avatar.svg(size))


# ---------------------------------------------------------------------------------------------------------------- desk
W, H = 1920, 1080
M = 24                       # margin
COL = lambda n: M + (n - 1) * 120   # the left edge of module n (104 + 16)

POOL_X, POOL_W = 24, 344             # modules 1-3
DECK_X = 400                          # two gutters after the pool
GROUPS_X, GROUPS_W = 1296, 224        # two modules
INSP_X, INSP_W = 1552, 344            # three modules, to the margin
DECK_W = GROUPS_X - 32 - DECK_X       # 864


def bar(theme, page_no, page_name, middle='', right=''):
    """The one bar: 48, two lines. The page's numeral in column 1, the page's own words from the deck's edge."""
    return (line(M, 12, 360, words((page_no, 'label'), page_name, gap=12))
            + at(DECK_X, 10, middle, cls='row')
            + at(W - M - 1100, 12, f'<div class="line" style="justify-content:flex-end;width:1100px">{right}</div>'))


def builder_bar(theme, deck_name='lab'):
    right = ''.join([
        words('Undo', ('Redo', 'q'), 'History'),
        '<span style="width:32px"></span>',
        words(('TCG', 'm'), ('OCG', 'q'), ('Genesys', 'q')),
        '<span style="width:32px"></span>',
        words('Import…', 'Export…', 'Picture…'),
        '<span style="width:32px"></span>',
        words(('Auto save', 'm'), ('Saved', 'q')),
        '<span style="width:28px"></span>',
        '<span style="width:28px"></span>',
        '<span style="width:20px"></span>',
        words('Full screen'),
    ])
    middle = f'<span class="title">{esc(deck_name)}</span><span style="width:16px"></span><span class="label">Legal in TCG</span>'
    return bar(theme, '01', 'Builder', middle, right) + ai_face(W - M - 92 - 34, 8, 30, theme)


POOL_IDS = [ARIAS, BACKJACK, ARIANNA, FUWALOS, PURULIA, CHANDRA, STOVIE, COOCLOCK, ROLLBACK, LADY, LOVELY, SIMUL, DARUMA,
            DOGMATIKA, TRAPTRICK, BIGWELCOME, WELCOME, DOMINUS] + [v[0] for v in EXTRA.values()] + DECK['deck']['extra']


def pool(theme, x=POOL_X, w=POOL_W, top=48, cols=5, rows=12):
    out = [
        line(x, top, w, f'<span class="q grow">Search 14,709 cards</span>{words("Filters…", "Hide")}'),
        line(x, top + 24, w, f'<span class="grow">{words(("All cards", "m"), "New list…")}</span>{words(("Text", "m"), ("Side", "q"))}'),
        line(x, top + 48, w, '<span class="label">150 of 14,709</span>'),
    ]
    gap = 4
    cw = (w - gap * (cols - 1)) / cols
    ch = cw * 1185 / 813
    y0 = top + 72
    i = 0
    for r in range(rows):
        for c in range(cols):
            cid = POOL_IDS[i % len(POOL_IDS)]
            i += 1
            out.append(card(round(x + c * (cw + gap), 1), round(y0 + r * (ch + gap), 1), round(cw, 1), cid))
    return ''.join(out)


def deck_area(theme, selected=None, outlines='neue', x0=DECK_X, top=48, cw=72, extra_side=True, width=DECK_W, lens_row=True):
    """Fitted: each group a block, a whole gap (24) apart. outlines: 'kept' (kai's 5 px outline and name tab),
    'marker' (the name over the piece in ink, its colour as a marker before it), 'names' (the name alone)."""
    ch = round(cw * 1185 / 813, 1)
    G = 24
    tab = 16
    out = []
    lens = (f'<span class="grow">{words(("Groups", "m"), "Set 1…", ("Foil", "m"), ("Extra", "m"), ("Side", "m"))}</span>'
            f'<span class="label" style="margin-right:32px">40 cards · opens 99%</span>'
            f'{words(("As is", "q"), ("Fitted", "m"), ("Separate", "q"))}')
    if lens_row:
        out.append(line(x0, top, width, lens))
    y = top + (24 if lens_row else 0) + tab + 8
    blocks = [  # (group index, x, y, columns)
        (0, x0 + 8, y, 6),
        (1, x0 + 8 + 6 * cw + G, y, 3),
        (2, x0 + 8 + 6 * cw + G, y + 2 * ch + G + tab, 2),
        (3, x0 + 8, y + 4 * ch + G + tab, 4),
    ]
    bottom = y
    for gi, bx, by, cols in blocks:
        name, colour, ids = GROUPS[gi]
        col = PRISM[colour]
        rows = (len(ids) + cols - 1) // cols
        bw, bh = cols * cw, rows * ch
        if outlines in ('master', 'neue'):
            # The outline in the gap round the piece and the tab rising from its top edge: kai's (NEUE.md §3). Master UI
            # draws 5 px and a micro-caps tab; Neue UI redraws it quietly (NEUE-UI §12): 3 px hugging the piece, the tab
            # its words' height in Label, sentence case.
            t = 5 if outlines == 'master' else 3
            lum = 0.2126 * int(col[1:3], 16) + 0.7152 * int(col[3:5], 16) + 0.0722 * int(col[5:7], 16)
            fg = '#000' if lum > 140 else '#fff'
            last = len(ids) - (rows - 1) * cols
            out.append(f'<div class="abs" style="left:{bx-t}px;top:{by-t}px;width:{bw+2*t}px;height:{(rows-1)*ch+2*t if last<cols else bh+2*t}px;outline:{t}px solid {col};outline-offset:-{t}px"></div>')
            if last < cols:
                out.append(f'<div class="abs" style="left:{bx-t}px;top:{by+(rows-1)*ch-t}px;width:{last*cw+2*t}px;height:{ch+2*t}px;outline:{t}px solid {col};outline-offset:-{t}px;clip-path:inset({t}px -{t}px -{t}px -{t}px)"></div>')
            if outlines == 'master':
                tabtext = f'<span style="font-family:Inter;font-size:10px;font-weight:500;letter-spacing:.08em;text-transform:uppercase;padding:0 6px;line-height:16px;display:inline-block;background:{col};color:{fg}">{esc(name)}</span>'
            else:
                tabtext = f'<span class="label" style="padding:0 6px;line-height:16px;display:inline-block;background:{col};color:{fg}">{esc(name)}</span>'
            out.append(at(bx - t, by - t - tab, tabtext))
        elif outlines == 'marker':
            out.append(at(bx, by - tab - 4, f'<span class="row gap8"><span class="swatch" style="background:{col}"></span><span class="label">{esc(name)}</span></span>'))
        else:
            out.append(at(bx, by - tab - 4, f'<span class="label">{esc(name)}</span>'))
        for i, cid in enumerate(ids):
            cx, cy = bx + (i % cols) * cw, by + (i // cols) * ch
            sel = selected == (gi, i)
            if sel:
                continue
            out.append(card(cx, cy, cw, cid))
        if selected and selected[0] == gi:
            i = selected[1]
            cx, cy = bx + (i % cols) * cw, by + (i // cols) * ch
            style = selected_style(selected_mode)
            out.append(card(cx, cy, cw, ids[i], extra=style))
        bottom = max(bottom, by + bh)
    if extra_side:
        ey = bottom + 32
        sw = width / 15
        for i, cid in enumerate(DECK['deck']['extra']):
            out.append(card(round(x0 + i * sw, 1), ey, round(sw, 1), cid))
        sy = ey + round(sw * 1185 / 813) + 24
        for i, cid in enumerate(DECK['deck']['side']):
            out.append(card(round(x0 + i * sw, 1), sy, round(sw, 1), cid))
    return ''.join(out)


selected_mode = 'line'


def selected_style(mode):
    if mode == 'frame':   # Master UI: framed outside its edge in paper and ink, standing up out of the page
        return 'transform:scale(1.06);z-index:5;box-shadow:0 0 0 3px var(--paper),0 0 0 4px var(--ink);'
    # Neue UI (§12): standing up as now, one 2 px ink line 4 px outside its edge
    return 'transform:scale(1.06);z-index:5;outline:2px solid var(--ink);outline-offset:4px;'


def groups_panel(theme, x=GROUPS_X, w=GROUPS_W, top=48, hovered=0):
    def nums(a, b):
        return f'<span class="r" style="width:32px">{a}</span><span class="r" style="width:32px">{b}</span>'
    out = [
        line(x, top, w, f'<span class="label grow">Questions</span><span class="label r" style="width:32px">1st</span><span class="label r" style="width:32px">2nd</span>'),
        line(x, top + 24, w, f'<span class="grow">Opens</span>{nums("99", "99")}'),
        line(x, top + 48, w, f'<span class="grow nowrap">Opens with interaction</span>{nums("57", "65")}'),
        line(x, top + 72, w, 'New question…'),
        line(x, top + 120, w, f'<span class="label grow">Groups</span><span class="label r" style="width:32px">1st</span><span class="label r" style="width:32px">2nd</span>'),
    ]
    y = top + 144
    stats = {0: ('22', '99', '99'), 1: ('6', '58', '65'), 2: ('4', '44', '51'), 3: ('8', '67', '74')}
    for gi in (0, 1, 3, 2):
        name, colour, ids = GROUPS[gi]
        n, a, b = stats[gi]
        out.append(line(x, y, w, f'<span class="swatch" style="background:{PRISM[colour]};margin-right:8px"></span>'
                                 f'<span class="grow nowrap">{esc(name)}</span><span class="r q" style="width:24px">{n}</span>{nums(a, b)}'))
        y += 24
        if gi == hovered:
            out.append(line(x + 20, y, w - 20, words('Edit cards', '↑', '↓', 'Delete', gap=16)))
            y += 24
    out.append(line(x, y, w, 'New group…'))
    y += 48
    out.append(line(x, y, w, f'<span class="label grow">Share of the deck</span>{words(("1 / 4", "label"), "‹", "›", ("Auto", "m"), gap=12)}'))
    y += 24
    for name, n, p in (('Labrynth engine', 22, '55%'), ('Handtraps', 6, '15%'), ('Breakers', 8, '20%'), ('Rollback', 4, '10%'), ('Ungrouped', 0, '0%')):
        out.append(line(x, y, w, f'<span class="grow nowrap">{name}</span><span class="r q" style="width:24px">{n}</span><span class="r" style="width:48px">{p}</span>'))
        y += 24
    out.append(at(x, y + 4, '<span class="q">Ungrouped is what no group claims.</span>', w))
    y += 48 + 16
    sw = ''.join(f'<span class="swatch" style="background:{c}"></span>' for c in PRISM)
    out.append(line(x, y, w, f'<span class="label" style="margin-right:12px">Palette</span><span class="grow">Prism…</span><span class="row gap4" style="gap:4px">{sw}</span>'))
    return ''.join(out)


def inspector(theme, cid=LADY, x=INSP_X, w=INSP_W, top=48):
    c = INFO[cid]
    pic_w = 232
    out = [card(x, top + 8, pic_w, cid, kind='full')]
    ph = round(pic_w * 1185 / 813)
    out.append(at(x + pic_w + 16, top + 8, f'<div class="label">Copies in the deck</div><div>1 of 1</div>'
                  f'<div style="height:24px"></div><div class="label">Artwork</div><div>1 / 2</div>'
                  f'<div style="height:24px"></div><div class="label">Limit</div><div>Unlimited</div>', w - pic_w - 16))
    y = top + 8 + ph + 24
    out.append(at(x, y, f'<div class="title">{esc(c["name"])}</div>', w))
    y += 56 + 8
    meta = f'{c["race"]} · {c["attr"].title()} · Level {c["level"]}'
    out.append(at(x, y, f'<div class="label">{esc(meta)}</div><div class="row gap16"><span>ATK {c["atk"]}</span><span>DEF {c["def"]}</span></div>', w))
    y += 48
    out.append(at(x, y, f'<div style="font-size:14px;line-height:20px">{esc(c["desc"])}</div>', w))
    return ''.join(out)


def builder(theme, name='01-builder'):
    global selected_mode
    selected_mode = 'line'
    body = (builder_bar(theme) + pool(theme) + deck_area(theme, selected=(0, 12)) + groups_panel(theme)
            + inspector(theme))
    page(name, theme, W, H, body)


# ------------------------------------------------------------------------------------------------------------- decks
DECKS = [
    ('lab', [LADY, ARIANNA, BIGWELCOME], 'Labrynth · Trap · Handtraps', '40 · 15 · 15', 'Today', True),
    ('Fiendsmith Radiant Typhoon', ['60764609', '72270339', '14558127'], 'Fiendsmith · Light · Combo', '40 · 15 · 15', 'Yesterday', False),
    ('Snake-Eye Fire King', ['9674034', '18621798', '10045474'], 'Snake-Eye · Fire King · Fire', '40 · 15 · 15', '2 Dec', False),
    ('Ryzeal Mitsurugi', ['34909328', '18176525', '14558127'], 'Ryzeal · Mitsurugi · Xyz', '41 · 15 · 15', '30 Nov', False),
    ('Maliss', ['32061192', '10045474', '14558127'], 'Maliss · Cyberse · Link', '40 · 15 · 15', '28 Nov', False),
    ('Dracotail', ['1498449', '14558127', '10045474'], 'Dracotail · Fusion', '42 · 15 · 15', '21 Nov', False),
    ('K9 Vanquish Soul', ['92248362', '10045474', '14558127'], 'K9 · Vanquish Soul', '40 · 15 · 15', '19 Nov', False),
    ('Azamina', ['73391962', '72270339', '10045474'], 'Azamina · Fiend', '40 · 15 · 13', '12 Nov', False),
    ('Primite', ['56506740', '14558127', '10045474'], 'Primite · Normal', '40 · 15 · 15', '3 Nov', False),
    ('Kashtira', ['32909498', '10045474', '14558127'], 'Kashtira · Zombie', '40 · 15 · 15', '17 Oct', False),
    ('Tearlaments', ['92731385', '14558127', '10045474'], 'Tearlaments · Aqua', '40 · 15 · 15', '2 Oct', False),
    ('Yubel', ['80453041', '14558127', '10045474'], 'Yubel · Fiend · Fusion', '40 · 15 · 15', '14 Sep', False),
]


def decks(theme, name='02-decks'):
    right = words('New deck…', 'Import…', 'Open a folder…')
    out = [bar(theme, '02', 'Decks', '<span class="title">12 decks</span>', right)]
    y = 48
    out.append(line(COL(1), y, 600, '<span class="q">Find a deck, or a card in one</span>'))
    out.append(line(COL(7), y, 900, words(('Changed', 'm'), ('Name', 'q'), ('Tags', 'q'), gap=16)))
    y += 24
    tags = [('All', 'm'), ('Fusion 4', 'q'), ('Labrynth 1', 'q'), ('Trap-heavy 2', 'q'), ('Xyz 3', 'q'), ('Fiend 3', 'q'), ('Combo 5', 'q')]
    out.append(line(COL(1), y, 900, words(*tags, gap=16)))
    y += 48
    # Heads: labels above what they name.
    out.append(line(COL(4), y, 300, '<span class="label">Deck</span>'))
    out.append(line(COL(7), y, 200, '<span class="label">Main · Extra · Side</span>'))
    out.append(line(COL(9), y, 300, '<span class="label">Tags</span>'))
    out.append(line(COL(12), y, 224, '<span class="label" style="width:224px;text-align:right">Changed</span>'))
    y += 24
    for i, (dn, covers, tags, counts, when, default) in enumerate(DECKS):
        sq = ''.join(square(c, 48, 'margin-right:8px') for c in covers)
        out.append(at(COL(1), y + 8, f'<span class="row">{sq}</span>'))
        hovered = i == 2
        name_html = f'<span class="m">{esc(dn)}</span>' if default else esc(dn)
        out.append(at(COL(4), y + 8, f'<div>{name_html}</div><div class="label">{"Default · opens in the Builder" if default else ""}</div>', 340))
        out.append(at(COL(7), y + 8, f'<div>{counts}</div>', 200))
        out.append(at(COL(9), y + 8, f'<div class="nowrap">{esc(tags)}</div>', 340))
        if hovered:
            out.append(at(COL(12) - 240, y + 8, f'<div class="row gap16" style="justify-content:flex-end;width:464px">{words("Open", "Duplicate", "Export…", "Make default", "Delete")}</div>'))
        else:
            out.append(at(COL(12), y + 8, f'<div class="r" style="width:224px">{when}</div>'))
        y += 72 - 8
    page(name, theme, W, H, ''.join(out))


# ------------------------------------------------------------------------------------------------------------ settings
def settings(theme, name='03-settings'):
    out = [bar(theme, '', 'Settings', '<span class="title">Settings</span><span style="width:16px"></span><span class="label">Stored on this computer · studio</span>', words('Backups…', 'Diagnostics…', 'Report an issue…'))]

    def choice(opts, chosen):
        return words(*[(o, 'm') if o == chosen else (o, 'q') for o in opts], gap=16)

    dark = theme == 'dark'
    left = [
        ('01', 'Appearance', [
            ('Theme', choice(['Light', 'Dark', 'Material'], 'Dark' if dark else 'Light'), 'Dark is Light’s exact inversion. Material, the in-between, comes from its own design round.'),
            ('Screen', words('−', ('100%', 'm'), '+', gap=16), 'Everything, text and cards alike. Ctrl = and Ctrl − from anywhere.'),
            ('Contrast', choice(['Standard', 'High'], 'Standard'), 'High darkens the quiet words, in both themes.'),
            ('Text size', choice(['100%', '115%', '130%'], '100%'), 'The type alone; the panes and the cards keep their size.'),
            ('Foil', choice(['Holographic', 'Classic', 'Off'], 'Holographic'), 'The light on a card’s face. It follows the pointer across the card.'),
            ('Card names', choice(['Foil', 'Foil, outlined', 'Printed'], 'Foil'), 'Stamped in the same foil as the border. Holographic only.'),
            ('Limit marks', choice(['On', 'Off'], 'Off'), 'A 1 or 2 in the corner of a Limited card. A Forbidden card’s 0 always shows.'),
            ('Index', choice(['Folds away', 'Pinned'], 'Folds away'), 'Out when the pointer reaches the window’s left edge. Ctrl 1 to Ctrl 0 reach the pages.'),
        ]),
        ('02', 'Building', [
            ('Pool columns', words(('Auto…', '')), 'Auto draws the pool’s cards the size of the main deck’s.'),
            ('Screenshot', choice(['Picture', 'List'], 'Picture'), 'List is made to read on a phone.'),
            ('Search card text', choice(['On', 'Off'], 'On'), 'text: name: and "quoted words" narrow it.'),
        ]),
    ]
    right = [
        ('03', 'Assistant', [
            ('Who answers', choice(['Ai', 'Chessy'], 'Ai'), None),
            ('Name', words('Ai', 'Rename…'), None),
            ('Thinking', choice(['Shown', 'Folded', 'Hidden'], 'Folded'), 'Its reasoning, under each answer.'),
            ('Changes', choice(['Allow', 'Ask me first', 'Off'], 'Ask me first'), 'Edits to decks, groups, webs and settings.'),
            ('Deleting', choice(['Allow', 'Ask me first', 'Off'], 'Ask me first'), None),
            ('Outside the app', choice(['Allow', 'Ask me first', 'Off'], 'Off'), 'The web, YouTube, a course in your browser.'),
            ('Usage', words(('This month 4.1 M tokens', ''), 'Details…'), None),
            ('What it knows', words('Brain…', 'Forget everything…'), None),
        ]),
        ('04', 'Sync', [
            ('Meet your devices in', choice(['A folder', 'WebDAV', 'Google Drive', 'Nowhere'], 'A folder'), None),
            ('Folder', words('~/Dropbox/Neue', 'Change…'), 'Last 2 minutes ago, with 3 devices.'),
        ]),
    ]

    def column(x, sections):
        y = 96
        for num, title, rows in sections:
            out.append(at(x, y, f'<span class="label">{num}</span>'))
            out.append(at(x + 120, y - 6, f'<span class="title">{title}</span>'))
            y += 48
            for nm, value, help_ in rows:
                out.append(line(x + 120, y, 340, f'<span>{esc(nm)}</span>'))
                out.append(line(x + 480, y, 440, value))
                if help_:
                    out.append(at(x + 120, y + 24, f'<div class="q" style="width:340px">{esc(help_)}</div>', 340))
                    y += 24 + 20 * (1 + len(help_) // 48)
                else:
                    y += 24
                y += 16
            y += 32

    column(COL(1), left)
    column(COL(9) - 48, right)
    page(name, theme, W, H, ''.join(out))


# --------------------------------------------------------------------------------------------------- dialog and menu
def dialog(theme, name='04-dialog'):
    under = builder_bar(theme) + pool(theme) + deck_area(theme) + groups_panel(theme, hovered=None) + inspector(theme)
    x = (W - 584) // 2   # five modules
    y = 216
    d = [
        at(x, y, '<div class="title">New opponent</div>', 584),
        at(x, y + 40, '<div>A deck in no web is sided against opponents you make here. Link a library decklist to it later.</div>', 584),
        at(x, y + 104, '<div class="label">Name</div><div>Snake-Eye Fire King<span class="caret"></span></div>', 584),
        at(x, y + 160, '<div class="label">Suggested from the name</div>', 584),
    ]
    sq = ''.join(f'<span style="display:inline-block;margin-right:16px;width:104px;vertical-align:top">{square(c, 104)}<span class="label" style="display:block;margin-top:4px">{esc(n)}</span></span>'
                 for c, n in (('9674034', 'Snake-Eye Ash'), ('18621798', 'Fire King Avatar Arvata'), ('10045474', 'Infinite Impermanence')))
    d.append(at(x, y + 180, sq, 584))
    d.append(at(x, y + 340, '<div class="label">Their share of the field</div><div class="row gap16"><span>−</span><span class="m">12%</span><span>+</span></div>', 584))
    d.append(at(x, y + 400, '<div class="label">Plays first</div>' + words(('Often', 'm'), ('Sometimes', 'q'), ('Never', 'q')), 584))
    d.append(line(x, y + 480, 584, f'<span class="grow"></span>{words("Cancel", ("Add the opponent", "m"), gap=32)}'))
    # The dialog stands on a paper field a margin past its words (kai, 2026-12-08): no edge, no shadow, no radius.
    m = 24
    field = f'<div class="ground" style="left:{x - m}px;top:{y - m}px;width:{584 + 2 * m}px;height:{504 + 2 * m}px"></div>'
    body = under + '<div class="veil"></div>' + field + ''.join(d)
    page(name, theme, W, H, body)


def menu(theme, name='05-menu', mode='ground'):
    under = builder_bar(theme) + pool(theme) + deck_area(theme, selected=(0, 9)) + groups_panel(theme, hovered=None) + inspector(theme)
    entries = [
        [('Open it large', 'Hold'), ('Add a copy', 'Right-click the pool'), ('Take a copy out', 'Right-click')],
        [('Move to the Side Deck', ''), ('Put in a group', '→'), ('Artwork  1 / 2', 'A'), ('Put on the list', 'L')],
        [('Write its effect…', ''), ('Ask Ai about it', '')],
        [('Take every copy out', '')],
    ]
    x, y = 760, 330
    w = 280
    rows = []
    yy = 0
    for gi, group in enumerate(entries):
        for t, k in group:
            rows.append(line(x, y + yy, w, f'<span class="grow">{esc(t)}</span><span class="label q">{esc(k)}</span>'))
            yy += 24
        yy += 12
    h = yy - 12
    pad = 16
    if mode == 'ground':
        ground = f'<div class="ground" style="left:{x - pad}px;top:{y - pad + 0}px;width:{w + 2 * pad}px;height:{h + 2 * pad}px"></div>'
        body = under + ground + ''.join(rows)
    else:
        body = under + '<div class="veil"></div>' + ''.join(rows)
    page(name, theme, W, H, body)


def palette(theme, name='11-palette'):
    under = builder_bar(theme) + pool(theme) + deck_area(theme) + groups_panel(theme, hovered=None) + inspector(theme)
    x, w = COL(6), 584          # five modules, on the window's modules
    y = 168
    rows = [line(x, y, w, '<span class="grow">Type a command or a card name<span class="caret"></span></span><span class="label q">Esc</span>')]
    y += 48
    entries = [('Go', 'Builder', 'Ctrl 1'), ('', 'Decks', 'Ctrl 2'), ('', 'Siding', 'Ctrl 3'), ('', 'Format', 'Ctrl 4'), ('', 'Prep', 'Ctrl 5'),
               ('', 'Present', 'Ctrl 6'), ('', 'Duel', 'Ctrl 7'), ('', 'Ai World', 'Ctrl 8'), ('', 'Shootout', 'Ctrl 9'),
               ('', 'Gameplay Mapper', 'Ctrl Shift M'), ('', 'Settings', 'Ctrl ,'), (None, None, None), ('Deck', 'Save', 'Ctrl S'),
               ('', 'Export…', 'Ctrl E'), ('', 'Picture…', 'Ctrl Shift S')]
    for k, t, key in entries:
        if k is None:
            y += 24
            continue
        rows.append(line(x, y, w, f'<span class="label" style="width:120px">{k}</span><span class="grow{" m" if t == "Builder" else ""}">{t}</span><span class="label q">{key}</span>'))
        y += 24
    # The keys' place: the focus triangle in the margin, pointing at the entry Enter would run (NEUE-UI §6.6).
    rows.append(tri(x + 104, 168 + 48 + 12, size=8, rotate=90, theme=theme))
    page(name, theme, W, H, under + '<div class="veil"></div>' + ''.join(rows))


# -------------------------------------------------------------------------------------------------------------- Ai
def ai(theme, name='06-ai'):
    # On the builder Ai takes the inspector's place (NeueState.aiDocked), three modules wide as the inspector is.
    ax, aw = INSP_X, INSP_W
    out = [builder_bar(theme), pool(theme), deck_area(theme), groups_panel(theme, hovered=None)]
    out.append(ai_face(ax, 52, 20, theme))
    out.append(line(ax + 28, 50, aw - 28, f'<span class="m">Ai</span><span style="width:8px"></span><span class="q grow">Anthropic</span>{words(("40k", "label"), "Crew", "Seminar", "More…", gap=12)}'))
    out.append(line(ax, 74, aw, words('Teach…', 'Guide', 'About you', gap=16)))
    chips = ''.join(f'<span style="display:inline-block;margin-right:16px;width:104px;vertical-align:top">{square(c, 104)}<span class="label" style="display:block;margin-top:4px">{n}</span></span>'
                    for c, n in (('10045474', 'Infinite Impermanence'), ('27204311', 'Nibiru, the Primal Being')))
    flow = [
        ('<div class="label">You</div>', 0), ('Tune this for a field full of Maliss and Mitsurugi, and group it.', 24),
        ('<div class="label">Ai</div>', 0), ('Let me look at the list first.', 4),
        ('<div class="label q">Read the open deck · Found 12 cards for “negate”</div>', 16),
        ('<span class="m">The plan</span>', 0), ('Your engine is tight — the flex slots are the problem.', 8),
        ('<span class="m">+1</span>  Infinite Impermanence: Maliss lives on its link plays.', 4),
        ('<span class="m">−1</span>  Nibiru, the Primal Being: Mitsurugi rarely summons five times.', 8),
        ('Grouped into Starters, Extenders, Hand traps and Bricks.', 12), (chips, 12),
        ('<div class="label q">+1 Infinite Impermanence, −1 Nibiru · Grouped the deck: Starters, Extenders, Hand traps, Bricks</div>', 16),
        ('Done — one step of undo if you want it back.', 8), ('<div class="label q">Checked: 2 claims hold · card_info</div>', 0),
    ]
    out.append(at(ax, 120, ''.join(f'<div style="margin-bottom:{g}px">{t}</div>' for t, g in flow), aw))
    # The composer: words where you type, nothing round them.
    out.append(ai_face(ax, H - 24 - 96, 40, theme))
    out.append(at(ax + 52, H - 24 - 92, '<div class="label">Ai</div><div class="q">( ·_· )  waiting for you</div>', 300))
    out.append(line(ax, H - 24 - 48, aw, '<span class="q">Ask Ai…</span>'))
    out.append(line(ax, H - 24 - 24, aw, f'{words("Picture…", "Speak", "Talk", gap=16)}<span class="grow"></span><span class="label q" style="margin-right:16px">Enter sends</span><span class="q m">Send</span>'))
    page(name, theme, W, H, ''.join(out))


# ------------------------------------------------------------------------------------------------------------- Duel
def duel(theme, name='07-duel', zones='kept'):
    right = words('Undo', ('Redo', 'q'), gap=16)
    middle = (words('New duel…', 'Replays…', 'Table…', 'Seat: Kai', gap=24)
              + '<span style="width:48px"></span><span class="q nowrap">Type a command · s h2 m3 · a m3 om1 · hand</span>')
    out = [bar(theme, '07', 'Duel', middle, right + '<span style="width:24px"></span>' + words('Log', 'Full screen'))]
    # The table: five zones a row, the card the only free variable (DuelLayout). Zones as kai has them, or not (§12).
    cw = 104
    chh = round(cw * 1185 / 813)
    zx0 = 600
    zgap = 16
    rows_y = [168, 168 + chh + 12, 168 + 2 * (chh + 12) + 24, 168 + 3 * (chh + 12) + 48, 168 + 4 * (chh + 12) + 48]
    back = '../cards/back.png'

    def zone(x, y, label=''):
        if zones == 'kept':
            return f'<div class="abs" style="left:{x}px;top:{y}px;width:{cw}px;height:{chh}px;outline:1px solid var(--quiet);outline-offset:-1px"></div>' + (at(x, y + chh / 2 - 8, f'<div class="label q" style="width:{cw}px;text-align:center">{label}</div>') if label else '')
        if zones == 'corners':
            arm = 8
            s = f'position:absolute;width:{arm}px;height:{arm}px;border-color:var(--quiet);border-style:solid;'
            return (f'<div style="{s}left:{x}px;top:{y}px;border-width:1px 0 0 1px"></div><div style="{s}left:{x+cw-arm}px;top:{y}px;border-width:1px 1px 0 0"></div>'
                    f'<div style="{s}left:{x}px;top:{y+chh-arm}px;border-width:0 0 1px 1px"></div><div style="{s}left:{x+cw-arm}px;top:{y+chh-arm}px;border-width:0 1px 1px 0"></div>'
                    + (at(x, y + chh / 2 - 8, f'<div class="label q" style="width:{cw}px;text-align:center">{label}</div>') if label else ''))
        return at(x, y + chh / 2 - 8, f'<div class="label q" style="width:{cw}px;text-align:center">{label}</div>') if label else ''

    def zx(i):
        return zx0 + i * (cw + zgap)

    def place(i, ry, cid=None, setc=False, back_=False, rot=False, plate=None):
        x, y = zx(i), rows_y[ry]
        s = ''
        if back_:
            s += f'<div class="card" style="left:{x}px;top:{y}px;width:{cw}px;height:{chh}px;background-image:url({back})"></div>'
        elif cid:
            s += card(x, y, cw, cid, kind='full')
            if setc:
                s += f'<div class="card" style="left:{x}px;top:{y}px;width:{cw}px;height:{chh}px;background-image:url({back});opacity:.5"></div>'
        if plate:
            s += at(x, y + chh - 22, f'<div class="m" style="width:{cw}px;text-align:center;color:#fff;background:rgba(0,0,0,.72);line-height:22px">{plate}</div>')
        return s
    # Theirs (top two rows), the middle (EMZ), yours (bottom two).
    t = []
    # their S/T row (row 0) and monsters (row 1)
    t.append(place(0, 0, back_=True))
    for i in range(1, 6):
        t.append(zone(zx(i), rows_y[0]))
    t.append(place(3, 0, cid=DARUMA, setc=True))
    t.append(place(6, 0, back_=True))
    t.append(place(0, 1, cid=ROLLBACK))
    for i in range(1, 6):
        t.append(zone(zx(i), rows_y[1]))
    t.append(place(2, 1, cid=ARIAS, plate='0 / 0'))
    t.append(place(3, 1, cid=STOVIE, plate='0 / 2000'))
    t.append(place(4, 1, cid=BACKJACK, plate='0 / 0'))
    t.append(zone(zx(6), rows_y[1], 'Banished'))
    # middle row: Extra Monster Zones and the chain
    t.append(zone(zx(0), rows_y[2], 'Banished'))
    t.append(zone(zx(2), rows_y[2]))
    t.append(zone(zx(4), rows_y[2]))
    t.append(at(zx(3), rows_y[2] + 8, '<div class="label">Chain</div><div><span class="m">1</span>  Absolute King Back Jack</div><div class="label q">Q resolves</div><div class="label q">Shift Q all</div>', cw))
    t.append(zone(zx(6), rows_y[2], 'Banished'))
    # yours
    for i in range(1, 6):
        t.append(zone(zx(i), rows_y[3]))
    t.append(place(2, 3, cid=FUWALOS, plate='100 / 600'))
    t.append(place(3, 3, cid=CHANDRA, plate='1500 / 0'))
    t.append(place(6, 3, cid=BACKJACK, plate='0 / 0'))
    t.append(place(0, 4, back_=True))
    for i in range(1, 6):
        t.append(zone(zx(i), rows_y[4]))
    t.append(place(3, 4, cid=WELCOME, setc=True))
    t.append(place(6, 4, back_=True))
    out.extend(t)
    # The score column: names, LP and the turn in words; the phases a column of words, the one you are in Medium.
    sx = zx(7) + 8
    out.append(at(sx, rows_y[0], '<div class="label">Rival</div><div class="title">6500</div><div class="label q">Thinking</div>', 120))
    out.append(at(sx, rows_y[1] + 16, '<div class="label">Turn 1</div>', 120))
    ph = [('Draw', 'q'), ('Standby', 'q'), ('Main 1', 'm'), ('Battle', ''), ('Main 2', ''), ('End', ''), ]
    yy = rows_y[1] + 48
    for p, c in ph:
        out.append(line(sx, yy, 120, f'<span class="{c}">{p}</span>'))
        yy += 32
    out.append(line(sx, yy + 8, 120, '<span>End turn</span>'))
    out.append(at(sx, rows_y[4] + chh - 56, '<div class="title">8000</div><div class="label">Kai</div>', 120))
    # Hands on the edges.
    hand = [WELCOME, LADY, PURULIA, DOMINUS, TRAPTRICK]
    hw = 130
    for i, cid in enumerate(hand):
        out.append(card(zx(1) + 40 + i * 104, H - 120, hw, cid, kind='full'))
    far = ''.join(f'<div class="card" style="left:{40 + i * 104}px;top:-132px;width:{hw}px;height:{round(hw*1185/813)}px;background-image:url({back})"></div>' for i in range(5))
    out.append(f'<div class="abs" style="left:{zx(1)}px;top:48px;width:700px;height:58px;overflow:hidden">{far}</div>')
    # The card on the left: art and text, the keys pinned under it.
    out.append(at(M, 96, '<div class="label">The card</div><div class="q" style="width:344px">Point at a card to read it. Click it for what it can do; right-click does the default; drag puts it anywhere.</div>', 344))
    keys = [('← ↑ → ↓', 'Walk the table'), ('Space', 'Default'), ('S', 'Summon'), ('E', 'Set'), ('A', 'Activate'), ('G', 'To GY'), ('B', 'Banish'),
            ('H', 'To hand'), ('D', 'Draw'), ('N', 'Next phase'), ('Shift N', 'End turn'), ('/', 'Command'), ('Ctrl Z', 'Undo'), ('Enter', 'Act on the focus')]
    ky = H - 24 - 24 * (len(keys) // 2) - 24
    out.append(line(M, ky - 24, 344, '<span class="label grow">Keys</span><span>Hide</span>'))
    for i, (k, v) in enumerate(keys):
        cx = M + (i % 2) * 176
        cy = ky + (i // 2) * 24
        out.append(line(cx, cy, 176, f'<span class="label" style="width:64px">{esc(k)}</span><span>{esc(v)}</span>'))
    # The log on the right: the duel's words, the other seat's in quiet, Ai's question at its foot.
    lx, lw = W - M - 344, 344
    out.append(line(lx, 96, lw, f'<span class="label grow">Log 23</span>{words(("Thinking", "m"), "Combos", gap=16)}'))
    log = [('label', 'This turn'), ('', 'Kai: 2 Normal, 2 Special (4 Summons)'), ('', 'Rival: 2 Normal, 1 Special (3 Summons)'),
           ('lock', 'Locked: Synchro Monsters only from the Extra Deck, until the end of the turn'), ('gap', ''), ('label', 'Turn 1'),
           ('', 'Main 1'), ('', 'Kai Normal Summons Labrynth Chandraglier to M3'), ('', 'Kai Normal Summons Mulcharmy Fuwalos to M2'),
           ('', 'Kai sets Welcome Labrynth in S/T 3'), ('', 'Kai Special Summons Chaos Angel from the Extra Deck to M4'),
           ('q', 'Rival sets Destructive Daruma Karma Cannon in S/T 3'), ('q', 'Rival Normal Summons Labrynth Stovie Torbie to M3'),
           ('q', 'Rival Normal Summons Absolute King Back Jack to M2'), ('q', 'Rival activates Absolute King Back Jack (Chain Link 1), targeting Mulcharmy Fuwalos'),
           ('', 'Kai: Wait — Absolute King Back Jack'), ('q', 'Rival loses 1500 LP (6500)'), ('m', 'Kai: Ash on that?'), ('q', 'Rival asks to go to the Battle Phase')]
    flow = []
    for kind, text in log:
        if kind == 'gap':
            flow.append('<div style="height:16px"></div>')
        elif kind == 'label':
            flow.append(f'<div class="label">{esc(text)}</div>')
        else:
            cls = 'q' if kind == 'q' else ('m' if kind == 'm' else '')
            flow.append(f'<div class="{cls}" style="margin-bottom:4px">{esc(text)}</div>')
    out.append(at(lx, 128, ''.join(flow), lw))
    out.append(at(lx, H - 24 - 96, '<div class="label">Rival asks to go to the Battle Phase</div>' + words(('Go on', 'm'), 'Not yet', gap=24), lw))
    out.append(line(lx, H - 24 - 24, lw, f'<span class="q grow">Say something to Ai</span>{words(("No response", "m"), "Respond")}'))
    page(name, theme, W, H, ''.join(out))


# -------------------------------------------------------------------------------------------------------------- Prep
def prep(theme, name='08-prep'):
    middle = ('<span class="title">Regional Qualifier</span><span style="width:24px"></span>'
              + words(('Plan', 'm'), ('Practice', 'q'), ('Drills', 'q'), ('Decklist', 'q'), ('The day', 'q'), gap=24))
    out = [bar(theme, '05', 'Prep', middle, words('New event…'))]
    # Module 1-2: the events. Modules 4-8: the event, as fields with labels above. Modules 9-15: what it means.
    out.append(at(COL(1), 72, '<div class="label">Events</div><div class="row" style="justify-content:space-between;width:224px"><span class="m">Regional Qualifier</span><span class="label">12 days</span></div>', 224))
    x2, w2 = COL(3) + 8, 584
    y = 72
    out.append(at(x2, y, '<div class="label">2026-12-19 · in 12 days · Tier 2 · 96 players · field: Studio Regional · deck: lab</div>', 700))
    y += 40

    def field(label, value, right=None, quiet=False):
        nonlocal y
        r = f'<span class="label q">{esc(right)}</span>' if right else ''
        out.append(line(x2, y, w2, f'<span class="label grow">{esc(label)}</span>{r}'))
        out.append(line(x2, y + 20, w2, value if not isinstance(value, str) or value.startswith('<') else f'<span class="{"q" if quiet else ""}">{esc(value)}</span>'))
        y += 56

    field('Event', 'Regional Qualifier')
    field('Date', '2026-12-19', 'in 12 days')
    field('Tier', words(('1 · Locals', 'q'), ('2 · Regional', 'm'), ('3 · YCS', 'q'), ('4 · Worlds', 'q')), 'Konami’s')
    field('Players', '96', 'expected')
    field('The field', 'Studio Regional…', 'a web on Format')
    field('The rest of the room', '<span>10% of the room, at 45% match win</span>', 'the share no deck of the web stands for')
    field('The clock', words(('Leave the clock out', 'm'), ('Count long matches as losses', 'q')), '§V.B: an unfinished match is a loss for both')
    field('Your deck', 'lab…')
    field('Decklist', words(('Paper', 'm'), ('Neuron', 'q'), ('Online', 'q')), 'required')
    field('Decklist due', '2026-12-17', 'as the organiser wrote it')
    field('Check-in', 'Saturday 9:00, closes 9:45')
    field('Notes', 'The venue, the prize support, who you are going with.', quiet=True)
    out.append(line(x2, y + 8, w2, '<span>Remove this event…</span><span style="width:16px"></span><span class="q">Its games stay in the log.</span>'))
    # What it means.
    x3, w3 = COL(9) - 8, W - M - (COL(9) - 8)
    y = 112
    out.append(at(x3, y, '<div class="label">Your odds at this event</div>', w3))
    out.append(at(x3, y + 16, '<span class="title">49%</span><span style="width:12px;display:inline-block"></span><span>30–67% · 11 games</span>', w3))
    y += 56
    for t, q in (('Top 8: 5% at this rate. 6–1 or better makes Top 8; some 5–2s make it on tie-breakers.', ''),
                 ('Practise next: 5 sided games going first against K9 Vanquish Soul.', ''),
                 ('10% of the room is decks the web does not hold, at 45%.', 'q'),
                 ('Rounds are read as independent at one rate: a planning number. Estimate', 'q')):
        out.append(at(x3, y, f'<div class="{q}">{esc(t)}</div>', w3)); y += 24
    y += 24
    out.append(at(x3, y, '<div class="label">Countdown</div>', w3)); y += 16
    for t, d, n in (('Settle the Main Deck', '2026-12-12', 'in 5 days'), ('Settle the Side Deck and its plans', '2026-12-16', 'in 9 days'),
                    ('Decklist due', '2026-12-17', 'in 10 days'), ('Print the decklist', '2026-12-17', 'in 10 days'), ('Regional Qualifier', '2026-12-19', 'in 12 days')):
        out.append(line(x3, y, w3, f'<span class="grow">{t}</span><span class="q" style="width:120px">{d}</span><span class="r" style="width:96px">{n}</span>')); y += 24
    y += 24
    out.append(at(x3, y, '<div class="label">What the policy means for it</div><div class="m">7 rounds of Swiss, then Top 8.</div>', w3)); y += 40
    for t in ('Matches are best of three; the loser of a duel decides who goes first in the next.', 'At 50 minutes the match is over: if no one has won two duels, both take a loss.',
              'Siding is card for card between duels, in view of your opponent, in under 3 minutes.', 'No notes may be read during a match — not even a siding plan.',
              'From Tier 2, sleeves are required, identical across Main and Side Deck.'):
        out.append(at(x3, y, f'<div>{esc(t)}</div>', w3)); y += 24
    out.append(at(x3, y, '<div class="label q">KDE-US Tournament Policy v2.5. The event’s own documents outrank it.</div>', w3)); y += 40
    out.append(at(x3, y, '<div class="label">Ready to register</div>', w3)); y += 16
    for k, t, why in (('Not yet', 'The deck is not legal', 'Number 60: Dugares the Timeless is Forbidden, the deck has 1.'), ('Done', 'Every plan is card for card', None),
                      ('Done', 'Every plan names cards the deck holds', None), ('To do', 'A decklist is required', 'Tier 2: hand it in before the deadline; it cannot change after.')):
        out.append(line(x3, y, w3, f'<span class="label" style="width:72px">{k}</span><span class="{"m" if k == "Not yet" else ""}">{t}</span>')); y += 24
        if why:
            out.append(line(x3 + 72, y - 4, w3 - 72, f'<span class="q">{esc(why)}</span>')); y += 20
    page(name, theme, W, H, ''.join(out))


# ------------------------------------------------------------------------------------------------------------- phone
PW, PH = 412, 915
PM = 16


def phone_builder(theme, name='09-phone-builder'):
    pw = PW - 2 * PM
    out = [line(PM, 8, pw, f'<span class="title grow">lab</span>{words("Undo", ("Redo", "q"), gap=16)}<span style="width:44px"></span>{words("More")}'),
           ai_face(PW - PM - 76, 10, 28, theme),
           line(PM, 36, pw, '<span class="label">1 issue · TCG →</span>'),
           line(PM, 64, pw, f'<span class="grow">{words(("Groups", "m"), ("Foil", "m"), ("Extra", "m"), ("Side", "m"), gap=16)}</span>{words("Fitted…")}')]
    # The deck in its groups (Fitted), the marks redrawn quietly (NEUE-UI §12).
    out.append(deck_area(theme, outlines='neue', x0=PM + 2, top=88, cw=34, extra_side=False, width=pw, lens_row=False))
    y = 88 + 16 + 8 + 6 * 34 * 1185 / 813 + 24 + 16 + 24
    sw = pw / 15
    for row, ids in enumerate((DECK['deck']['extra'], DECK['deck']['side'])):
        for i, cid in enumerate(ids):
            out.append(card(round(PM + i * sw, 1), round(y, 1), round(sw, 1), cid))
        y += sw * 1185 / 813 + 16
    y += 16
    # The dock: Cards and Groups, the Groups tab open.
    out.append(line(PM, y, pw, words(('Cards', 'q'), ('Groups 4', 'm'), gap=24)))
    y += 40
    out.append(groups_panel(theme, x=PM, w=pw, top=y, hovered=None))
    # The tab bar: numerals over words, on a ground of paper; the page you are on in Medium.
    out.append(f'<div class="ground" style="left:0;top:{PH-56}px;width:{PW}px;height:56px"></div>')
    tabs = [('01', 'Builder'), ('02', 'Decks'), ('03', 'Siding'), ('04', 'Format'), ('05', 'Prep'), ('09', 'Shootout'), ('&nbsp;', 'Settings')]
    tw = pw / len(tabs)
    for k, (n, t) in enumerate(tabs):
        c = 'm' if t == 'Builder' else 'q'
        out.append(at(PM + k * tw, PH - 52, f'<div class="label" style="width:{tw}px;text-align:center">{n}</div><div class="{c}" style="width:{tw}px;text-align:center;font-size:12px;line-height:16px">{t}</div>'))
    page(name, theme, PW, PH, ''.join(out))


def phone_decks(theme, name='10-phone-decks'):
    out = [line(PM, 12, PW - 2 * PM, f'<span class="title grow">Decks</span>{words("New…", "More")}'),
           line(PM, 56, PW - 2 * PM, '<span class="q">Find a deck, or a card in one</span>')]
    y = 104
    for i, (dn, covers, tags, counts, when, default) in enumerate(DECKS[:10]):
        sq = ''.join(square(c, 48, 'margin-right:4px') for c in covers[:2])
        out.append(at(PM, y, f'<span class="row">{sq}</span>'))
        out.append(at(PM + 112, y, f'<div class="{"m" if default else ""}">{esc(dn)}</div><div class="label q nowrap">{esc(tags)}</div>', PW - 2 * PM - 112 - 80))
        out.append(at(PW - PM - 80, y, f'<div class="r label" style="width:80px;line-height:20px">{when}</div>'))
        y += 72
    out.append(f'<div class="ground" style="left:0;top:{PH-56}px;width:{PW}px;height:56px"></div>')
    tabs = [('01', 'Builder'), ('02', 'Decks'), ('03', 'Siding'), ('04', 'Format'), ('05', 'Prep'), ('09', 'Shootout'), ('&nbsp;', 'Settings')]
    tw = (PW - 2 * PM) / len(tabs)
    for k, (n, t) in enumerate(tabs):
        c = 'm' if t == 'Decks' else 'q'
        out.append(at(PM + k * tw, PH - 52, f'<div class="label" style="width:{tw}px;text-align:center">{n}</div><div class="{c}" style="width:{tw}px;text-align:center;font-size:12px;line-height:16px">{t}</div>'))
    page(name, theme, PW, PH, ''.join(out))


# ------------------------------------------------------------------------------------------------------- the choices
def choices_selection(theme='light'):
    """Two honest ways to say which of a few is chosen: weight and tone (A), or only the chosen shown (B)."""
    w, h = 1200, 520
    out = [at(48, 32, '<div class="label">Selection — two ways</div><div class="title">Which of a few is chosen</div>', 1100)]
    y = 128
    rows = [('Arrangement', ['As is', 'Fitted', 'Separate'], 'Fitted'), ('Region', ['TCG', 'OCG', 'Genesys'], 'TCG'),
            ('Foil', ['Holographic', 'Classic', 'Off'], 'Holographic'), ('Lens', ['Deck', 'Archetype', 'Type', 'Copies', 'Legality'], 'Type')]
    out.append(at(48, y - 32, '<div class="label">A · Weight and tone (recommended for up to five)</div>', 520))
    out.append(at(648, y - 32, '<div class="label">B · The chosen alone, the rest one press away</div>', 520))
    for k, opts, ch in rows:
        out.append(line(48, y, 560, f'<span class="label" style="width:120px">{k}</span>' + words(*[(o, 'm') if o == ch else (o, 'q') for o in opts], gap=16)))
        out.append(line(648, y, 520, f'<span class="label" style="width:120px">{k}</span><span>{ch}…</span>'))
        y += 48
    out.append(at(48, y + 16, '<div style="width:520px">Every option stays in view and in its place; the chosen one is Medium in ink, the rest Regular and quiet. '
                            'Costs width; never a press. The cursor frames each; the screen reader hears “selected”.</div>', 520))
    out.append(at(648, y + 16, '<div style="width:520px">The row shows the choice as a value; a press opens the rest as a menu (§6.8). '
                             'Costs a press; saves width. Right for six or more, and for the phone’s narrow rows.</div>', 520))
    page('20-selection', theme, w, h, ''.join(out))


def tri(x, y, mode='solid', over_card=False, size=16, rotate=-20, theme='light'):
    """The cursor's triangle, its tip the hotspot at (x, y): solid in difference, or over a card in paper with an ink edge."""
    w = size * 11 / 16
    if over_card:
        fill, stroke, blend = '#fff', '#000', 'normal'
    else:
        fill, stroke, blend = '#fff', 'none', 'difference'
    if mode == 'hollow':
        fill, stroke = 'none', ('#fff' if not over_card else '#000')
    op = '0.5' if mode == 'half' else '1'
    sw = 1.5 if mode == 'hollow' else 1
    pad = 4
    return (f'<svg class="abs" style="left:{x - w / 2 - pad}px;top:{y - pad}px;mix-blend-mode:{blend};opacity:{op};overflow:visible" width="{w + 2 * pad}" height="{size + 2 * pad}">'
            f'<g transform="translate({pad},{pad}) rotate({rotate} {w / 2} 0)"><polygon points="{w / 2},0 {w},{size} 0,{size}" fill="{fill}" stroke="{stroke}" stroke-width="{sw}" stroke-linejoin="round"/></g></svg>')


def caption(x, y, text, cls='', over_card=False):
    style = 'color:#fff;text-shadow:1px 0 #000,-1px 0 #000,0 1px #000,0 -1px #000,1px 1px #000,-1px -1px #000,1px -1px #000,-1px 1px #000;' if over_card else ''
    return at(x, y, f'<span class="label nowrap {cls}" style="{style}">{esc(text)}</span>')


def cursor_board(theme):
    """The new cursor (NEUE-UI §8): a triangle with a bare caption, every state, in Light and Dark."""
    w, h = 1920, 820
    out = [at(48, 32, '<div class="label">The cursor</div><div class="title">A triangle, its caption bare type</div>', 1400)]
    cells = []
    cw_, ch_ = 352, 300

    def cell(i, title, body):
        cx = 48 + (i % 5) * (cw_ + 24)
        cy = 128 + (i // 5) * (ch_ + 40)
        cells.append(at(cx, cy, f'<div class="label">{esc(title)}</div>', cw_))
        cells.append(body(cx, cy + 40))

    def rest(x, y):
        return line(x, y + 40, 330, '<span class="q">Point at a card to read it.</span>') + tri(x + 160, y + 120, theme=theme)

    def over(x, y):
        return line(x, y + 40, 330, words('Import…', 'Export…', 'Picture…')) + tri(x + 104, y + 54, theme=theme) + caption(x + 116, y + 66, 'Export the deck · Ctrl E')

    def pressed(x, y):
        return line(x, y + 40, 330, words('Import…', 'Export…', 'Picture…')) + tri(x + 104, y + 54, 'hollow', theme=theme) + caption(x + 116, y + 66, 'Export the deck · Ctrl E')

    def disabled(x, y):
        return line(x, y + 40, 330, words('Undo', ('Redo', 'q'), 'History')) + tri(x + 70, y + 54, 'half', theme=theme) + caption(x + 82, y + 66, 'Nothing to redo', 'q')

    def carrying(x, y):
        s_ = ''.join(card(x + i * 52, y + 20, 52, cid) for i, cid in enumerate([ARIAS, ARIAS, CHANDRA, STOVIE, LADY, WELCOME]))
        s_ += card(x + 120, y + 120, 60, LOVELY, extra='transform:rotate(-6deg) scale(1.07);z-index:3;')
        return s_ + caption(x + 190, y + 150, 'Into the Side Deck')

    def text(x, y):
        caret = (f'<div class="abs" style="left:{x + 150}px;top:{y + 42}px;width:1.5px;height:20px;background:#fff;mix-blend-mode:difference"></div>'
                 + tri(x + 150.75, y + 36, size=7, rotate=0, theme=theme))
        return line(x, y + 40, 330, '<span class="label">Search</span>') + line(x, y + 58, 330, '<span class="q">Search 14,709 cards</span>') + caret + caption(x + 162, y + 76, 'Edit')

    def resize(x, y):
        s_ = ''.join(card(x + i * 46, y + 20 + r * 67, 46, cid) for r in range(3) for i, cid in enumerate([ARIAS, BACKJACK, ARIANNA][:3]))
        s_ += ''.join(card(x + 190 + i * 46, y + 20 + r * 67, 46, cid) for r in range(3) for i, cid in enumerate([CHANDRA, STOVIE, LADY]))
        s_ += tri(x + 168, y + 120, size=12, rotate=-90, theme=theme) + tri(x + 176, y + 120, size=12, rotate=90, theme=theme)
        return s_ + caption(x + 128, y + 236, 'Pool · 3 modules')

    def busy(x, y):
        return line(x, y + 40, 330, '<span class="label">Art</span><span style="width:8px"></span><span>13,880 of 14,709</span>') + tri(x + 160, y + 120, theme=theme) + caption(x + 172, y + 132, 'Working 48%')

    def on_card(x, y):
        return card(x, y + 10, 180, LADY, kind='full') + tri(x + 90, y + 120, over_card=True) + caption(x + 102, y + 132, 'Open it large · Hold', over_card=True)

    def focus(x, y):
        rows_ = [('Auto save', words(('On', 'm'), ('Off', 'q'))), ('Groups out', words(('As is', 'q'), ('Fitted', 'm'), ('Separate', 'q'))), ('Screenshot', words(('Picture', 'm'), ('List', 'q')))]
        s_ = ''.join(line(x + 24, y + 20 + i * 32, 330, f'<span style="width:110px">{t}</span>{v}') for i, (t, v) in enumerate(rows_))
        # The keys' place: a small triangle in the margin, pointing at the control.
        return s_ + tri(x + 12, y + 32 + 32, size=8, rotate=90, theme=theme)

    states = [('At rest', rest), ('Over a target', over), ('Pressed', pressed), ('Disabled, and why', disabled), ('Busy', busy),
              ('Over a card', on_card), ('Carrying a card', carrying), ('Over text', text), ('Resizing a pane', resize), ('Focus: the keys’ place', focus)]
    for i, (t, f) in enumerate(states):
        cell(i, t, f)
    out.extend(cells)
    page('21-cursor', theme, w, h, ''.join(out))


def play_marks(theme):
    """kai: the rule is for chrome; marks on cards and play surfaces stay, redrawn to sit quietly (NEUE-UI §12)."""
    global selected_mode
    w, h = 1920, 1500
    out = [at(48, 32, '<div class="label">Marks on cards and play surfaces</div><div class="title">Master UI today, and redrawn for Neue UI</div>', 1400)]
    for k, (t, mode, sel) in enumerate((('Master UI: 5 px outline, micro-caps tab, the selected card framed in paper and ink', 'master', 'frame'),
                                        ('Neue UI: 3 px outline, the tab in Label, the selected card a single 2 px ink line', 'neue', 'line'))):
        x0 = 48 + k * 936
        selected_mode = sel
        out.append(at(x0, 112, f'<div class="label">{esc(t)}</div>', 900))
        out.append(deck_area(theme, selected=(0, 12), outlines=mode, x0=x0, top=136, cw=56, extra_side=False, width=880))
    # The duel's zones.
    y = 820
    out.append(at(48, y, '<div class="label">The duel’s zones</div>', 600))
    cw = 80
    chh = round(cw * 1185 / 813)
    for k, mode in enumerate(('master', 'neue')):
        x0 = 48 + k * 936
        out.append(at(x0, y + 28, f'<div class="label">{"Master UI: ink outlines, names in micro caps, a mono plate" if mode == "master" else "Neue UI: quiet 1 px outlines, names in Label, the plate in Text Medium"}</div>'))
        for i in range(5):
            x = x0 + i * (cw + 12)
            for r in range(2):
                yy = y + 60 + r * (chh + 12)
                col = 'var(--ink)' if mode == 'master' else 'var(--quiet)'
                op = 'opacity:.45;' if mode == 'master' else ''
                out.append(f'<div class="abs" style="left:{x}px;top:{yy}px;width:{cw}px;height:{chh}px;outline:1px solid {col};outline-offset:-1px;{op}"></div>')
        lab = '<span style="font-family:Inter;font-size:10px;letter-spacing:.08em;text-transform:uppercase;opacity:.7">Banished</span>' if mode == 'master' else '<span class="label q">Banished</span>'
        out.append(at(x0 + 4 * (cw + 12), y + 60 + chh / 2 - 8, f'<div style="width:{cw}px;text-align:center">{lab}</div>'))
        out.append(card(x0 + 2 * (cw + 12), y + 60, cw, STOVIE, kind='full'))
        out.append(card(x0 + 2 * (cw + 12), y + 60 + chh + 12, cw, CHANDRA, kind='full'))
        plate = ('font-family:monospace;font-size:11px;background:#000;color:#fff;line-height:18px' if mode == 'master'
                 else 'font-size:14px;font-weight:500;background:rgba(0,0,0,.72);color:#fff;line-height:20px')
        for r, v in ((0, '0 / 2000'), (1, '1500 / 0')):
            out.append(at(x0 + 2 * (cw + 12), y + 60 + r * (chh + 12) + chh - 20, f'<div style="width:{cw}px;text-align:center;{plate}">{v}</div>'))
    # Ai World's windows.
    y = 1150
    out.append(at(48, y, '<div class="label">Ai World’s windows</div>', 600))
    for k, mode in enumerate(('master', 'neue')):
        x0 = 48 + k * 936
        out.append(at(x0, y + 28, f'<div class="label">{"Master UI: an ink title bar in micro caps, a 3 dp keep-out band" if mode == "master" else "Neue UI: the ink title bar kept, its title in Label, a 1 dp ink edge"}</div>'))
        for j, (dx, dy, tt) in enumerate(((0, 0, 'Files'), (240, 70, 'Terminal'))):
            wx, wy = x0 + dx, y + 64 + dy
            edge = 'box-shadow:0 0 0 3px var(--paper),0 0 0 4px var(--ink);' if mode == 'master' else 'outline:1px solid var(--ink);'
            out.append(f'<div class="abs" style="left:{wx}px;top:{wy}px;width:400px;height:200px;background:var(--paper);{edge}"></div>')
            title = (f'<span style="font-family:Inter;font-size:10px;letter-spacing:.08em;text-transform:uppercase">{tt}</span>' if mode == 'master'
                     else f'<span class="label">{tt}</span>')
            out.append(f'<div class="abs" style="left:{wx}px;top:{wy}px;width:400px;height:24px;background:var(--ink);color:var(--paper);padding-left:8px;line-height:24px;display:flex;align-items:center">{title}<span class="grow"></span><span class="label" style="padding-right:8px">×</span></div>')
            body = '<div>notes.md</div><div>study.js</div><div>field.csv</div>' if tt == 'Files' else '<div>$ run study.js</div><div class="q">Read 1,204 hands</div>'
            out.append(at(wx + 8, wy + 32, body, 380))
    page('22-play-marks', theme, w, h, ''.join(out))


# Chessy's moods (core Expression), each worn as an emoticon every glyph of which JetBrains Mono carries (NEUE-UI §15).
CHESSY_MOODS = [
    ('Idle', '(=^·ω·^=)'), ('Listening', '(=^°ω°^=)'), ('Thinking', '(=^-ω·^=)'), ('Working', '(=^•ω•^=)>'),
    ('Reading', '(=^·ω·^=)_'), ('Speaking', '(=^·o·^=)'), ('Found', '(=^°ω°^=)!'), ('Done', '(=^‿^=)'),
    ('Waiting', '(=^·ω·^=)~'), ('Oops', '(=^×ω×^=)'), ('Surprised', '(=^ºoº^=)!?'), ('Wink', '(=^·ω-^=)'),
    ('Sad', '(=^;ω;^=)'), ('Sleeping', '(=^-ω-^=)zZ'), ('Waking', '(=^·ω·^=)?'), ('Delighted', '(=^˘ω˘^=)'),
    ('Love', '(=^˘ω˘^=)<3'), ('Shy', '(=^/ω\\^=)'), ('Angry', '(=^`ω´^=)'), ('Crying', '(=^TωT^=)'),
]

CHESSY_TREATMENTS = [
    ('A · Bare', lambda mood, caret: f'chessy {mood}'),
    ('B · Bare, a block caret', lambda mood, caret: f'chessy {mood}' + ('█' if caret else ' ')),
    ('C · A prompt', lambda mood, caret: f'chessy:~$ {mood}'),
    ('D · A prompt, a block caret', lambda mood, caret: f'chessy:~$ {mood}' + ('█' if caret else ' ')),
]


def chessy_board(theme):
    """kai, 2026-12-07: her name and logo go; `chessy`, lower case, with a Japanese emoticon, terminal style."""
    w, h = 1920, 1280
    out = [at(48, 32, '<div class="label">Chessy in Neue UI</div><div class="title">chessy, lower case, an emoticon, set like a terminal</div>', 1500)]
    mood = CHESSY_MOODS[0][1]
    heads = ['In the bar (desk)', 'The panel’s head', 'A reply’s byline', 'The phone’s bar']
    xs = [48, 520, 1000, 1440]
    for i, t in enumerate(heads):
        out.append(at(xs[i], 112, f'<div class="label">{t}</div>', 420))
    for r, (name, f) in enumerate(CHESSY_TREATMENTS):
        y = 192 + r * 120
        out.append(at(48, y - 28, f'<div class="label q">{esc(name)}</div>', 400))
        line_ = esc(f(mood, True))
        # the bar: the words right-aligned among the bar's actions
        out.append(line(xs[0], y, 440, f'{words(("Auto save", "m"), ("Saved", "q"), gap=16)}<span style="width:20px"></span><span class="term">{line_}</span>'))
        # the panel's head
        out.append(line(xs[1], y, 440, f'<span class="term grow">{line_}</span>{words(("40k", "label"), "Crew", "More…", gap=12)}'))
        # a reply's byline, at the label's size, then the reply
        out.append(at(xs[2], y, f'<div class="term" style="font-size:12px;line-height:16px;font-weight:500">{line_}</div><div>Your engine is tight — the flex slots are the problem.</div>', 400))
        # the phone's bar
        out.append(line(xs[3], y, 412 - 32, f'<span class="title grow">lab</span><span class="term" style="margin-right:16px">{esc(f(mood, True).replace("chessy:~$ ", "~$ "))}</span>{words("More")}'))
    # The moods.
    y = 192 + 4 * 120 + 24
    out.append(at(48, y, '<div class="label">The emoticon follows her mood — her twenty, worn on the line (every glyph JetBrains Mono’s)</div>', 1500))
    y += 32
    for i, (m, e) in enumerate(CHESSY_MOODS):
        col, row = i % 5, i // 5
        out.append(line(48 + col * 360, y + row * 32, 340, f'<span class="label" style="width:96px">{m}</span><span class="term">chessy {esc(e)}</span>'))
    y += 4 * 32 + 40
    out.append(at(48, y, '<div class="label">Still, and moving</div>', 1500))
    y += 28
    out.append(line(48, y, 900, '<span class="label" style="width:200px">Still (recommended)</span><span class="term">chessy:~$ (=^·ω·^=)█</span><span style="width:24px"></span><span class="q">the caret drawn, never blinking</span>'))
    out.append(line(48, y + 32, 1400, '<span class="label" style="width:200px">Blinking</span><span class="term nowrap">chessy:~$ (=^·ω·^=)█</span><span style="width:24px"></span><span class="term nowrap">chessy:~$ (=^·ω·^=)</span><span style="width:24px"></span><span class="q nowrap">on 530 ms, off 530 ms, while awake (Ambient), still at rest</span>'))
    out.append(line(48, y + 64, 900, '<span class="label" style="width:200px">Glitch on a mood change</span><span class="term">chessy:~$ (=^·ω·^=)</span><span style="width:16px"></span><span class="term">→</span><span style="width:16px"></span><span class="term">c#e$sy:~$ (=^°ω°^=)!</span><span style="width:16px"></span><span class="term">→</span><span style="width:16px"></span><span class="term">chessy:~$ (=^°ω°^=)!</span>'))
    out.append(at(48, y + 120, '<div style="width:1800px">Recommendation: <span class="m">D, still</span>, the emoticon following her mood. The prompt says “hacker” before a word is read, the block caret says “at a terminal”, and the mood is the one moving part — it changes only when her mood does, a frame each time. A blinking caret is ambient motion: it waits on <span class="term">Ambient</span> and keeps PERFORMANCE.md §1’s budget (two steps a second).</div>', 1800))
    page('24-chessy', theme, w, h, ''.join(out))


def choices_menu(theme='light'):
    menu(theme, name='23-menu-veil', mode='veil')


def specimen(theme):
    w, h = 1440, 1400
    out = [at(48, 40, '<div class="label">Neue UI</div><div class="title">What every screen holds to</div>', 900)]
    y = 136
    out.append(at(48, y, '<div class="label">Three sizes, two weights, one family: Instrument Sans</div>', 900))
    y += 32
    samples = [('20 / 28 Regular', 'title', 'A page’s subject, a dialog’s title, one figure: 8000'),
               ('14 / 20 Regular', '', 'Everything you read, and every action: Import…  Export…  Picture…'),
               ('14 / 20 Medium', 'm', 'What is chosen, on, or the one to press: Fitted   Auto save   Save'),
               ('12 / 16 Medium', 'label', 'Labels above what they name, keys, a column’s head: 150 of 14,709 · Ctrl K'),
               ('Quiet', 'q', 'What is off, not chosen, disabled, or a placeholder: Search 14,709 cards')]
    for k, c, t in samples:
        out.append(at(48, y, f'<div class="label">{k}</div>', 200))
        out.append(at(288, y - (6 if c == 'title' else 0), f'<div class="{c}">{esc(t)}</div>', 1100))
        y += 56
    y += 24
    out.append(at(48, y, '<div class="label">Two fills, one quiet step, one veil</div>', 900))
    y += 32
    for k, lt, dk in (('Paper', '#FFFFFF', '#000000'), ('Ink', '#000000', '#FFFFFF'), ('Quiet', 'ink at 62% · 6.2:1', 'ink at 62% · 7.8:1'), ('Veil', 'paper at 88%', 'paper at 88%')):
        out.append(line(48, y, 1200, f'<span class="m" style="width:240px">{k}</span><span style="width:360px">Light  {lt}</span><span>Dark  {dk}</span>'))
        y += 24
    y += 48
    out.append(at(48, y, '<div class="label">The grid: units of 4, lines of 24, modules of 104 with gutters of 16 (the guide’s desk)</div>', 1200))
    y += 32
    for i in range(10):
        out.append(f'<div class="abs" style="left:{48 + i*120}px;top:{y}px;width:104px;height:48px;background:var(--sel)"></div>')
        out.append(at(48 + i * 120 + 4, y + 52, f'<div class="label">{i+1}</div>'))
    y += 96
    out.append(at(48, y, '<div style="width:1200px">The grid is never drawn in the app; it is shown here, in the specimen’s one grey, so it can be seen. Words start on a module’s edge; '
                         'what names a block stands in the module before them; numbers compared down a column stand right on its edge.</div>', 1200))
    y += 96
    out.append(at(48, y, '<div class="label">Every purpose without a box or a line</div>', 900))
    y += 32
    rules = [('Pressable', 'A verb, in words; “…” when it asks before it acts, “→” when it goes somewhere. The cursor’s caption says what it does.'),
             ('Primary', 'Medium, last on its line: Cancel   Add the opponent'),
             ('Chosen, on', 'Medium in ink; the rest Regular and quiet: As is  Fitted  Separate'),
             ('Disabled', 'Quiet, and the cursor’s caption says why: Redo'),
             ('Focus', 'A small triangle in the margin, pointing at the control the keys are on'),
             ('Error', 'The label says it: Name · needed'),
             ('Busy', 'Words and a figure: Art 13,880 of 14,709 · Working 12 s'),
             ('Over the page', 'On paper: a menu on a ground of paper, a dialog over a veil'),
             ('Scroll', 'The range in the label: 1–48 of 150'),
             ('Separate', 'Space: a line between items, two between blocks, two gutters between panes')]
    for k, t in rules:
        out.append(line(48, y, 1300, f'<span class="label" style="width:240px">{k}</span><span>{esc(t)}</span>'))
        y += 32
    page('00-specimen', theme, w, h, ''.join(out))


def main():
    for theme in ('light', 'dark'):
        builder(theme)
        decks(theme)
        settings(theme)
        dialog(theme)
        menu(theme)
        palette(theme)
        ai(theme)
        duel(theme)
        prep(theme)
        phone_builder(theme)
        phone_decks(theme)
        specimen(theme)
        cursor_board(theme)
        play_marks(theme)
        chessy_board(theme)
    choices_selection()
    choices_menu()
    print('wrote', len(os.listdir(OUT)), 'pages into', OUT)


if __name__ == '__main__':
    main()

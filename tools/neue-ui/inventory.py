#!/usr/bin/env python3
"""Count what Neue's chrome draws, by file, in the law test's scanning style.

    python3 tools/neue-ui/inventory.py            # the markdown table (docs/neue-ui/INVENTORY.md §3)
    python3 tools/neue-ui/inventory.py --totals   # totals by kind

Reads app/neue/src, app/table/src and app/guest/src (tests excluded), as MasterUiLawTest does. A file is "content"
when it draws something the system treats as content, not chrome (cards, foil, group markers, Ai's face, Chessy,
slides, the World's paint, zen's shadows, dice): those keep drawing under Neue UI.
"""
import collections, json, os, re, sys

ROOT = os.path.join(os.path.dirname(__file__), '..', '..', 'app')
SOURCES = ['neue/src', 'table/src', 'guest/src']

KINDS = [  # (key, column head, pattern)
    ('border', 'border', r'\.border\(|\bBorderStroke\('),
    ('fill', 'fill', r'\.background\('),
    ('rect', 'rect', r'\bdrawRect\(|\bdrawOutline\('),
    ('line', 'line', r'\bdrawLine\('),
    ('rule', 'rule', r'\bHRule\('),
    ('vrule', 'vrule', r'\bVRule\('),
    ('icon', 'icon', r'\bMuIcon\(|\bIcons\.[A-Z]\w*'),
    ('iconbtn', 'iconbtn', r'\bIconButton\('),
    ('invert', 'invert', r'\bInverted\('),
    ('badge', 'badge', r'\bBadge\('),
    ('kbd', 'kbd', r'\bKbd\('),
    ('progress', 'progress', r'\bProgress\('),
    ('meter', 'meter', r'\bMeter\('),
    ('hatch', 'hatch', r'\bHatch\(|\bdrawHatch\('),
    ('breathe', 'breathe', r'\bBreathe\('),
    ('scroll', 'scroll', r'Scrollbar\('),
]
TONES = [('ink12', r'\.ink12\b'), ('ink06', r'\.ink06\b')]
CONTENT = re.compile(r'(/cards/|Foil|Holo|GroupMarkers|AiAvatar|/chessy/|Chessy|Takeover|Gift|SlidePaint|SlideColors|'
                     r'WorldPaint|GuideInk|/zen/|PetToys|/dice/|Dice|CardBack|IconPaint|DeskAvatar)')


def scan():
    per = {}
    for src in SOURCES:
        for dp, _, files in os.walk(os.path.join(ROOT, src)):
            if 'Test' in dp or '/test' in dp:
                continue
            for f in files:
                if not f.endswith('.kt'):
                    continue
                path = os.path.join(dp, f)
                text = open(path, encoding='utf-8').read()
                counts = {k: len(re.findall(p, text)) for k, _, p in KINDS}
                counts.update({k: len(re.findall(p, text)) for k, p in TONES})
                if any(counts.values()):
                    rel = os.path.relpath(path, ROOT)
                    per[rel] = counts
    return per


def main():
    per = scan()
    if '--totals' in sys.argv:
        tot = collections.Counter()
        for c in per.values():
            tot.update(c)
        print(json.dumps(dict(tot), indent=1))
        return
    rows = []
    for rel, c in per.items():
        marks = sum(c[k] for k, _, _ in KINDS)
        short = re.sub(r'^.*?/kotlin/com/kaiharimoto/', '', rel)
        where = rel.split('/')[0] + ':' + rel.split('/')[2]
        rows.append((marks, short, where, c, bool(CONTENT.search(rel))))
    rows.sort(key=lambda r: (r[4], -r[0], r[1]))
    heads = [h for _, h, _ in KINDS] + [k for k, _ in TONES]
    print('| file | source set | ' + ' | '.join(heads) + ' | marks |')
    print('|' + '---|' * (len(heads) + 3))
    for marks, short, where, c, content in rows:
        name = f'`{short}`' + (' *(content)*' if content else '')
        cells = [str(c[k]) if c[k] else '' for k, _, _ in KINDS] + [str(c[k]) if c[k] else '' for k, _ in TONES]
        print(f'| {name} | {where} | ' + ' | '.join(cells) + f' | {marks} |')
    chrome = [r for r in rows if not r[4]]
    content = [r for r in rows if r[4]]
    print(f'\n{len(rows)} files: {len(chrome)} chrome ({sum(r[0] for r in chrome)} marks), '
          f'{len(content)} content ({sum(r[0] for r in content)} marks).')


if __name__ == '__main__':
    main()

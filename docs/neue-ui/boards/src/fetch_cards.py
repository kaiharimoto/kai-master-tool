#!/usr/bin/env python3
"""Fetch the card art the boards draw (lab.ydkx and a few covers) from YGOPRODeck into cards/ (not committed)."""
import json, os, shutil, time, urllib.parse, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.join(HERE, '..', '..', '..', '..')
CARDS = os.path.join(HERE, 'cards')
HEAD = {'User-Agent': 'neue-ui-boards/1.0'}
COVERS = ['Fiendsmith Engraver', 'Snake-Eye Ash', 'Yubel', 'Mitsurugi no Mikoto, Saji', 'Maliss <P> Dormouse', 'Ryzeal Detonator',
          'K9-17 Izuna', 'Ash Blossom & Joyous Spring', 'Nibiru, the Primal Being', 'Infinite Impermanence', 'Kashtira Fenrir', 'Tearlaments Kitkallos',
          'Diabellstar the Black Witch', 'Fire King Avatar Arvata', 'Primite Lordly Lode', 'Dracotail Faimena', 'Azamina Mu Rcielago']


def get(url):
    return urllib.request.urlopen(urllib.request.Request(url, headers=HEAD)).read()


def pictures(cid):
    for kind, sub in (('cards_small', 'small'), ('cards', 'full'), ('cards_cropped', 'crop')):
        os.makedirs(os.path.join(CARDS, sub), exist_ok=True)
        path = os.path.join(CARDS, sub, f'{cid}.jpg')
        if not os.path.exists(path):
            open(path, 'wb').write(get(f'https://images.ygoprodeck.com/images/{kind}/{cid}.jpg'))
            time.sleep(0.06)  # YGOPRODeck's limit is 20 a second


def main():
    os.makedirs(CARDS, exist_ok=True)
    text = open(os.path.join(REPO, 'lab.ydkx')).read().split('#ydkx-extended')[0]
    deck, section = {'main': [], 'extra': [], 'side': []}, None
    for raw in text.split('\n'):
        s = raw.strip()
        section = {'#main': 'main', '#extra': 'extra', '!side': 'side'}.get(s, section)
        if s.isdigit() and section:
            deck[section].append(s)
    ids = sorted(set(sum(deck.values(), [])))
    data = json.loads(get('https://db.ygoprodeck.com/api/v7/cardinfo.php?id=' + ','.join(ids)))['data']
    info = {}
    for c in data:
        v = {k: c.get(k) for k in ('name', 'type', 'atk', 'def', 'level', 'desc', 'race')}
        v['attr'] = c.get('attribute')
        for im in c['card_images']:
            info[str(im['id'])] = v
    json.dump({'deck': deck, 'info': info}, open(os.path.join(CARDS, 'deck.json'), 'w'), indent=1)
    extra = {}
    for name in COVERS:
        c = json.loads(get('https://db.ygoprodeck.com/api/v7/cardinfo.php?fname=' + urllib.parse.quote(name)))['data'][0]
        extra[name] = (str(c['card_images'][0]['id']), c['name'])
    json.dump(extra, open(os.path.join(CARDS, 'extra.json'), 'w'), indent=1)
    for cid in ids + [v[0] for v in extra.values()]:
        pictures(cid)
    shutil.copy(os.path.join(REPO, 'app/table/src/commonMain/composeResources/drawable/card_back.png'), os.path.join(CARDS, 'back.png'))


if __name__ == '__main__':
    main()

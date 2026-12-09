#!/usr/bin/env python3
"""Put each screen beside itself in Master UI: <name>.png = Master UI | Neue Light | Neue Dark, at 1x with words under.

    python3 compare.py <folder of Master UI shots>

The Master UI shots are the studio's (tools/shoot.sh) at 1920 x 1080 for the desk and 1080 x 2400 for the phone; a
screen with no shot is put beside its two looks alone.
"""
import os, sys
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
BOARDS = os.path.join(HERE, '..')
FONT = os.path.join(HERE, '..', '..', '..', '..', 'app/table/src/commonMain/composeResources/font/guide_instrumentsans_medium.ttf')
PAIRS = {  # board -> Master UI shot
    '01-builder': ('builder.png', ''), '02-decks': ('decks.png', ''), '03-settings': ('settings.png', ''),
    '04-dialog': ('quick.png', ' (another dialog: Ai · settings)'), '05-menu': ('none.png', ''), '11-palette': ('palette.png', ''),
    '06-ai': ('ai.png', ''), '07-duel': ('duel.png', ''), '08-prep': ('prep-demo.png', ''),
    '09-phone-builder': ('phone-builder.png', ''), '10-phone-decks': ('phone-decks.png', ''),
}


def main():
    shots = sys.argv[1]
    font = ImageFont.truetype(FONT, 24)
    for board, (shot, note) in PAIRS.items():
        light = Image.open(os.path.join(BOARDS, f'{board}-light.png')).convert('RGB')
        w, h = light.width // 2, light.height // 2
        panels = []
        mu = os.path.join(shots, shot)
        if os.path.exists(mu):
            panels.append(('Master UI, today' + note, Image.open(mu).convert('RGB').resize((w, h), Image.LANCZOS)))
        panels.append(('Neue UI · Light', light.resize((w, h), Image.LANCZOS)))
        panels.append(('Neue UI · Dark', Image.open(os.path.join(BOARDS, f'{board}-dark.png')).convert('RGB').resize((w, h), Image.LANCZOS)))
        gap, head = 48, 64
        out = Image.new('RGB', (len(panels) * w + (len(panels) + 1) * gap, h + head + gap), 'white')
        d = ImageDraw.Draw(out)
        for i, (title, im) in enumerate(panels):
            x = gap + i * (w + gap)
            d.text((x, 20), title, font=font, fill='black')
            out.paste(im, (x, head))
        out.save(os.path.join(BOARDS, f'{board}.png'), optimize=True)
        print(board, 'with Master UI' if os.path.exists(mu) else 'without a Master UI shot')


if __name__ == '__main__':
    main()

"""Build test cases from each card style's own documentation examples.
usage: python3 make_cases.py <backend dir> <source image> <logo image> <out.json>"""
import importlib, json, os, sys
from pathlib import Path

backend, source, logo, out = sys.argv[1:5]
sys.path.insert(0, backend)
os.chdir(backend)

import app.magick.cli as cli
captured = {}
def fake_add_card_cli(name, card_type, validator, documentation=None, **kw):
    captured[name] = (card_type, validator, documentation)
cli.add_card_cli = fake_add_card_cli

from pathlib import Path as P
mods = sorted(p.stem for p in P('app/cards/types').glob('*.py') if not p.stem.startswith('_'))
cases = []
meta = {}
for m in mods:
    mod = importlib.import_module(f'app.cards.types.{m}')
    if f'app.cards.types.{m}' in captured:
        card_type, validator, doc = captured[f'app.cards.types.{m}']
    else:
        import inspect
        from app.cards.base import BaseCardType
        card_type = next(c for _, c in inspect.getmembers(mod, inspect.isclass) if issubclass(c, BaseCardType) and c.__module__ == mod.__name__)
        validator, doc = mod.get_validator_model(), None
    ident = card_type.API_DETAILS.identifier
    base = {
        'source_file': source,
        'card_file': '/tmp/ftc_out/card.jpg',
        'title_text': 'The Example Title',
        'season_text': 'Season 1',
        'episode_text': 'Episode 2',
    }
    fields = validator.model_fields
    if 'logo_file' in fields or m == 'Music':
        base['logo_file'] = logo
    if m == 'Music':
        base['series_name'] = 'Example Series'
    static = dict(doc.static_variables) if doc and doc.static_variables else {}
    for k, v in static.items():
        base[k] = v
    def clean(d):
        out = {}
        for k, v in d.items():
            if k not in fields and not (m == 'Music' and k in ('logo_file', 'series_name')):
                continue
            if isinstance(v, P):
                v = str(v)
            out[k] = v
        return out
    cases.append({'name': f'{m}:default', 'module': m, 'id': ident, 'kwargs': clean(base)})
    for card in (doc.cards if doc else []):
        kw = dict(base); kw.update(card.variables or {})
        cases.append({'name': f'{m}:{card.filename}', 'module': m, 'id': ident, 'kwargs': clean(kw)})
    # hidden text variants
    if 'hide_season_text' in fields:
        kw = dict(base); kw['hide_season_text'] = True
        cases.append({'name': f'{m}:hide_season', 'module': m, 'id': ident, 'kwargs': clean(kw)})
    if 'hide_episode_text' in fields:
        kw = dict(base); kw['hide_episode_text'] = True
        cases.append({'name': f'{m}:hide_episode', 'module': m, 'id': ident, 'kwargs': clean(kw)})
    tweaks = {'font_size': 1.3, 'font_kerning': 0.5, 'font_interline_spacing': 10,
              'font_interword_spacing': 5, 'font_vertical_shift': 20,
              'font_stroke_width': 2.0, 'font_color': '#FF0000'}
    kw = dict(base); kw.update(tweaks)
    cases.append({'name': f'{m}:font_tweaks', 'module': m, 'id': ident, 'kwargs': clean(kw)})
    kw = dict(base); kw['title_text'] = 'First Line\nA Much Longer Second Line'
    cases.append({'name': f'{m}:two_lines', 'module': m, 'id': ident, 'kwargs': clean(kw)})
    kw = dict(base); kw['title_text'] = 'He said "100%" \\ `ok` it\'s fine'
    kw['episode_text'] = 'Episode 12'; kw['season_text'] = 'Specials'
    cases.append({'name': f'{m}:special_chars', 'module': m, 'id': ident, 'kwargs': clean(kw)})
    # every extra with allowed values, each value; numbers nudged
    for ex in (card_type.API_DETAILS.supported_extras or []):
        key = ex.identifier
        if key not in fields:
            continue
        vals = []
        if getattr(ex, 'allowed_values', None):
            vals = [v for v in ex.allowed_values if str(v) != str(ex.default)]
        elif isinstance(ex.default, (int, float)) and not isinstance(ex.default, bool):
            vals = [ex.default * 2 + 1 if isinstance(ex.default, int) else round(ex.default * 1.5 + 0.1, 3)]
        for v in vals[:4]:
            kw = dict(base); kw[key] = v
            cases.append({'name': f'{m}:extra_{key}={v}', 'module': m, 'id': ident, 'kwargs': clean(kw)})
    if m == 'Music':
        for extra in ({'player_style': 'artwork', 'album_cover': logo},
                      {'player_style': 'poster', 'album_cover': logo, 'add_controls': True, 'percentage': 0.3},
                      {'player_style': 'artwork', 'album_cover': logo, 'round_corners': False, 'player_position': 'right'},
                      {'subtitle': 'A Subtitle', 'control_colors': 'red none white blue transparent', 'add_controls': True, 'draw_heart': True, 'heart_color': 'red'},
                      {'percentage': 0.9, 'player_position': 'middle', 'add_controls': True, 'pause_or_play': 'pause', 'title_text': 'One\nTwo\nThree\nFour Lines Here'}):
            kw = dict(base); kw.update(extra)
            cases.append({'name': f'{m}:custom_{len(cases)}', 'module': m, 'id': ident, 'kwargs': clean(kw)})
    kw = dict(base); kw['blur'] = True; kw['grayscale'] = True
    cases.append({'name': f'{m}:blur_gray', 'module': m, 'id': ident, 'kwargs': clean(kw)})

valid = []
for c in cases:
    mod = importlib.import_module(f"app.cards.types.{c['module']}")
    try:
        mod.get_validator_model()(**c['kwargs'])
        valid.append(c)
    except Exception as e:
        print('dropped', c['name'], repr(e)[:120])
cases = valid
json.dump(cases, open(out, 'w'), indent=1, default=str)
print(len(cases), 'cases')

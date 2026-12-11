"""Run TitleCardMaker's original card classes and record every ImageMagick
command they issue. Measuring commands are really executed (with the local
ImageMagick) so both harnesses see the same numbers; the final card command
is only recorded (or rendered when RENDER=1).

usage: python3 py_harness.py <backend dir> <cases.json> <out.json>
"""
import importlib, inspect, json, os, random, sys
from pathlib import Path

backend, cases_file, out_file = sys.argv[1:4]
sys.path.insert(0, backend)
os.chdir(backend)

from app.interfaces.magick import ImageMagickInterface
from app.cards.base import BaseCardType

RENDER = os.environ.get('RENDER') == '1'
ASSETS = str((Path(backend) / 'assets').resolve())
recorded = []
_orig_run = ImageMagickInterface.run

def run(self, command):
    joined = ' '.join(command) if isinstance(command, list) else command
    recorded.append(joined)
    measuring = ('-debug annotate' in joined or 'info:' in joined
                 or ' -identify' in joined or '-format' in joined)
    if measuring or RENDER:
        return _orig_run(self, command)
    return b'', b''

ImageMagickInterface.run = run

def _randint_low(a, b):
    if a > b:
        raise ValueError('empty range')
    return a

cases = json.load(open(cases_file))
results = []
for case in cases:
    recorded.clear()
    random.seed(1234)
    mod = importlib.import_module(f'app.cards.types.{case["module"]}')
    # make random choices predictable (the Rust side does the same)
    for name, fn in (('choice', lambda seq: seq[0]), ('random_choice', lambda seq: seq[0]),
                     ('random', lambda: 0.0), ('uniform', lambda a, b: a),
                     ('randint', _randint_low)):
        if hasattr(mod, name):
            setattr(mod, name, fn)
    cls = next(c for _, c in inspect.getmembers(mod, inspect.isclass)
               if issubclass(c, BaseCardType) and c is not BaseCardType
               and c.__module__ == mod.__name__)
    model = mod.get_validator_model()(**case['kwargs'])
    card = cls(**model.model_dump())
    err = None
    try:
        card.create()
    except Exception as e:  # noqa
        err = f'{type(e).__name__}: {e}'
    results.append({'name': case['name'], 'error': err,
                    'commands': [c.replace(ASSETS, '<ASSETS>') for c in recorded]})

json.dump(results, open(out_file, 'w'), indent=1)
print(f'{len(results)} cases')

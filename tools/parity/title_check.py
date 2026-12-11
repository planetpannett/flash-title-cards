import os
import json, random, subprocess, sys
sys.path.insert(0, os.path.join(os.environ['TCM_DIR'], 'backend'))
from app.cards.title import Title, split_into_lines
random.seed(5)
words = ("The One Where Rachel's Sister Babysits: Part II, a Very Long-Winded Episode! "
         "Who? Me/You | Ozymandias and the Return of King Ghidorah. Fly, Eagles Fly").split()
cases = []
for _ in range(3000):
    t = ' '.join(random.choice(words) for _ in range(random.randint(1, 14)))
    w = random.randint(5, 40); n = random.randint(1, 6)
    s = random.choice(['top', 'bottom', 'even', 'forced even', 'lines'])
    cases.append([t, w, n, s])
json.dump(cases, open('/tmp/title_cases.json', 'w'))
py = [('|'.join(split_into_lines(t, n)) if s == 'lines' else Title(t).split(w, n, s)) for t, w, n, s in cases]
rs = json.loads(subprocess.check_output([os.path.join(os.path.dirname(__file__), '../../target/debug/examples/title_harness'), '/tmp/title_cases.json']))
bad = [(c, a, b) for c, a, b in zip(cases, py, rs) if a != b]
print(len(cases), 'titles,', len(bad), 'different')
for c, a, b in bad[:5]:
    print(c, repr(a), repr(b))

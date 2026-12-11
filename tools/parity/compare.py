"""Compare the commands from TitleCardMaker (py_out.json) and the Rust port (rs_out.json).
usage: python3 compare.py py_out.json rs_out.json [module filter] [diffs to show]"""
import json, re, sys, difflib, shlex
py = {r['name']: r for r in json.load(open(sys.argv[1]))}
rs = {r['name']: r for r in json.load(open(sys.argv[2]))}
flt = sys.argv[3] if len(sys.argv) > 3 else ''
rand = re.compile(r'\.[0-9a-fA-F]{8}\.(webp|png|jpg)')
def norm(c):
    c = rand.sub(r'.RANDOM.\1', c)
    try:
        return shlex.split(c)
    except ValueError:
        return c.split()
ok = bad = missing = 0
by_mod = {}
for name, p in py.items():
    if flt and not name.startswith(flt + ':'):
        continue
    mod = name.split(':')[0]
    r = rs.get(name)
    if r is None:
        missing += 1
        by_mod.setdefault(mod, [0, 0, 0])[2] += 1
        continue
    a = [norm(c) for c in p['commands']]
    b = [norm(c) for c in r['commands']]
    if a == b:
        ok += 1
        by_mod.setdefault(mod, [0, 0, 0])[0] += 1
    else:
        bad += 1
        by_mod.setdefault(mod, [0, 0, 0])[1] += 1
        if bad <= int(sys.argv[4] if len(sys.argv) > 4 else 3):
            print(f'=== {name}  (py {len(a)} cmds, rs {len(b)} cmds) rs error={r["error"]}')
            for i in range(max(len(a), len(b))):
                x = a[i] if i < len(a) else []
                y = b[i] if i < len(b) else []
                if x != y:
                    for line in difflib.unified_diff(x, y, 'py', 'rs', lineterm='', n=2):
                        print('   ', line)
                    break
for m, (o, b_, mi) in sorted(by_mod.items()):
    print(f'{m:14} ok {o:3}  diff {b_:3}  missing {mi:3}')
print(f'TOTAL ok {ok} diff {bad} missing {missing}')

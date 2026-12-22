# Prints a run's log for a person to read.
import json, sys
for l in open(sys.argv[1], encoding='utf-8'):
    if not l.startswith('{'): continue
    d = json.loads(l); k = d.pop('event')
    if k == 'ax': print('   ' * int(d['depth']) + ' '.join(f'{a}={v}' for a, v in d.items() if a != 'depth' and v not in ('', '-', 'false')))
    elif k == 'state' and 'step' in d['after']: continue
    else: print(k, ' '.join(f'{a}={v!r}' for a, v in d.items()))

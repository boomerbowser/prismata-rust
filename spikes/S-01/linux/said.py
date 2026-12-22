# What was done, and what Orca then said, in one order.
import re, sys
o = sys.argv[1]; rows = []
for l in open(o + '/atspi.txt', encoding='utf-8'):
    m = re.match(r'([0-9:.]{12}) (-- .*)', l)
    if m: rows.append((m[1], m[2]))
for l in open(o + '/orca.log', encoding='utf-8', errors='replace'):
    m = re.match(r"([0-9:.]{12})[0-9]* - SPEECH OUTPUT: '(.*)' \{", l)
    if m: rows.append((m[1], '      Orca: ' + m[2]))
for t, x in sorted(rows, key=lambda r: r[0]): print(x)

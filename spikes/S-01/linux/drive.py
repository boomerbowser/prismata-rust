# Reads the window as AT-SPI gives it, then moves through it as an assistive technology does, so that Orca speaks.
import sys, time, pyatspi
from gi.repository import GLib
def at(): t = time.time(); return time.strftime('%H:%M:%S', time.localtime(t)) + f'.{int(t % 1 * 1000):03d}'
def pump(s=0.7):
    end = time.time() + s; c = GLib.MainContext.default()
    while time.time() < end:
        while c.pending(): c.iteration(False)
        time.sleep(0.02)
def app():
    for _ in range(40):
        for a in pyatspi.Registry.getDesktop(0):
            if a and 's01' in (a.name or '') + str(a.toolkitName if hasattr(a, 'toolkitName') else ''): return a
            if a and a.childCount and any((c and c.name == 'Prismata S-01') for c in a): return a
        pump(0.25)
    print('no application on the accessibility bus'); sys.exit(1)
def dump(o, d=0):
    names = [pyatspi.stateToString(x).lower().replace('state_', '').replace('state-', '') for x in o.getState().getStates()]; st = ','.join(n for n in names if n in ('focused', 'focusable', 'selected', 'selectable', 'modal', 'editable', 'active', 'checked', 'single-line', 'single line'))
    t = ''
    try: q = o.queryText(); t = f" text='{q.getText(0, -1)}' caret={q.caretOffset}"
    except NotImplementedError: pass
    a = ''
    try: q = o.queryAction(); a = ' actions=' + ','.join(q.getName(i) for i in range(q.nActions))
    except NotImplementedError: pass
    i = ' '.join(o.get_interfaces())
    print('  ' * d + f"{o.getRoleName()} '{o.name}'{t}{a} [{st}] <{i}>")
    for c in o: dump(c, d + 1)
def find(o, name):
    if o.name == name: return o
    for c in o:
        f = find(c, name)
        if f: return f
def go(name, what):
    root = app(); o = find(root, name); print(f'{at()} -- {what} {name}'); 
    if not o: print('   not found'); return
    if what == 'focus': print('   grabbed', o.queryComponent().grabFocus())
    else: print('   done', o.queryAction().doAction(0))
    sys.stdout.flush(); pump(2.2)
a = app(); pump(1.5); print('== the tree'); dump(a)
try: f = find(a, 'Item name'); print('== set the text', f.queryEditableText().setTextContents('Sugar')); pump(1); print(f.queryText().getText(0, -1))
except Exception as e: print('== the text cannot be set:', type(e).__name__, e)
for n, w in [('Add', 'focus'), ('Item name', 'focus'), ('Add', 'press'), ('Bread', 'focus'), ('نعناع', 'focus'), ('お茶', 'focus'), ('お茶', 'press'), ('お茶', 'press')]: go(n, w)
print('== the tree with the dialog'); dump(app())
for n, w in [('Remove', 'focus'), ('Keep', 'press')]: go(n, w)

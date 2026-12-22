# Orca, unchanged but for its last step: the container has no sound card, so the speech engine never finishes a
# sentence and Orca would wait for it. Each sentence is written to Orca's own debug log and not sent on.
import runpy, sys
import speechd.client as c
c.SSIPClient.speak = lambda self, text, *a, **k: []
sys.argv = ['/usr/bin/orca'] + sys.argv[1:]; runpy.run_path('/usr/bin/orca', run_name='__main__')

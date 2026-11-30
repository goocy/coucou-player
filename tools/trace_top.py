"""Records a DevTools trace of the page for some seconds and prints the event names that took the most time.
Usage: python trace_top.py <port> <seconds>"""
import json
import os
import sys
import time
from collections import defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cdp import Page  # noqa: E402

p = Page(int(sys.argv[1]))
cats = 'devtools.timeline,disabled-by-default-devtools.timeline,blink,cc,viz,benchmark'
p.call('Tracing.start', categories=cats, transferMode='ReportEvents')
time.sleep(float(sys.argv[2]))
p.ws.send(json.dumps({'id': 99999, 'method': 'Tracing.end'}))
events = []
p.ws.settimeout(30)
while True:
    msg = json.loads(p.ws.recv())
    if msg.get('method') == 'Tracing.dataCollected':
        events.extend(msg['params']['value'])
    elif msg.get('method') == 'Tracing.tracingComplete':
        break
total = defaultdict(float)
count = defaultdict(int)
threads = {}
for e in events:
    if e.get('ph') == 'M' and e.get('name') == 'thread_name':
        threads[(e['pid'], e['tid'])] = e['args']['name']
for e in events:
    if e.get('ph') == 'X' and 'dur' in e:
        key = (threads.get((e['pid'], e['tid']), '?'), e['name'])
        total[key] += e['dur'] / 1000.0
        count[key] += 1
secs = float(sys.argv[2])
print('{} events; top by time (ms per second of trace), thread / event / count'.format(len(events)))
for key, ms in sorted(total.items(), key=lambda kv: -kv[1])[:25]:
    print('{:8.1f}  {:28} {:40} {}'.format(ms / secs, key[0][:28], key[1][:40], count[key]))

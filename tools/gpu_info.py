"""Prints the GPU feature status of a Chromium engine (WebView2 or Chrome) reached through its DevTools port.
Usage: python gpu_info.py <port>"""
import json
import sys
import urllib.request

import websocket

port = int(sys.argv[1])
url = json.load(urllib.request.urlopen('http://127.0.0.1:{}/json/version'.format(port)))['webSocketDebuggerUrl']
ws = websocket.create_connection(url, timeout=30, suppress_origin=True)
ws.send(json.dumps({'id': 1, 'method': 'SystemInfo.getInfo'}))
while True:
    msg = json.loads(ws.recv())
    if msg.get('id') == 1:
        break
assert 'error' not in msg, msg
g = msg['result']['gpu']
for k, v in sorted(g['featureStatus'].items()):
    print('{:32} {}'.format(k, v))
for d in g['devices']:
    print('device:', d.get('vendorString'), d.get('deviceString'), d.get('driverVersion'), 'active' if d.get('active') else '')

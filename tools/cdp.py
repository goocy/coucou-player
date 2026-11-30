"""A small Chrome DevTools Protocol client for driving the app's WebView2 (started with
WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=<port>) or a Chrome started with the same flag.

Usage:
  python cdp.py <port> eval <js>                 evaluate an expression (promises are awaited), print the JSON result
  python cdp.py <port> evalfile <file.js>        the same with the expression read from a file
  python cdp.py <port> shot <out.png>            screenshot of the page
  python cdp.py <port> key <code> [count]        press a key, e.g. ArrowRight, Space
  python cdp.py <port> click <x> <y>             click at page coordinates
  python cdp.py <port> move <x> <y>              move the pointer to page coordinates
  python cdp.py <port> wheel <x> <y> <dx> <dy>   turn the mouse wheel at page coordinates (dy > 0 scrolls down)
  python cdp.py <port> console <seconds>         reload nothing; collect console messages and exceptions for a while
"""
import base64
import json
import sys
import time
import urllib.request

import websocket

KEYS = {'ArrowRight': 39, 'ArrowLeft': 37, 'ArrowUp': 38, 'ArrowDown': 40, 'Space': 32, 'Escape': 27}


class Page:
    def __init__(self, port):
        targets = json.load(urllib.request.urlopen('http://127.0.0.1:{}/json'.format(port)))
        pages = [t for t in targets if t['type'] == 'page']
        assert len(pages) == 1, 'expected one page, found: ' + json.dumps(pages)
        self.ws = websocket.create_connection(pages[0]['webSocketDebuggerUrl'], timeout=60, suppress_origin=True)
        self.n = 0
        self.events = []

    def call(self, method, **params):
        self.n += 1
        my = self.n
        self.ws.send(json.dumps({'id': my, 'method': method, 'params': params}))
        while True:
            msg = json.loads(self.ws.recv())
            if msg.get('id') == my:
                if 'error' in msg:
                    raise RuntimeError(method + ': ' + json.dumps(msg['error']))
                return msg['result']
            self.events.append(msg)

    def eval(self, expr):
        r = self.call('Runtime.evaluate', expression=expr, awaitPromise=True, returnByValue=True)
        if 'exceptionDetails' in r:
            raise RuntimeError('page exception: ' + json.dumps(r['exceptionDetails'], indent=1))
        return r['result'].get('value')

    def key(self, code):
        kc = KEYS[code]
        key = ' ' if code == 'Space' else code
        for t in ('keyDown', 'keyUp'):
            self.call('Input.dispatchKeyEvent', type=t, code=code, key=key, windowsVirtualKeyCode=kc)

    def click(self, x, y):
        for t in ('mousePressed', 'mouseReleased'):
            self.call('Input.dispatchMouseEvent', type=t, x=x, y=y, button='left', clickCount=1)

    def move(self, x, y):
        self.call('Input.dispatchMouseEvent', type='mouseMoved', x=x, y=y)

    def wheel(self, x, y, dx, dy):
        self.call('Input.dispatchMouseEvent', type='mouseWheel', x=x, y=y, deltaX=dx, deltaY=dy)


def main():
    port = int(sys.argv[1])
    cmd = sys.argv[2]
    p = Page(port)
    if cmd == 'eval':
        print(json.dumps(p.eval(sys.argv[3]), indent=1))
    elif cmd == 'evalfile':
        with open(sys.argv[3], encoding='utf-8') as f:
            print(json.dumps(p.eval(f.read()), indent=1))
    elif cmd == 'shot':
        data = p.call('Page.captureScreenshot', format='png')['data']
        with open(sys.argv[3], 'wb') as f:
            f.write(base64.b64decode(data))
        print('saved', sys.argv[3])
    elif cmd == 'key':
        for _ in range(int(sys.argv[4]) if len(sys.argv) > 4 else 1):
            p.key(sys.argv[3])
            time.sleep(0.15)
    elif cmd == 'click':
        p.click(float(sys.argv[3]), float(sys.argv[4]))
    elif cmd == 'move':
        p.move(float(sys.argv[3]), float(sys.argv[4]))
    elif cmd == 'wheel':
        p.wheel(float(sys.argv[3]), float(sys.argv[4]), float(sys.argv[5]), float(sys.argv[6]))
    elif cmd == 'console':
        p.call('Runtime.enable')
        p.call('Log.enable')
        end = time.time() + float(sys.argv[3])
        p.ws.settimeout(0.5)
        while time.time() < end:
            try:
                p.events.append(json.loads(p.ws.recv()))
            except websocket.WebSocketTimeoutException:
                pass
        for e in p.events:
            m = e.get('method')
            if m == 'Runtime.consoleAPICalled':
                print('console.' + e['params']['type'], [a.get('value', a.get('description')) for a in e['params']['args']])
            elif m == 'Runtime.exceptionThrown':
                print('EXCEPTION', json.dumps(e['params']['exceptionDetails'])[:800])
            elif m == 'Log.entryAdded':
                print('log', e['params']['entry']['level'], e['params']['entry']['text'][:300])
    else:
        raise SystemExit(__doc__)


if __name__ == '__main__':
    main()

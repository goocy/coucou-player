"""Fills a folder into swap_folder.js and runs it in the app through cdp.py. Usage: python swap_folder.py <port> <folder>"""
import json
import os
import subprocess
import sys
import tempfile

here = os.path.dirname(os.path.abspath(__file__))
with open(os.path.join(here, 'swap_folder.js'), encoding='utf-8') as f:
    js = f.read().replace('FOLDER_PLACEHOLDER', json.dumps(sys.argv[2]))
fd, tmp = tempfile.mkstemp(suffix='.js')
with os.fdopen(fd, 'w', encoding='utf-8') as f:
    f.write(js)
try:
    subprocess.run([sys.executable, os.path.join(here, 'cdp.py'), sys.argv[1], 'evalfile', tmp], check=True)
finally:
    os.remove(tmp)

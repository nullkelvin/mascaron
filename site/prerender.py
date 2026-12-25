"""The page draws its lists of languages and code samples with a script. This writes what it draws at the start into
public/index.html, so that search engines and readers without JavaScript get it too. Run it after a change to the lists:

    uv run --no-project --with playwright python site/prerender.py     (once before: uvx playwright install chromium)"""

import functools
import http.server
import re
import subprocess
import threading
from pathlib import Path

from playwright.sync_api import sync_playwright

HERE = Path(__file__).parent
DRAWN = ("langs", "install", "where", "sample", "kit", "orders", "wrap", "way", "add", "spot", "make")


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *_):
        pass


subprocess.run([HERE / "build.sh"], check=True)
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=HERE / "dist"))
threading.Thread(target=server.serve_forever, daemon=True).start()
page = HERE / "public" / "index.html"
text = page.read_text(encoding="utf-8")
with sync_playwright() as p:
    browser = p.chromium.launch(args=["--use-gl=swiftshader", "--enable-webgl", "--ignore-gpu-blocklist"])
    tab = browser.new_page()
    tab.goto(f"http://127.0.0.1:{server.server_port}/")
    tab.wait_for_timeout(1500)
    for name in DRAWN:
        spot = re.search(rf'<(div|p|pre) id="{name}"[^>]*>(.*?)</\1>', text, re.S)
        text = text[: spot.start(2)] + tab.evaluate("id => document.getElementById(id).innerHTML", name) + text[spot.end(2) :]
    browser.close()
page.write_text(text, encoding="utf-8")
print(f"{page}: {len(text)} characters")

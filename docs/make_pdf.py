"""Génère le guide PDF d'OpenDeck à partir de docs/GUIDE.md (Markdown → HTML mis en page → PDF via Chrome/Edge).

Usage : python docs/make_pdf.py [sortie.pdf]
"""
import base64
import os
import re
import shutil
import subprocess
import sys
import tempfile

import markdown

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
OUT = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "OpenDeck-Guide.pdf"))
VERSION = re.search(r'^version = "(.+)"', open(os.path.join(ROOT, "desktop", "Cargo.toml"), encoding="utf-8").read(), re.M).group(1)

md = open(os.path.join(HERE, "GUIDE.md"), encoding="utf-8").read()
md = md.split("\n", 1)[1]                                  # le titre est sur la couverture
body = markdown.markdown(md, extensions=["tables", "toc", "sane_lists"])
toc = "".join('<li><a href="#%s">%s</a></li>' % (a, re.sub("<.*?>", "", t))
              for a, t in re.findall(r'<h2 id="([^"]+)">(.*?)</h2>', body))
logo = base64.b64encode(open(os.path.join(ROOT, "pc", "assets", "opendeck.png"), "rb").read()).decode()

html = """<!DOCTYPE html><html lang="fr"><head><meta charset="utf-8"><title>Guide d'OpenDeck</title><style>
@page { size: A4; margin: 18mm 16mm 18mm; }
* { box-sizing: border-box; }
body { font: 10.6pt/1.55 "Segoe UI", system-ui, sans-serif; color: #1c2430; margin: 0; }
.cover { height: 257mm; display: flex; flex-direction: column; justify-content: center; align-items: center; text-align: center;
  background: radial-gradient(ellipse at 50% 40%, #16263a, #0b1016 70%); color: #eef2f5; margin: -18mm -16mm 0; padding: 0 20mm; page-break-after: always;
  -webkit-print-color-adjust: exact; print-color-adjust: exact; }
.cover img { width: 120px; height: 120px; }
.cover h1 { font-size: 46pt; font-weight: 300; margin: 18px 0 4px; letter-spacing: -1px; }
.cover h1 b { font-weight: 700; background: linear-gradient(90deg, #4fc3c7, #8b5cf6); -webkit-background-clip: text; color: transparent; }
.cover .sub { font-size: 15pt; color: #9fb0bf; }
.cover .meta { margin-top: 60px; color: #8a97a3; font-size: 10pt; }
.toc { page-break-after: always; }
.toc h2 { border: 0; }
.toc ul { font-size: 12pt; line-height: 2.1; padding-left: 4px; list-style: none; }
.toc a { color: #1c2430; text-decoration: none; }
h2 { font-size: 17pt; color: #0b1016; margin: 34px 0 10px; break-after: avoid; padding-bottom: 6px; border-bottom: 3px solid #4fc3c7; page-break-after: avoid; }
h3 { font-size: 12.5pt; color: #2b3a55; margin: 20px 0 6px; page-break-after: avoid; break-after: avoid; }
h2 + p, h3 + p, h2 + table, h3 + table, h3 + ol, h3 + ul { break-before: avoid; }
blockquote, li { break-inside: avoid; }
p, li { orphans: 3; widows: 3; }
a { color: #2a7f9e; }
code { background: #eef2f5; padding: 1px 5px; border-radius: 4px; font-size: 9.5pt; }
table { width: 100%; border-collapse: collapse; margin: 10px 0 14px; font-size: 9.8pt; page-break-inside: avoid; }
th { background: #eef2f5; text-align: left; padding: 6px 8px; }
td { padding: 6px 8px; border-bottom: 1px solid #e3e8ec; vertical-align: top; }
blockquote { margin: 12px 0; padding: 10px 14px; background: #eefaf9; border-left: 4px solid #4fc3c7; border-radius: 6px; }
blockquote p { margin: 0; }
hr { display: none; }
strong { color: #0b1016; }
</style></head><body>
<section class="cover">
  <img src="data:image/png;base64,{{LOGO}}">
  <h1>Open<b>Deck</b></h1>
  <div class="sub">Guide d'installation, de configuration et de dépannage</div>
  <div class="meta">Version {{VER}} · Kidou Software · github.com/Kidou-Software/OpenDeck</div>
</section>
<section class="toc"><h2>Sommaire</h2><ul>{{TOC}}</ul></section>
{{BODY}}
</body></html>"""
for k, v in {"{{LOGO}}": logo, "{{VER}}": VERSION, "{{TOC}}": toc, "{{BODY}}": body}.items():
    html = html.replace(k, v)

tmp = tempfile.mkdtemp()
src = os.path.join(tmp, "guide.html")
open(src, "w", encoding="utf-8").write(html)
browser = next((p for p in [
    shutil.which("chrome"), shutil.which("msedge"),
    r"C:\Program Files\Google\Chrome\Application\chrome.exe",
    r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
    r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"] if p and os.path.isfile(p)), None)
if not browser:
    sys.exit("Chrome ou Edge introuvable pour créer le PDF")
for attempt in range(4):                                   # Chrome sans interface échoue parfois au premier essai
    if os.path.exists(OUT):
        os.remove(OUT)
    subprocess.run([browser, "--headless=new", "--disable-gpu", "--no-pdf-header-footer", "--user-data-dir=" + os.path.join(tmp, "p%d" % attempt),
                    "--print-to-pdf=" + OUT, "file:///" + src.replace("\\", "/")], capture_output=True, timeout=120)
    if os.path.exists(OUT) and os.path.getsize(OUT) > 10000:
        break
shutil.rmtree(tmp, ignore_errors=True)
print("PDF :", OUT, os.path.getsize(OUT) if os.path.exists(OUT) else "ÉCHEC")

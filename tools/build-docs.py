"""Build the PDF versions of the user guides from the Markdown sources.

    python tools/build-docs.py            # Docs/User-Guide.md and Docs/Guida-Utente.md -> .pdf

Pipeline: Markdown -> HTML (python-markdown: tables, fenced code) -> PDF through Microsoft
Edge in headless mode (installed with Windows 10/11, no extra tools needed).
Requires: `pip install markdown`.
"""
import html
import pathlib
import subprocess
import sys
import tempfile
import time

import markdown

DOCS = pathlib.Path(__file__).resolve().parent.parent / "Docs"
GUIDES = ["User-Guide", "Guida-Utente"]
EDGE_CANDIDATES = [
    r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
    r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
    r"C:\Program Files\Google\Chrome\Application\chrome.exe",
]

CSS = """
@page { size: A4; margin: 18mm 16mm 18mm 16mm; }
body { font-family: 'Segoe UI', Arial, sans-serif; font-size: 10.5pt; line-height: 1.45; color: #1d1d1d; }
h1 { font-size: 22pt; margin: 0 0 6mm 0; border-bottom: 2px solid #2b6cb0; padding-bottom: 3mm; color: #1a3d6d; }
h2 { font-size: 15pt; margin: 8mm 0 3mm 0; color: #1a3d6d; page-break-after: avoid; }
h3 { font-size: 12pt; margin: 6mm 0 2mm 0; color: #2b4c7e; page-break-after: avoid; }
p, li { orphans: 3; widows: 3; }
img { max-width: 100%; border: 1px solid #c9c9c9; border-radius: 4px; display: block; margin: 3mm auto; page-break-inside: avoid; }
table { border-collapse: collapse; width: 100%; margin: 3mm 0; page-break-inside: avoid; font-size: 9.8pt; }
th, td { border: 1px solid #c9c9c9; padding: 2mm 3mm; vertical-align: top; text-align: left; }
th { background: #eaf1fb; }
code { font-family: Consolas, 'Cascadia Mono', monospace; font-size: 9.5pt; background: #f1f3f5; padding: 0 1.5mm; border-radius: 2px; }
pre { background: #f1f3f5; padding: 3mm; border-radius: 4px; overflow-x: auto; page-break-inside: avoid; }
pre code { background: none; padding: 0; }
ul, ol { padding-left: 7mm; }
"""


def find_browser() -> str:
    for c in EDGE_CANDIDATES:
        if pathlib.Path(c).exists():
            return c
    sys.exit("No Edge/Chrome found: install one or edit EDGE_CANDIDATES")


def build(name: str, browser: str) -> None:
    src = DOCS / f"{name}.md"
    body = markdown.markdown(src.read_text(encoding="utf-8"), extensions=["tables", "fenced_code"])
    title = html.escape(name.replace("-", " "))
    page = f"<!doctype html><html><head><meta charset='utf-8'><title>{title}</title><style>{CSS}</style></head><body>{body}</body></html>"
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as td:
        # the HTML must sit in Docs/ so that relative image paths (images/...) resolve
        tmp = DOCS / f".{name}.tmp.html"
        tmp.write_text(page, encoding="utf-8")
        out = DOCS / f"{name}.pdf"
        try:
            subprocess.run(
                [browser, "--headless=new", "--disable-gpu", "--no-pdf-header-footer", f"--user-data-dir={td}",
                 f"--print-to-pdf={out}", tmp.as_uri()],
                check=True, timeout=120, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            # Edge may return before the PDF is completely written: wait until its size is stable
            last, stable = -1, 0
            for _ in range(120):
                size = out.stat().st_size if out.exists() else -1
                stable = stable + 1 if (size == last and size > 0) else 0
                last = size
                if stable >= 3:
                    break
                time.sleep(0.5)
            else:
                sys.exit(f"timeout waiting for {out}")
        finally:
            tmp.unlink(missing_ok=True)
    print(f"{out.name}: {out.stat().st_size // 1024} KB")


if __name__ == "__main__":
    b = find_browser()
    for g in GUIDES:
        build(g, b)

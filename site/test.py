"""Looks at the finished pages as a reader without scripts would."""

import html
import json
import pathlib
import re

from build import FRONTS, OUT, PAGES, ROOT, SITE, at

playground = at("playground")
pages = {at(a): (OUT / a / "index.html").read_text("utf-8") for a, *_ in PAGES}
pages[playground] = (OUT / "playground/index.html").read_text("utf-8")
ids = {u: set(re.findall(r'id="([^"]+)"', t)) for u, t in pages.items()}
links = 0
for url, text in pages.items():
    assert '<meta name="description"' in text and f'<link rel="canonical" href="{url}">' in text, url
    if url != playground:
        assert text.count("<h1") == 1, url
    # Not inside scripts, which hold the compiler and the words of the playground.
    for link in re.findall(r'href="([^"]+)"', re.sub(r"(?s)<script.*?</script>", "", text)):
        link = html.unescape(link)
        if not link.startswith("#") and not link.startswith(SITE):
            assert link.startswith("https://"), f"{url} has a link that leads nowhere: {link}"
            continue
        path, _, part = (url + link if link.startswith("#") else link).partition("#")
        if path in pages:
            assert not part or part in ids[path], f"{url}: {link}"
        else:
            assert (OUT / path[len(SITE) + 1:]).exists(), f"{url}: {link}"
        links += 1
for name in ["llms.txt", "sitemap.xml"]:
    for link in re.findall(re.escape(SITE) + r"/([^)<\s]*)", (OUT / name).read_text("utf-8")):
        assert (OUT / link).exists(), f"{name}: {link}"
front = re.sub(r"(?s)<(script|style).*?</\1>", "", pages[playground])
assert "Muni is a programming language" in front, "the playground does not say what it is without scripts"
def shape(x):
    return {k: shape(v) for k, v in x.items()} if isinstance(x, dict) else len(x) if isinstance(x, list) else ""


words = {l: json.loads((ROOT / f"site/front/{l}.json").read_text("utf-8")) for l in FRONTS.values()}
assert len({json.dumps(shape(w), sort_keys=True) for w in words.values()}) == 1, "the first pages do not say the same in every language"
# The robot that people play with follows the program that the page shows.
script = (ROOT / "site/front/front.js").read_text("utf-8")
for address, language in FRONTS.items():
    text = re.sub("<[^>]+>", "", pages[at(address)])
    for rule, code in [("+= 15cm", "d += 15"), ("in 0cm..20cm", None), (">= 1.3m", "d >= 130"), ("drift 10cm", None)]:
        assert rule in html.unescape(text) and (code is None or code in script), f"{language}: {rule}"
    assert "{{" not in pages[at(address)], language
print(f"{len(pages)} pages, {links} links between them")

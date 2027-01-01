"""Turns the manual into web pages that can be read without running any script.

    pip install markdown==3.11.5
    playground/build.sh && survey/build.sh && python3 site/build.py

Everything goes into target/site, with the playground and the survey. GitHub Pages publishes
it, and the Worker in worker/ passes it on under SITE, the address that the pages call their
own.
"""

import html
import json
import pathlib
import posixpath
import re

import markdown

SITE = "https://muniworld.org"  # without a slash at the end
GITHUB = "https://github.com/muniworld/muni/blob/main/"

ROOT = pathlib.Path(__file__).resolve().parent.parent
MADE = ROOT / "target/playground"  # by playground/build.sh and survey/build.sh
OUT = ROOT / "target/site"
VERSION = re.search(r'^version = "(.+)"', (ROOT / "Cargo.toml").read_text("utf-8"), re.M)[1]

# Address, source, title, description, name in the menu.
PAGES = [
    ("", "site/about.md", "What is Muni? A programming language for AI that acts in the real world",
     "Muni is a programming language in which an AI suggests what an agent does, and a proof shows before it runs that no suggestion can break the rules.", "What is Muni?"),
    ("guide", "spec/writing-muni.md", "Writing Muni: a guide for coding AIs",
     "How an AI writes Muni that is accepted: a complete program, the rules, common mistakes with their messages, and how to fix a failed proof.", "For coding AIs"),
    ("language", "spec/language.md", "The Muni programming language: manual",
     "The manual of the Muni programming language: units, agents, actions, fallbacks, invariants, relations, parts and teams.", "Manual"),
    ("standard-library", "spec/standard-library.md", "The standard library of the Muni programming language",
     "Proven parts for Muni programs: keeping a distance, a temperature, a charge or a water level.", "Library"),
    ("examples", None, "Examples of the Muni programming language",
     "Complete Muni programs: a robot near a person, a heat pump, a home battery, two car chargers, a rainwater tank and more.", "Examples"),
    ("guarantees", "spec/guarantees.md", "What Muni guarantees, and its limits",
     "What a proved Muni program promises, which assumptions that rests on, and what is not covered.", "Guarantees"),
    ("engine-protocol", "spec/engine-protocol.md", "Connecting an AI model to Muni: the engine protocol",
     "How any AI model can be the intuition layer of a Muni program, with one line of JSON for each question.", None),
    ("world-protocol", "spec/world-protocol.md", "Connecting a simulator to Muni: the world protocol",
     "How a simulator in any language can be the world of a Muni program and test what it assumes.", None),
    ("experience", "spec/experience.md", "Experience: what a Muni program did, and what came of it",
     "The format in which a Muni program writes down the situation, what was done and what came of it, without guessing causes.", None),
    ("ko", "site/ko.md", "Muni란? 현실에서 움직이는 AI를 위한 프로그래밍 언어",
     "Muni(무니)는 AI가 제안하고 증명이 결정하는 프로그래밍 언어입니다. 어떤 제안도 규칙을 깰 수 없음을 실행 전에 증명합니다.", "한국어"),
    ("story", "docs/story.md", "The silent sage: the story behind the Muni programming language",
     "Forty-two stepping stones, an old man who knocks on them and a child who may be wrong: the story that the Muni programming language grew out of.", None),
    ("ko/story", "docs/story.ko.md", "침묵의 지혜자: Muni 프로그래밍 언어가 시작된 이야기",
     "징검돌 마흔두 개, 돌을 두드리는 노인, 틀려도 괜찮은 아이. 프로그래밍 언어 Muni가 시작된 이야기입니다.", None),
]
# The two first pages open with something to play with. The text of the page follows below it.
FRONTS = {"": "en", "ko": "ko"}
ADDRESS = {source: address for address, source, *_ in PAGES if source}
ADDRESS["examples"] = "examples"

LOGO = '<svg viewBox="31 38 508 158" role="img" aria-label="Muni"><path d="M48 196V148a36 36 0 0 1 72 0V196M120 148a36 36 0 0 1 72 0V196M254 95V143a36 36 0 0 0 72 0V95M388 196V148a36 36 0 0 1 72 0V196M522 95V196" fill="none" stroke="light-dark(#2b2a63,#fff)" stroke-width="34"/><circle cx="120" cy="62" r="24" fill="light-dark(#e4442b,#ff6a4d)"/></svg>'


def here(text):
    return text.replace("VERSION", VERSION)


def at(address):
    return f"{SITE}/{address}/" if address else f"{SITE}/"


def target(link, source):
    """Where a link in a file of the repository leads on the site."""
    if re.match(r"[a-z]+:|#", link):
        return link
    path, _, part = link.partition("#")
    path = posixpath.normpath(posixpath.join(posixpath.dirname(source), path))
    part = "#" + part if part else ""
    if path == "README.md" and part == "#try-it":
        return at("playground")
    if path in ADDRESS:
        return at(ADDRESS[path]) + part
    if re.fullmatch(r"examples/\w+\.muni", path):
        return f"{SITE}/examples/#{pathlib.Path(path).stem}"
    assert (ROOT / path).exists(), f"{source} links to {link}, which does not exist"
    return GITHUB + path + part


def examples():
    text = ["# Examples", "Each of these is a complete program. Open the [playground](" + at("playground") + ") to change one and see whether it is still proved."]
    names = [p.stem for p in sorted((ROOT / "examples").glob("*.muni"))]
    names.sort(key=lambda n: (n == "rejected", n != "observer", n))  # the simplest first, the wrong one last
    for name in names:
        source = (ROOT / f"examples/{name}.muni").read_text("utf-8")
        comment = re.match(r"(//.*\n)+", source)[0]
        about = re.sub(r"^// ?", "", comment, flags=re.M).strip()
        title = name.replace("_", " ").capitalize() + (" (wrong on purpose)" if name == "rejected" else "")
        text += [f"## {title} {{#{name}}}", about, "```muni\n" + source[len(comment):].strip() + "\n```"]
    return "\n\n".join(text)


def front(address):
    """The scenes on a first page: front/front.html with the words of its language."""
    words = json.loads((ROOT / f"site/front/{FRONTS[address]}.json").read_text("utf-8"))
    words |= {"examples": at("examples"), "playground": at("playground"), "storyat": at("ko/story" if address else "story")}

    def fill(m):
        word = words[m[1]]
        return html.escape(word if isinstance(word, str) else json.dumps(word, ensure_ascii=False), quote=True)
    return re.sub(r"\{\{(\w+)\}\}", fill, (ROOT / "site/front/front.html").read_text("utf-8"))


def page(address, source, title, about, _, text=None):
    text = text or ((ROOT / source).read_text("utf-8") if source else examples())
    body = markdown.markdown(here(text), extensions=["tables", "fenced_code", "toc", "attr_list", "sane_lists"], output_format="html")
    body = re.sub(r'href="([^"]+)"', lambda m: f'href="{html.escape(target(html.unescape(m[1]), source or "examples/x"))}"', body)
    body = body.replace("<table>", '<div class="wide"><table>').replace("</table>", "</table></div>")
    body = body.replace('src="../assets/story.svg"', 'src="https://raw.githubusercontent.com/muniworld/muni/main/assets/story.svg"')
    menu = "".join(f'<a href="{at(a)}"{" aria-current=page" if a == address else ""}>{name}</a>' for a, *_, name in PAGES if name)
    language = "ko" if address.startswith("ko") else "en"
    other = "".join(f'\n<link rel="alternate" hreflang="{l}" href="{at(a)}">' for l, a in [("en", "story" if "story" in address else ""), ("ko", "ko/story" if "story" in address else "ko")]) if address in ("", "ko", "story", "ko/story") else ""
    links = f'{menu}<a href="{at("playground")}">{"플레이그라운드" if language == "ko" else "Playground"}</a><a href="https://github.com/muniworld/muni">GitHub</a>'
    scenes = style = script = foot = ""
    if address in FRONTS:
        ko = language == "ko"
        scenes = f'<div class="front">{front(address)}</div>'
        read = lambda name: (ROOT / "site/front" / name).read_text("utf-8")
        style = read("front.css").replace("FONT", "../front.woff2" if ko else "front.woff2")
        script = f"<script>{read('front.js')}</script>"
        foot = f"<footer>{links}</footer>"
        body = body.replace("<h1", "<h2").replace("</h1>", "</h2>")  # the scenes have the heading of the page
        links = "".join(f'<a href="{a}">{name}</a>' for a, name in [
            (at("playground"), "해 보기" if ko else "Try it"), (at("ko/story" if ko else "story"), "이야기" if ko else "Story"),
            (at("examples"), "예제" if ko else "Examples"), (at("language"), "설명서" if ko else "Manual"),
            ("https://github.com/muniworld/muni", "GitHub"), (at("" if ko else "ko"), "English" if ko else "한국어")])
    e = html.escape
    return f"""<!DOCTYPE html>
<html lang="{language}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>{e(title)}</title>
<meta name="description" content="{e(about)}">
<link rel="canonical" href="{at(address)}">{other}
<meta property="og:title" content="{e(title)}">
<meta property="og:description" content="{e(about)}">
<meta property="og:url" content="{at(address)}">
<meta property="og:image" content="https://raw.githubusercontent.com/muniworld/muni/main/assets/social.png">
<style>{(ROOT / "site/style.css").read_text("utf-8")}{style}</style>
</head>
<body>
<header><a class="logo" href="{SITE}/">{LOGO}</a><nav>{links}</nav></header>
{scenes}
<main{' class="more"' if scenes else ""}>
{body}
</main>
{foot}{script}
</body>
</html>
"""


def main():
    urls = [at("playground"), at("survey")]
    for entry in PAGES:
        address, source, *_ = entry
        (OUT / address).mkdir(parents=True, exist_ok=True)
        (OUT / address / "index.html").write_text(page(*entry), "utf-8")
        if source and source.startswith("spec/"):
            # The same as plain text, which is what a coding AI reads best.
            plain = re.sub(r"\]\(([^)\s]+)\)", lambda m: f"]({target(m[1], source)})", here((ROOT / source).read_text("utf-8")))
            (OUT / f"{address}.md").write_text(plain, "utf-8")
        urls.append(at(address))
    for made, address in [("index.html", "playground"), ("survey/index.html", "survey")]:
        (OUT / address).mkdir(parents=True, exist_ok=True)
        (OUT / address / "index.html").write_text((MADE / made).read_text("utf-8"), "utf-8")
    lost = page("404", None, "Not found: Muni", "This page does not exist.", None, "# This page does not exist\n\nGo to [What is Muni?](" + SITE + "/) or to the [playground](" + at("playground") + ").")
    (OUT / "404.html").write_text(re.sub(r'<link rel="canonical".*?>', '<meta name="robots" content="noindex">', lost), "utf-8")
    (OUT / "llms.txt").write_text((ROOT / "site/llms.txt").read_text("utf-8").replace("SITE", SITE).replace("VERSION", VERSION), "utf-8")
    (OUT / "front.woff2").write_bytes((ROOT / "site/front/jua.woff2").read_bytes())
    entries = "".join(f"<url><loc>{u}</loc></url>\n" for u in urls)
    (OUT / "sitemap.xml").write_text(f'<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n{entries}</urlset>\n', "utf-8")
    (OUT / "robots.txt").write_text(f"User-agent: *\nAllow: /\n\nSitemap: {SITE}/sitemap.xml\n", "utf-8")
    print(OUT, f"{len(urls)} pages")


if __name__ == "__main__":
    main()

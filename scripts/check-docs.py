#!/usr/bin/env python3
"""Check repository-local Markdown links and heading anchors without network access."""
from pathlib import Path
import re
import sys
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parent.parent
PAGES = [ROOT / name for name in ("README.md", "CONTRIBUTING.md", "COMMIT.md")]
PAGES += sorted((ROOT / "docs").rglob("*.md"))


def anchors(page):
    """GitHub-style anchors for the simple ATX headings used in these docs."""
    found = set()
    counts = {}
    fenced = False
    for line in page.read_text().splitlines():
        if line.lstrip().startswith("```"):
            fenced = not fenced
        if fenced:
            continue
        match = re.match(r"^#{1,6}\s+(.+?)\s*#*\s*$", line)
        if not match:
            continue
        heading = re.sub(r"[^\w\- ]", "", match.group(1).lower()).replace(" ", "-")
        duplicate = counts.get(heading, 0)
        counts[heading] = duplicate + 1
        found.add(f"{heading}-{duplicate}" if duplicate else heading)
    return found


def main():
    errors = []
    for page in PAGES:
        for match in re.finditer(r"\]\(([^)]*)\)", page.read_text()):
            target = match.group(1).strip()
            if urlsplit(target).scheme:
                continue
            file, _, fragment = target.partition("#")
            destination = (page.parent / unquote(file)).resolve() if file else page
            label = f"{page.relative_to(ROOT)}: {target or '(empty link)'}"
            if not target:
                errors.append(label)
            elif not destination.is_relative_to(ROOT) or not destination.exists():
                errors.append(label + " (missing target)")
            elif fragment and destination.suffix == ".md" and unquote(fragment) not in anchors(destination):
                errors.append(label + " (missing heading)")
    if errors:
        print("Documentation link errors:\n" + "\n".join(errors), file=sys.stderr)
        return 1
    print(f"Documentation checks passed: {len(PAGES)} pages; local targets and headings.")
    return 0


if __name__ == "__main__":
    sys.exit(main())

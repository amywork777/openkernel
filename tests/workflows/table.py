"""Turns results of run.py into the tables of WORKFLOWS.md.

    python tests/workflows/table.py NAME=RESULTS.json [NAME=RESULTS.json ...]

Prints a table of passes by family with a column for each run, and then every
case that did not pass, by family and run, with what was wrong.
"""
import collections
import json
import sys


def main():
    runs = {}
    for word in sys.argv[1:]:
        name, path = word.split("=", 1)
        runs[name] = {row["id"]: row for row in json.load(open(path))}
    families = list(dict.fromkeys(i.split("-")[0] for rows in runs.values() for i in rows))
    of = lambda rows, family: [r for i, r in rows.items() if family is None or i.split("-")[0] == family]
    print("| family | cases | " + " | ".join(runs) + " |")
    print("|---" * (len(runs) + 2) + "|")
    for family in [*families, None]:
        size = max(len(of(rows, family)) for rows in runs.values())
        cells = []
        for rows in runs.values():
            count = collections.Counter(r["status"] for r in of(rows, family))
            rest = ", ".join(f"{n} {s}" for s, n in sorted(count.items()) if s != "pass")
            cells.append(f"{count['pass']}" + (f" ({rest})" if rest else ""))
        bold = "**" if family is None else ""
        print(f"| {bold}{family or 'all'}{bold} | {size} | " + " | ".join(bold + c + bold for c in cells) + " |")
    for name, rows in runs.items():
        why = collections.defaultdict(list)
        for i, row in rows.items():
            if row["status"] != "pass":
                why[i.split("-")[0], row["status"], row.get("why", "")].append(i)
        print(f"\n### {name}\n")
        for (family, status, reason), cases in why.items():
            print(f"- {family}, {status}: {reason}: " + ", ".join(f"`{c}`" for c in cases))


if __name__ == "__main__":
    main()

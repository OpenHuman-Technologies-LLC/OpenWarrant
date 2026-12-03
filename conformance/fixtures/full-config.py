# SPDX-License-Identifier: Apache-2.0
# full-config.py CONFIG EFFECTIVE: write into CONFIG every table and key that
# EFFECTIVE (`war admin config --effective`) has and CONFIG lacks. `war init`
# writes only non-default config; plants edit scratch programs by the key
# (`sed -i 's|^verifier_argv = .*|...|'`), so they start from the whole of it.
import json
import sys
import tomllib


def value(v):
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, (int, str, list)):
        return json.dumps(v)
    raise SystemExit(f"full-config: no spelling for {v!r}")


path, effective = sys.argv[1], sys.argv[2]
have = tomllib.load(open(path, "rb"))
want = tomllib.load(open(effective, "rb"))
text = open(path).read().rstrip("\n") + "\n"
for table, keys in want.items():
    # [perform] stays as `war init` wrote it: plants add the performer keys
    # next to `allow_unmetered`, and a second copy of a key is a TOML error.
    if not isinstance(keys, dict) or table == "perform":
        continue
    missing = {k: v for k, v in keys.items() if k not in have.get(table, {}) and not isinstance(v, dict)}
    if table in have:
        # keys join their existing table, right under its header
        body = "".join(f"{k} = {value(v)}\n" for k, v in missing.items())
        head = f"[{table}]\n"
        i = text.find(head) + len(head)
        text = text[:i] + body + text[i:]
    elif missing or not keys:
        text += f"\n[{table}]\n" + "".join(f"{k} = {value(v)}\n" for k, v in missing.items())
open(path, "w").write(text)

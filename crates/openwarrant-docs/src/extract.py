# Reads Python source with `ast`; imports and runs none of it.
#   show FILE [QUALNAME]         the item or the file's public items, as markdown
#   has FILE QUALNAME ...        a line per pair: y, n, or ? when only running it would tell
import ast, sys

DEFS = (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)


def read(path):
    with open(path, encoding="utf-8") as f:
        return ast.parse(f.read())


def head(n):
    if isinstance(n, ast.ClassDef):
        bases = ", ".join(ast.unparse(b) for b in n.bases + n.keywords)
        return f"class {n.name}({bases})" if bases else f"class {n.name}"
    kind = "async def" if isinstance(n, ast.AsyncFunctionDef) else "def"
    returns = f" -> {ast.unparse(n.returns)}" if n.returns else ""
    return f"{kind} {n.name}({ast.unparse(n.args)}){returns}"


def names(node):
    """Every name bound in a module or class body, and whether more may be."""
    out, more = set(), False
    for n in ast.walk(node):
        if isinstance(n, DEFS):
            out.add(n.name)
            more |= n.name == "__getattr__"
        elif isinstance(n, ast.alias):
            out.add((n.asname or n.name).split(".")[0])
            more |= n.name == "*"
        elif isinstance(n, (ast.Name, ast.Attribute)) and isinstance(n.ctx, ast.Store):
            out.add(n.id if isinstance(n, ast.Name) else n.attr)
    if isinstance(node, ast.ClassDef):
        more |= bool(node.bases or node.keywords or node.decorator_list)
    return out, more


def find(tree, qual):
    for part in qual.split("."):
        tree = next((n for n in tree.body if isinstance(n, DEFS) and n.name == part), None)
        if tree is None:
            return None
    return tree


def has(path, qual):
    node = read(path)
    parts = qual.split(".")
    for i, part in enumerate(parts):
        bound, more = names(node)
        if part not in bound:
            return "?" if more else "n"
        inner = find(node, part)
        if i + 1 < len(parts) and not isinstance(inner, ast.ClassDef):
            return "?"
        node = inner
    return "y"


def show(path, qual=None):
    tree = read(path)
    if qual:
        node = find(tree, qual)
        if node is None:
            sys.exit(f"no {qual} in {path}")
        doc = ast.get_docstring(node) or ""
        return f"```python\n{head(node)}\n```\n\n{doc}"
    lines = []
    for n in tree.body:
        if isinstance(n, DEFS) and not n.name.startswith("_"):
            said = (ast.get_docstring(n) or "").split("\n")[0]
            lines.append(f"- `{head(n)}`" + (f": {said}" if said else ""))
    return "\n".join(lines)


if sys.argv[1] == "show":
    print(show(*sys.argv[2:]))
else:
    for path, qual in zip(sys.argv[2::2], sys.argv[3::2]):
        try:
            print(has(path, qual))
        except (OSError, SyntaxError, ValueError):
            print("?")

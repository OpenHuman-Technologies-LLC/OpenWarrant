// Reads TypeScript with the compiler API's parser; runs none of it.
//   node -e THIS TYPESCRIPT_JS FILE [NAME]
const [, lib, file, want] = process.argv;
const ts = require(lib);
const src = ts.createSourceFile(file, require("fs").readFileSync(file, "utf8"), ts.ScriptTarget.Latest, true);
const exported = (n) => (n.modifiers || []).some((m) => m.kind === ts.SyntaxKind.ExportKeyword);
const doc = (n) => ts.getJSDocCommentsAndTags(n).map((d) => ts.getTextOfJSDocComment(d.comment) || "").join("\n").trim();
// An item's text without its bodies, or the initializers of what has a type.
function head(n) {
  const cuts = [];
  (function visit(x) {
    const cut = (x.body && ts.isBlock(x.body)) ? x.body
      : (ts.isVariableDeclaration(x) || ts.isPropertyDeclaration(x)) && x.type ? x.initializer : null;
    if (cut) cuts.push([cut.getFullStart(), cut.end]);
    else ts.forEachChild(x, visit);
  })(n);
  let out = "", at = n.getStart(src);
  for (const [a, b] of cuts) { out += src.text.slice(at, a).replace(/\s*=\s*$/, ""); at = b; }
  return (out + src.text.slice(at, n.end)).trim();
}
const items = [];
for (const n of src.statements.filter(exported)) {
  if (ts.isVariableStatement(n)) {
    for (const d of n.declarationList.declarations) items.push(["const", d.name.getText(src), n]);
  } else if (n.name) {
    const kind = ts.isFunctionDeclaration(n) ? "function" : ts.isClassDeclaration(n) ? "class"
      : ts.isInterfaceDeclaration(n) ? "interface" : ts.isEnumDeclaration(n) ? "enum"
      : ts.isTypeAliasDeclaration(n) ? "type" : "namespace";
    items.push([kind, n.name.getText(src), n]);
  }
}
if (want) {
  const hit = items.find(([, name]) => name === want);
  if (!hit) { console.error(`no exported ${want} in ${file}`); process.exit(1); }
  console.log("```ts\n" + head(hit[2]) + "\n```\n\n" + doc(hit[2]));
} else {
  for (const [kind, name, n] of items) {
    const said = doc(n).split("\n")[0];
    console.log(`- \`${kind} ${name}\`` + (said ? `: ${said}` : ""));
  }
}

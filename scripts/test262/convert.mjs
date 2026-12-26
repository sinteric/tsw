import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join, relative } from "node:path";
import ts from "typescript";

const AREAS = [
  "built-ins/Array",
  "built-ins/Boolean",
  "built-ins/Error",
  "built-ins/JSON",
  "built-ins/Map",
  "built-ins/Math",
  "built-ins/Number",
  "built-ins/Object",
  "built-ins/RegExp",
  "built-ins/Set",
  "built-ins/String",
  "built-ins/Temporal",
  "built-ins/Uint8Array",
  "built-ins/isNaN",
  "staging/Temporal",
  "staging/built-ins",
  "staging/sm/Array",
  "staging/sm/Date",
  "staging/sm/JSON",
  "staging/sm/Map",
  "staging/sm/Math",
  "staging/sm/Number",
  "staging/sm/RegExp",
  "staging/sm/Set",
  "staging/sm/String",
  "staging/sm/object",
  "staging/sm/regress",
];
const VALUE_CHECKS = ["assert", "assert.sameValue", "assert.notSameValue", "assert.compareArray"];
const K = ts.SyntaxKind;

const [root, target] = process.argv.slice(2);
if (target === undefined) {
  console.error("usage: node convert.mjs <clone of test262> <out.json>");
  process.exit(2);
}

function filesIn(path) {
  if (!existsSync(path)) return [];
  if (!statSync(path).isDirectory()) return path.endsWith(".js") && !path.endsWith("_FIXTURE.js") ? [path] : [];
  return readdirSync(path)
    .sort()
    .flatMap((name) => filesIn(join(path, name)));
}

function each(node, visit) {
  visit(node);
  ts.forEachChild(node, (child) => each(child, visit));
}

function throwsOnly(statement) {
  const first = ts.isBlock(statement) ? statement.statements[0] : statement;
  return first !== undefined && ts.isThrowStatement(first);
}

class Converter {
  constructor(file, text) {
    this.sf = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true, ts.ScriptKind.JS);
    this.comments = this.commentsIn(this.sf);
    this.changed = new Set();
    each(this.sf, (node) => {
      const target = this.assigned(node);
      if (target !== undefined && ts.isIdentifier(target)) this.changed.add(target.text);
    });
  }

  commentsIn(root) {
    const { sf } = this;
    const found = new Map();
    const visit = (node) => {
      const inside = node.getChildren(sf);
      if (inside.length === 0) {
        const before = ts.getLeadingCommentRanges(sf.text, node.getFullStart()) ?? [];
        const after = ts.getTrailingCommentRanges(sf.text, node.getEnd()) ?? [];
        [...before, ...after].forEach(({ pos, end }) => found.set(pos, end));
      }
      inside.forEach(visit);
    };
    visit(root);
    return [...found].map(([start, end]) => {
      const line = sf.text.lastIndexOf("\n", start - 1);
      const next = /^[ \t]*(?=\r?\n)/.exec(sf.text.slice(end));
      const alone = line >= 0 && next !== null && sf.text.slice(line, start).trim() === "";
      return alone ? [line, end + next[0].length, ""] : [start, end, ""];
    });
  }

  assigned(node) {
    if (ts.isBinaryExpression(node)) {
      const kind = node.operatorToken.kind;
      return kind >= K.FirstAssignment && kind <= K.LastAssignment ? node.left : undefined;
    }
    const unary = ts.isPrefixUnaryExpression(node) || ts.isPostfixUnaryExpression(node);
    return unary && (node.operator === K.PlusPlusToken || node.operator === K.MinusMinusToken)
      ? node.operand
      : undefined;
  }

  source(node) {
    return this.rewritten(node, () => null);
  }

  checkIn(statement) {
    if (ts.isIfStatement(statement) && statement.elseStatement === undefined && throwsOnly(statement.thenStatement)) {
      const test = statement.expression;
      const differs =
        ts.isBinaryExpression(test) &&
        (test.operatorToken.kind === K.ExclamationEqualsEqualsToken || test.operatorToken.kind === K.ExclamationEqualsToken);
      return { value: this.source(differs ? test.left : test) };
    }
    if (!ts.isExpressionStatement(statement) || !ts.isCallExpression(statement.expression)) return null;
    const { expression, arguments: given } = statement.expression;
    const name = expression.getText(this.sf);
    if (given.length > 0 && (VALUE_CHECKS.includes(name) || name.startsWith("TemporalHelpers.assert"))) {
      return { value: this.source(given[0]) };
    }
    const run = given[1];
    if (name !== "assert.throws" || run === undefined) return null;
    if (!(ts.isArrowFunction(run) || ts.isFunctionExpression(run)) || run.parameters.length > 0) return null;
    return {
      refused: ts.isBlock(run.body)
        ? run.body.statements.map((s) => this.statement(s)).join("\n  ")
        : `const got = ${this.source(run.body)};`,
    };
  }

  statement(statement) {
    return this.rewritten(statement, (node) => {
      const check = ts.isStatement(node) ? this.checkIn(node) : null;
      if (check === null) return null;
      return check.value === undefined
        ? `try { ${check.refused} out.push("no"); } catch (e) { out.push("thrown"); }`
        : `out.push(\`\${${check.value}}\`);`;
    });
  }

  declares(list) {
    const fixed =
      !ts.isForStatement(list.parent) &&
      list.declarations.every(
        (d) => d.initializer !== undefined && ts.isIdentifier(d.name) && !this.changed.has(d.name.text),
      );
    return fixed ? "const" : "let";
  }

  rewritten(node, replace) {
    const { sf } = this;
    const from = node.getStart(sf);
    const edits = [];
    const visit = (at) => {
      const whole = replace(at);
      if (whole !== null) {
        edits.push([at.getStart(sf), at.getEnd(), whole]);
        return;
      }
      const start = at.getStart(sf);
      if (ts.isVariableDeclarationList(at) && !(at.flags & (ts.NodeFlags.Let | ts.NodeFlags.Const))) {
        edits.push([start, start + "var".length, this.declares(at)]);
      }
      const plain = ts.isFunctionExpression(at) && at.name === undefined && at.asteriskToken === undefined;
      if (plain && !/\b(this|arguments)\b/.test(at.getText(sf))) {
        const body = at.body.getStart(sf);
        edits.push([start, sf.text.indexOf("(", start), at.modifiers === undefined ? "" : "async "], [body, body, "=> "]);
      }
      ts.forEachChild(at, visit);
    };
    visit(node);
    const free = ([start, end]) =>
      start >= from && end <= node.getEnd() && !edits.some(([a, b]) => a < end && start < b);
    edits.push(...this.comments.filter(free));
    edits.sort((a, b) => a[0] - b[0] || a[1] - b[1]);
    let at = from;
    const pieces = edits.flatMap(([start, end, made]) => {
      const kept = sf.text.slice(at, start);
      at = end;
      return [kept, made];
    });
    return pieces.join("") + sf.text.slice(at, node.getEnd());
  }

  converted() {
    const all = this.sf.statements.filter(
      (s) => !(ts.isExpressionStatement(s) && ts.isStringLiteral(s.expression)),
    );
    const checks = all.map((s) => this.checkIn(s));
    const lines = all.map((s) => `  ${this.statement(s)}\n`).join("");
    const whole = `export function NAME(): string {\n  const out: string[] = [];\n${lines}  return out.join("\\n");\n}\n`;
    return {
      whole: lines.includes("out.push(") ? whole : null,
      parts: checks.flatMap((check, i) => (check === null ? [] : [this.part(all, checks, i)])),
    };
  }

  part(all, checks, index) {
    const names = (node) => {
      const found = [];
      each(node, (n) => ts.isIdentifier(n) && found.push(n.text));
      return found;
    };
    const declared = (s) => {
      if (ts.isVariableStatement(s)) return s.declarationList.declarations.flatMap((d) => names(d.name));
      return (ts.isFunctionDeclaration(s) || ts.isClassDeclaration(s)) && s.name !== undefined ? [s.name.text] : [];
    };
    const own = new Set(all.flatMap(declared));
    const needed = new Set(names(all[index]));
    const before = [];
    for (let i = index - 1; i >= 0; i--) {
      const makes = declared(all[i]);
      const touches = makes.length > 0 ? makes : names(all[i]).filter((n) => own.has(n));
      if (checks[i] === null && touches.some((n) => needed.has(n))) {
        before.unshift(`  ${this.statement(all[i])}\n`);
        names(all[i]).forEach((n) => needed.add(n));
      }
    }
    const head = before.join("");
    const { value, refused } = checks[index];
    return value === undefined
      ? [`export function NAME(): void {\n${head}  ${refused}\n}\n`]
      : [
          `export function NAME() {\n${head}  return ${value};\n}\n`,
          `export function NAME(): string {\n${head}  return \`\${${value}}\`;\n}\n`,
        ];
  }
}

const tests = [];
for (const file of AREAS.flatMap((area) => filesIn(join(root, "test", area)))) {
  const text = readFileSync(file, "utf8").replace(/\b__(?=[A-Za-z])/g, "own_");
  if (/^flags: \[[^\]]*\b(module|async|raw)\b/m.test(text) || /^negative:/m.test(text)) continue;
  tests.push({ file: relative(join(root, "test"), file), ...new Converter(file, text).converted() });
}
writeFileSync(target, JSON.stringify(tests));
console.log(`${tests.length} files, ${tests.reduce((n, t) => n + t.parts.length, 0)} checks`);

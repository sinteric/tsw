export type CellInput = number | string;
export type Sheet = Record<string, CellInput>;

export type ErrorCode = "cycle" | "missing" | "syntax" | "type" | "divide-by-zero";

export type CellValue =
  | { kind: "number"; value: number }
  | { kind: "text"; value: string }
  | { kind: "error"; code: ErrorCode; message: string };

type Operator = "+" | "-" | "*" | "/";

type Token =
  | { type: "number"; value: number }
  | { type: "ref"; name: string }
  | { type: "symbol"; value: Operator | "(" | ")" };

type Expression =
  | { type: "number"; value: number }
  | { type: "ref"; name: string }
  | { type: "negate"; operand: Expression }
  | { type: "binary"; operator: Operator; left: Expression; right: Expression };

class FormulaError extends Error {
  constructor(
    readonly code: ErrorCode,
    message: string,
  ) {
    super(message);
    this.name = "FormulaError";
  }
}

function tokenize(source: string): Token[] {
  const pattern = /\s*(?:(\d+(?:\.\d+)?|\.\d+)|([A-Za-z]+[1-9]\d*)|([-+*/()]))/y;
  const text = source.trimEnd();
  const tokens: Token[] = [];

  while (pattern.lastIndex < text.length) {
    const position = pattern.lastIndex;
    const match = pattern.exec(text);
    if (!match) {
      throw new FormulaError("syntax", `Unexpected "${text.slice(position).trim()}"`);
    }
    const [, number, ref, symbol] = match;
    if (number !== undefined) {
      tokens.push({ type: "number", value: Number(number) });
    } else if (ref !== undefined) {
      tokens.push({ type: "ref", name: ref.toUpperCase() });
    } else {
      tokens.push({ type: "symbol", value: symbol as Operator | "(" | ")" });
    }
  }

  return tokens;
}

class Parser {
  private position = 0;

  constructor(private readonly tokens: Token[]) {}

  parse(): Expression {
    const expression = this.parseSum();
    if (this.position < this.tokens.length) {
      throw new FormulaError("syntax", "Unexpected input after the formula");
    }
    return expression;
  }

  private parseSum(): Expression {
    let left = this.parseProduct();
    let operator = this.take("+", "-");
    while (operator) {
      left = { type: "binary", operator, left, right: this.parseProduct() };
      operator = this.take("+", "-");
    }
    return left;
  }

  private parseProduct(): Expression {
    let left = this.parseUnary();
    let operator = this.take("*", "/");
    while (operator) {
      left = { type: "binary", operator, left, right: this.parseUnary() };
      operator = this.take("*", "/");
    }
    return left;
  }

  private parseUnary(): Expression {
    if (this.take("-")) {
      return { type: "negate", operand: this.parseUnary() };
    }
    if (this.take("+")) {
      return this.parseUnary();
    }
    return this.parsePrimary();
  }

  private parsePrimary(): Expression {
    if (this.take("(")) {
      const expression = this.parseSum();
      if (!this.take(")")) {
        throw new FormulaError("syntax", "Missing closing parenthesis");
      }
      return expression;
    }

    const token = this.tokens[this.position];
    if (!token) {
      throw new FormulaError("syntax", "Unexpected end of formula");
    }
    if (token.type === "symbol") {
      throw new FormulaError("syntax", `Unexpected "${token.value}"`);
    }
    this.position++;
    return token;
  }

  private take<S extends Operator | "(" | ")">(...symbols: S[]): S | undefined {
    const token = this.tokens[this.position];
    if (token?.type !== "symbol") {
      return undefined;
    }
    const found = symbols.find((symbol) => symbol === token.value);
    if (found) {
      this.position++;
    }
    return found;
  }
}

function calculate(operator: Operator, left: number, right: number): number {
  switch (operator) {
    case "+":
      return left + right;
    case "-":
      return left - right;
    case "*":
      return left * right;
    case "/":
      if (right === 0) {
        throw new FormulaError("divide-by-zero", "Division by zero");
      }
      return left / right;
  }
}

export function evaluateSheet(sheet: Sheet): Record<string, CellValue> {
  const cells = new Map(Object.entries(sheet).map(([name, input]) => [name.toUpperCase(), input]));
  const results = new Map<string, CellValue>();
  const visiting = new Set<string>();

  function readCell(name: string): number | string {
    const cell = evaluateCell(name);
    if (cell.kind === "error") {
      throw new FormulaError(cell.code, cell.message);
    }
    return cell.value;
  }

  function evaluateNumber(expression: Expression): number {
    switch (expression.type) {
      case "number":
        return expression.value;
      case "ref": {
        const value = readCell(expression.name);
        if (typeof value !== "number") {
          throw new FormulaError("type", `Cell ${expression.name} is not a number`);
        }
        return value;
      }
      case "negate":
        return -evaluateNumber(expression.operand);
      case "binary":
        return calculate(
          expression.operator,
          evaluateNumber(expression.left),
          evaluateNumber(expression.right),
        );
    }
  }

  function evaluateInput(input: CellInput): CellValue {
    if (typeof input === "number") {
      return { kind: "number", value: input };
    }
    if (!input.startsWith("=")) {
      return { kind: "text", value: input };
    }
    const expression = new Parser(tokenize(input.slice(1))).parse();
    const value = expression.type === "ref" ? readCell(expression.name) : evaluateNumber(expression);
    return typeof value === "number" ? { kind: "number", value } : { kind: "text", value };
  }

  function evaluateCell(name: string): CellValue {
    const known = results.get(name);
    if (known) {
      return known;
    }
    if (visiting.has(name)) {
      return { kind: "error", code: "cycle", message: `Cell ${name} depends on itself` };
    }
    const input = cells.get(name);
    if (input === undefined) {
      return { kind: "error", code: "missing", message: `Cell ${name} does not exist` };
    }

    visiting.add(name);
    let result: CellValue;
    try {
      result = evaluateInput(input);
    } catch (error) {
      if (!(error instanceof FormulaError)) {
        throw error;
      }
      result = { kind: "error", code: error.code, message: error.message };
    } finally {
      visiting.delete(name);
    }
    results.set(name, result);
    return result;
  }

  return Object.fromEntries([...cells.keys()].map((name) => [name, evaluateCell(name)]));
}

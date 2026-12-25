export type CsvRecord = Record<string, string>;

export interface CsvError {
  line: number;
  expected: number;
  actual: number;
}

export interface CsvResult {
  records: CsvRecord[];
  errors: CsvError[];
}

interface Row {
  line: number;
  fields: string[];
}

function parseRows(text: string): Row[] {
  const rows: Row[] = [];
  let fields: string[] = [];
  let field = "";
  let quoted = false;
  let wasQuoted = false;
  let line = 1;
  let rowLine = 1;

  const endField = (): void => {
    fields.push(field);
    field = "";
  };

  const endRow = (): void => {
    const blank = fields.length === 0 && field === "" && !wasQuoted;
    if (!blank) {
      endField();
      rows.push({ line: rowLine, fields });
      fields = [];
    }
    wasQuoted = false;
  };

  for (let i = 0; i < text.length; i++) {
    const char = text.charAt(i);
    if (quoted) {
      if (char === '"') {
        if (text.charAt(i + 1) === '"') {
          field += '"';
          i++;
        } else {
          quoted = false;
        }
      } else {
        if (char === "\n") line++;
        field += char;
      }
    } else if (char === '"' && field === "") {
      quoted = true;
      wasQuoted = true;
    } else if (char === ",") {
      endField();
    } else if (char === "\n" || char === "\r") {
      if (char === "\r" && text.charAt(i + 1) === "\n") i++;
      endRow();
      line++;
      rowLine = line;
    } else {
      field += char;
    }
  }
  endRow();
  return rows;
}

export function parseCsv(text: string): CsvResult {
  const [header, ...rows] = parseRows(text.replace(/^\uFEFF/, ""));
  const records: CsvRecord[] = [];
  const errors: CsvError[] = [];
  if (!header) return { records, errors };

  const names = header.fields;
  for (const { line, fields } of rows) {
    if (fields.length !== names.length) {
      errors.push({ line, expected: names.length, actual: fields.length });
      continue;
    }
    records.push(Object.fromEntries(names.map((name, i) => [name, fields[i] ?? ""])));
  }
  return { records, errors };
}

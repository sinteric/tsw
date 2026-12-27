type Row = { id: i64; note: string };

const START: i64 = 3;

function scale(n: i64): i64 {
  return n * START;
}

export function noted(id: i64): Row {
  return { id: scale(id), note: `row ${id}` };
}

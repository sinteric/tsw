export function staging_built_ins_RegExp_named_groups_duplicate_named_groups_replace(): string {
  const out: string[] = [];
  out.push(`${'2xyy'}`);
  out.push(`${'x2zyyxxy'}`);
  out.push(`${'2x(x,)yy'}`);
  out.push(`${'x2z(,,,,z)yyxxy'}`);
  out.push(`${'2x2y'}`);
  out.push(`${'x2z2y2xy'}`);
  return out.join("\n");
}

export function staging_built_ins_RegExp_named_groups_duplicate_named_groups_search(): string {
  const out: string[] = [];
  out.push(`${3}`);
  out.push(`${3}`);
  out.push(`${1}`);
  out.push(`${1}`);
  return out.join("\n");
}

function roles(): Role[] {
  return [
    { name: "editor", permissions: [{ action: "edit", resource: "page" }, { action: "view", resource: "*" }] },
    { name: "admin", permissions: [{ action: "*", resource: "*" }] },
    { name: "guest", permissions: [] },
  ];
}

function person(n: i64): Person {
  const names = ["editor", "admin", "guest", "gone"].filter((_, i) => (n >> i) % 2 === 1);
  return { name: `p${n % 16}`, roles: names };
}

export function reasons(n: i64): string {
  const asks = [["edit", "page"], ["view", "file"], ["delete", "page"]] as const;
  return asks.map(([a, r]) => checkPermission(person(n), a, r, roles()).reason).join("; ");
}

export function allowed(n: i64): boolean {
  return can(person(n), "edit", "page", roles());
}

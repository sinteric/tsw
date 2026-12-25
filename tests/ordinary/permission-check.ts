export interface Permission {
  action: string;
  resource: string;
}

export interface Role {
  name: string;
  permissions: Permission[];
}

export interface Person {
  name: string;
  roles: string[];
}

export type Decision =
  | { allowed: true; role: string; permission: Permission; reason: string }
  | { allowed: false; reason: string };

function matches(pattern: string, value: string): boolean {
  return pattern === "*" || pattern === value;
}

export function checkPermission(
  person: Person,
  action: string,
  resource: string,
  roles: readonly Role[],
): Decision {
  const rolesByName = new Map(roles.map((role) => [role.name, role]));

  for (const roleName of person.roles) {
    const permission = rolesByName
      .get(roleName)
      ?.permissions.find((p) => matches(p.action, action) && matches(p.resource, resource));

    if (permission) {
      return {
        allowed: true,
        role: roleName,
        permission,
        reason: `${person.name} may ${action} ${resource}: allowed by role "${roleName}" (${permission.action} on ${permission.resource})`,
      };
    }
  }

  const held = person.roles.length > 0 ? person.roles.join(", ") : "no roles";
  return {
    allowed: false,
    reason: `${person.name} may not ${action} ${resource}: no role allows it (has ${held})`,
  };
}

export function can(
  person: Person,
  action: string,
  resource: string,
  roles: readonly Role[],
): boolean {
  return checkPermission(person, action, resource, roles).allowed;
}

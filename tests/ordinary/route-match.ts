export interface Route {
  name: string;
  pattern: string;
}

export interface RouteMatch {
  name: string;
  params: Record<string, string>;
}

function splitPath(path: string): string[] {
  return path.split("/").filter((segment) => segment !== "");
}

function decodeSegment(segment: string): string {
  try {
    return decodeURIComponent(segment);
  } catch {
    return segment;
  }
}

function matchPattern(pattern: string, segments: readonly string[]): Record<string, string> | null {
  const parts = splitPath(pattern);
  if (parts.length !== segments.length) {
    return null;
  }

  const params: Record<string, string> = {};
  for (const [index, part] of parts.entries()) {
    const segment = segments[index];
    if (part.startsWith(":")) {
      params[part.slice(1)] = segment;
    } else if (part !== segment) {
      return null;
    }
  }
  return params;
}

export function matchRoute(path: string, routes: readonly Route[]): RouteMatch | null {
  const [pathname] = path.split(/[?#]/);
  const segments = splitPath(pathname).map(decodeSegment);

  for (const { name, pattern } of routes) {
    const params = matchPattern(pattern, segments);
    if (params) {
      return { name, params };
    }
  }
  return null;
}

export function matched(n: i64): string {
  const routes: Route[] = [
    { name: "home", pattern: "/" },
    { name: "task", pattern: "/tasks/:id" },
    { name: "file", pattern: "/tasks/:id/files/:name" },
  ];
  const paths = [
    "/",
    `/tasks/${n}`,
    `/tasks/${n}/files/a%20b%2Fc?tab=1#top`,
    "/tasks/%EA%B0%80/files/%E0%A4%A",
    "/people",
    "//tasks//7/",
  ];
  const all = paths.map((path) => {
    const found = matchRoute(path, routes);
    if (!found) {
      return "none";
    }
    const params = Object.entries(found.params).map(([k, v]) => `${k}=${v}`);
    return `${found.name}(${params.join()})`;
  });
  return all.join(" ");
}

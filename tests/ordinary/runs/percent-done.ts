export function demo(a: i64, b: i64): string {
  const task = (n: i64): Task => ({ done: n % 3 === 0 });
  const projects: Project[] = [
    { name: "none", tasks: [] },
    { name: "one", tasks: [task(a), task(b), task(a + b)] },
    { name: "all", tasks: [task(0)] },
  ];
  return projectProgress(projects)
    .map(({ name, done, total, percent }) => `${name} ${done}/${total} ${percent}`)
    .join(", ");
}

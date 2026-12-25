export interface Task {
  done: boolean;
}

export interface Project {
  name: string;
  tasks: readonly Task[];
}

export interface Progress {
  name: string;
  done: number;
  total: number;
  percent: string;
}

export function projectProgress(projects: readonly Project[]): Progress[] {
  return projects.map(({ name, tasks }) => {
    const done = tasks.filter((task) => task.done).length;
    const total = tasks.length;
    const percent = total === 0 ? "-" : ((done / total) * 100).toFixed(1);
    return { name, done, total, percent };
  });
}

declare function askLater(n: i64): Promise<i64>;

async function run(job: string): Promise<boolean> {
  const n = job.length;
  const got = await askLater(n * 7);
  if (job.endsWith("!")) {
    throw new Error(job);
  }
  return got % 3 === 0;
}

export async function queued(n: i64): Promise<string> {
  const jobs = ["a", "bb", "ccc!", "dddd", "eeeee", "ffffff"].filter((_, i) => (n >> i) % 2 === 0);
  const done = await processQueue(jobs);
  return `${done.succeeded.join()} / ${done.failed.join()}`;
}

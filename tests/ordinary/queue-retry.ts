declare function run(job: string): Promise<boolean>;

export interface QueueResult {
  succeeded: string[];
  failed: string[];
}

const MAX_RETRIES = 3;

async function attempt(job: string): Promise<boolean> {
  try {
    return await run(job);
  } catch {
    return false;
  }
}

async function runWithRetry(job: string): Promise<boolean> {
  for (let retries = 0; retries <= MAX_RETRIES; retries++) {
    if (await attempt(job)) {
      return true;
    }
  }
  return false;
}

export async function processQueue(jobs: readonly string[]): Promise<QueueResult> {
  const result: QueueResult = { succeeded: [], failed: [] };

  for (const job of jobs) {
    const succeeded = await runWithRetry(job);
    (succeeded ? result.succeeded : result.failed).push(job);
  }

  return result;
}

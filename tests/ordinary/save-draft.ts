declare function saveDraft(id: string, body: string): Promise<{ ok: boolean; reason?: string }>;
declare function notify(text: string): void;

async function attempt(id: string, body: string): Promise<{ ok: boolean; reason?: string }> {
  try {
    return await saveDraft(id, body);
  } catch (error) {
    return { ok: false, reason: error instanceof Error ? error.message : String(error) };
  }
}

export async function save(id: string, body: string): Promise<void> {
  const text = body.trim();
  if (!text) return;

  if ((await attempt(id, text)).ok) return;

  const retry = await attempt(id, text);
  if (!retry.ok) {
    notify(`Could not save draft: ${retry.reason ?? "unknown error"}`);
  }
}

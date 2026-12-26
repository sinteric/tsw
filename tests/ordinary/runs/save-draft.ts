declare function loadNum(n: i64): Promise<i64>;

async function saveDraft(id: string, body: string): Promise<{ ok: boolean; reason?: string }> {
  const got = await loadNum(body.length);
  console.log("save", id, body);
  if (id === "broken") {
    throw new Error("no connection");
  }
  return got % 2 === 0 ? { ok: true } : got % 3 === 0 ? { ok: false } : { ok: false, reason: `full ${got}` };
}

function notify(text: string): void {
  console.log("notify", text);
}

export async function saved(n: i64): Promise<void> {
  const ids = ["a", "b", "broken"];
  await save(ids[((n % 3) + 3) % 3] ?? "a", "  text ".repeat(((n % 5) + 5) % 5));
}

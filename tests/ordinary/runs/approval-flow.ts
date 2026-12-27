export function decided(n: i64): string {
  const steps: Step[] = [
    { name: "Manager", approver: "ann" },
    { name: "Finance", approver: "bob" },
  ];
  const people = ["ann", "bob", "ann"];
  let request = createRequest("Laptop", steps);
  const lines: string[] = [waitingFor(request) ?? "nobody"];
  for (const [i, person] of people.entries()) {
    const result = decide(request, person, n > 0 && i === n % 3 ? "reject" : "approve");
    if (result.ok) request = result.request;
    lines.push(result.ok ? (currentStep(request)?.name ?? "done") : result.message);
  }
  return `${lines.join("; ")} ${waitingFor(request) ?? "nobody"}`;
}

export type Decision = "approve" | "reject";

export interface Step {
  readonly name: string;
  readonly approver: string;
}

export interface ApprovalRequest {
  readonly title: string;
  readonly steps: readonly Step[];
  readonly approvedSteps: number;
  readonly rejected: boolean;
}

export type Result =
  | { ok: true; request: ApprovalRequest }
  | { ok: false; message: string };

export function createRequest(title: string, steps: readonly Step[]): ApprovalRequest {
  return { title, steps, approvedSteps: 0, rejected: false };
}

export function currentStep(request: ApprovalRequest): Step | undefined {
  return request.rejected ? undefined : request.steps[request.approvedSteps];
}

export function waitingFor(request: ApprovalRequest): string | undefined {
  return currentStep(request)?.approver;
}

export function decide(request: ApprovalRequest, person: string, decision: Decision): Result {
  const step = currentStep(request);
  if (!step) {
    const outcome = request.rejected ? "rejected" : "approved";
    return { ok: false, message: `"${request.title}" has already been ${outcome}.` };
  }
  if (person !== step.approver) {
    return {
      ok: false,
      message: `${person} cannot decide on "${step.name}". The request is waiting for ${step.approver}.`,
    };
  }
  return {
    ok: true,
    request:
      decision === "approve"
        ? { ...request, approvedSteps: request.approvedSteps + 1 }
        : { ...request, rejected: true },
  };
}

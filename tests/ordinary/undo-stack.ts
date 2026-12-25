export interface Edit {
  start: number;
  end: number;
  text: string;
}

interface Step {
  start: number;
  removed: string;
  inserted: string;
}

const MAX_STEPS = 100;

const splice = (source: string, start: number, length: number, insert: string): string =>
  source.slice(0, start) + insert + source.slice(start + length);

export class Editor {
  #text: string;
  #undo: Step[] = [];
  #redo: Step[] = [];

  constructor(initial = "") {
    this.#text = initial;
  }

  get text(): string {
    return this.#text;
  }

  get canUndo(): boolean {
    return this.#undo.length > 0;
  }

  get canRedo(): boolean {
    return this.#redo.length > 0;
  }

  apply({ start, end, text }: Edit): void {
    if (
      !Number.isInteger(start) ||
      !Number.isInteger(end) ||
      start < 0 ||
      end < start ||
      end > this.#text.length
    ) {
      throw new RangeError(`Invalid range: ${start}-${end}`);
    }
    const step: Step = { start, removed: this.#text.slice(start, end), inserted: text };
    this.#text = splice(this.#text, start, step.removed.length, text);
    this.#undo.push(step);
    if (this.#undo.length > MAX_STEPS) this.#undo.shift();
    this.#redo = [];
  }

  undo(): boolean {
    const step = this.#undo.pop();
    if (!step) return false;
    this.#text = splice(this.#text, step.start, step.inserted.length, step.removed);
    this.#redo.push(step);
    return true;
  }

  redo(): boolean {
    const step = this.#redo.pop();
    if (!step) return false;
    this.#text = splice(this.#text, step.start, step.removed.length, step.inserted);
    this.#undo.push(step);
    return true;
  }
}

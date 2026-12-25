export type Listener<S> = (next: S, previous: S) => void;

export type Unsubscribe = () => void;

export class Store<S> {
  #state: S;
  readonly #listeners = new Set<Listener<S>>();

  constructor(initialState: S) {
    this.#state = initialState;
  }

  getState(): S {
    return this.#state;
  }

  setState(update: (state: S) => S): void {
    const previous = this.#state;
    const next = update(previous);
    if (Object.is(next, previous)) return;

    this.#state = next;
    for (const listener of [...this.#listeners]) {
      listener(next, previous);
    }
  }

  subscribe(listener: Listener<S>): Unsubscribe {
    const entry: Listener<S> = (next, previous) => listener(next, previous);
    this.#listeners.add(entry);
    return () => {
      this.#listeners.delete(entry);
    };
  }
}

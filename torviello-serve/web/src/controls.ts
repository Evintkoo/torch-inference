// Copyright (c) 2026 Torviello.
// What a screen needs to act on a model.

export type ModelCall = "download" | "cancelDownload" | "load" | "unload" | "remove";

export interface Controls {
  /** The engine is running, so calls that need it can work. */
  readonly up: boolean;
  /** Why the last call on a model was refused, by model id. */
  errors: Readonly<Record<string, string>>;
  /** A call on the model is on its way. */
  pending: Readonly<Record<string, boolean>>;
  /** A call on the model has taken longer than usual. */
  slow: Readonly<Record<string, boolean>>;
  /** Gives up waiting for the call; the server may still finish it. */
  stop(id: string): void;
  /** How many times Serve has been asked how it is, and the latest of those it
      answered: a later answer than a lost call shows that Serve is back. */
  asked(): number;
  readonly answered: number;
  run(id: string, call: ModelCall): Promise<void>;
}

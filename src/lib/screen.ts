/** What the main area shows: the server browser, or one open connection's tab. */
export type Screen = { kind: "servers" } | { kind: "tab"; sessionId: string };

export const SERVERS: Screen = { kind: "servers" };
